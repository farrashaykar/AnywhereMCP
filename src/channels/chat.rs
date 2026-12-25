//! Private, opt-in commands. Model text never becomes a command. A named
//! job runs only through the same scoped MCP authorization as a local client.
use crate::{
    App,
    config::digest,
    store::{contains_credential, now},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub fn receive(app: &App, channel: &'static str, id: &str, at: i64, text: &str) {
    let Some((verb, body)) = text.trim().split_once(' ') else {
        return;
    };
    if !app.channels.chat
        || !matches!(verb, "/ask" | "/run" | "/resume")
        || at.abs_diff(now()) > 120
        || id.is_empty()
        || id.len() > 512
        || body.is_empty()
        || body.len() > 2000
        || contains_credential(body)
    {
        return;
    }
    let app = app.clone();
    let mut stop = app.stop.subscribe();
    let fingerprint = digest(format!("{channel}/{id}"));
    let (verb, body) = (verb.to_owned(), body.to_owned());
    tokio::spawn(async move {
        tokio::select! {
            biased;
            _=stop.changed()=>(),
            _=reply(&app,channel,&fingerprint,&verb,&body)=>(),
        }
    });
}

async fn reply(app: &App, channel: &str, id: &str, verb: &str, body: &str) -> Result<()> {
    {
        let db = app.db.lock().await;
        ensure!(db.enabled(channel)? && !db.policy()?.paused);
        db.0.execute(
            "DELETE FROM received_commands WHERE received<unixepoch()-600",
            [],
        )?;
        ensure!(
            db.0.execute(
                "INSERT OR IGNORE INTO received_commands VALUES(?,unixepoch())",
                [id]
            )? == 1
        );
    }
    let Ok(_permit) = app.slots.try_acquire() else {
        return Ok(());
    };
    let response = execute(app, verb, body)
        .await
        .unwrap_or_else(|_| "Request unavailable. Review the local console.".to_owned());
    let text = if contains_credential(&response) {
        "Response withheld.".to_owned()
    } else {
        response.chars().take(1800).collect()
    };
    {
        let db = app.db.lock().await;
        ensure!(db.enabled(channel)? && !db.policy()?.paused);
    }
    let c = &app.channels;
    let sent = match channel {
        "telegram" => c.telegram.as_ref().unwrap().reply(&c.client, &text).await,
        "whatsapp" => c.whatsapp.as_ref().unwrap().reply(&c.client, &text).await,
        _ => false,
    };
    app.db
        .lock()
        .await
        .audit(channel, "owner_chat", if sent { "sent" } else { "failed" })
}

async fn execute(app: &App, verb: &str, body: &str) -> Result<String> {
    if verb == "/ask" {
        let v = crate::ai::admin(app, "chat", json!({"text":body})).await?;
        return Ok(v["answer"].as_str().context("No reply")?.to_owned());
    }
    let token = app
        .channels
        .job_token
        .as_deref()
        .context("Remote jobs disabled")?;
    {
        let db = app.db.lock().await;
        let actor = db.authenticate(token)?;
        let scope = db.scope(actor.id)?.context("Dedicated scope required")?;
        ensure!(
            scope.tools.is_empty()
                && !scope.jobs.is_empty()
                && scope.jobs.iter().all(|n| app
                    .jobs
                    .get(n)
                    .is_some_and(|job| job.tool == "run_task" && !job.workflow_only))
        );
    }
    let (tool, args) = if verb == "/run" {
        ("run_task", json!({"name":body}))
    } else {
        ("approval_resume", json!({"id":body}))
    };
    let v = crate::mcp::call(app, token, tool, args).await?;
    if let Some(id) = v["id"].as_str() {
        return Ok(format!("Review locally, then send /resume {id}"));
    }
    Ok(match v.get("ok").and_then(Value::as_bool) {
        Some(true) => "Job completed.",
        Some(false) => "Job failed.",
        None => "Check the request in the console.",
    }
    .into())
}
