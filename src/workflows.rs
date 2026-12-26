//! Local owner pipelines over an immutable registry. Never pass user text
//! between jobs or use model output as command arguments.
use crate::{
    App,
    config::digest,
    harness::{self, Jobs},
    history::Run,
    policy::Rule,
    store::{Store, now},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Workflow {
    name: String,
    steps: Vec<String>,
    minutes: u32,
}

fn fingerprint(jobs: &Jobs, steps: &[String]) -> Result<String> {
    let definitions = steps
        .iter()
        .map(|name| jobs.get(name).context("Unknown job in workflow"))
        .collect::<Result<Vec<_>>>()?;
    Ok(digest(serde_json::to_vec(&(steps, definitions))?))
}

impl Store {
    pub fn workflows(&self) -> Result<Vec<Value>> {
        self.rows("SELECT json_object('id',id,'name',name,'steps',json(steps),'minutes',minutes,
          'next_at',next_at,'state',state,'position',position,'last_at',last_at) FROM workflows ORDER BY id DESC")
    }
    fn permitted(&self, jobs: &Jobs, steps: &[String]) -> Result<()> {
        let policy = self.policy()?;
        for name in steps {
            let job = jobs.get(name).context("Job is no longer registered")?;
            ensure!(
                policy.resolve(&job.tool, false) == Rule::Allow,
                "Workflow jobs require Allow and an unpaused gateway"
            );
        }
        Ok(())
    }

    fn create_workflow(&self, jobs: &Jobs, spec: Workflow) -> Result<Value> {
        let name = spec.name.trim();
        ensure!(
            !name.is_empty()
                && name.len() <= 48
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c)),
            "Choose a short, unique workflow name"
        );
        ensure!((1..=12).contains(&spec.steps.len()), "Use 1 to 12 steps");
        ensure!(spec.minutes <= 43200, "Choose an interval up to 30 days");
        ensure!(
            self.0
                .query_row("SELECT count(*) FROM workflows", [], |r| r.get::<_, u32>(0))?
                < 32,
            "At most 32 saved workflows"
        );
        let hash = fingerprint(jobs, &spec.steps)?;
        let next = (spec.minutes > 0).then(|| now() + i64::from(spec.minutes) * 60);
        if next.is_some() {
            self.permitted(jobs, &spec.steps)?;
        }
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO workflows(name,steps,definition_hash,minutes,next_at) VALUES (?,?,?,?,?)",
            params![
                name,
                serde_json::to_string(&spec.steps)?,
                hash,
                spec.minutes,
                next
            ],
        )
        .context("Cannot save workflow. Check for a duplicate name")?;
        let id = tx.last_insert_rowid();
        self.audit("Owner", &format!("workflow {id}"), "created")?;
        tx.commit()?;
        Ok(json!({"id":id}))
    }
    fn finish(&self, id: i64, outcome: &str) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        let result = if self.0.query_row(
            "SELECT state='stopping' FROM workflows WHERE id=?",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            "stopped"
        } else {
            outcome
        };
        tx.execute("UPDATE workflows SET state=?,next_at=CASE WHEN minutes>0 AND ?='ok' THEN unixepoch()+minutes*60 END WHERE id=?",
            params![result,result,id])?;
        self.audit("Gateway", &format!("workflow {id}"), result)?;
        tx.commit()?;
        Ok(())
    }
}

async fn run_steps(app: &App, id: i64, steps: Vec<String>) -> Result<()> {
    let actor = format!("Workflow #{id}");
    for (index, name) in steps.into_iter().enumerate() {
        let job = app.jobs.get(&name).context("Unknown job in workflow")?;
        let run = {
            let db = app.db.lock().await;
            db.permitted(&app.jobs, std::slice::from_ref(&name))?;
            ensure!(
                db.0.execute(
                    "UPDATE workflows SET position=? WHERE id=? AND state='running'",
                    params![index as i64 + 1, id]
                )? == 1,
                "Stopped"
            );
            Run::new(app, db.start_run(&actor, &name)?)
        };
        let result = harness::run(app, &job.tool, &json!({"name":name})).await;
        let ok = result.is_ok_and(|v| v["ok"] == true);
        run.finish(if ok { "ok" } else { "failed" }).await?;
        ensure!(ok, "Job failed");
    }
    Ok(())
}

async fn launch(app: &App, id: i64, scheduled: bool) -> Result<Value> {
    let mut stop = app.stop.subscribe();
    let steps: Vec<String> = {
        let db = app.db.lock().await;
        let (raw,pin):(String,String)=db.0.query_row(
           "SELECT steps,definition_hash FROM workflows WHERE id=?1 AND state NOT IN ('running','stopping')
            AND (?2=0 OR next_at<=unixepoch())",params![id,scheduled],|r|Ok((r.get(0)?,r.get(1)?)))
            .optional()?.context("Workflow is busy or unavailable")?;
        let steps: Vec<String> = serde_json::from_str(&raw)?;
        if fingerprint(&app.jobs, &steps).ok().as_deref() != Some(&pin) {
            db.finish(id, "changed")?;
            anyhow::bail!("Job configuration changed. Review it and recreate this workflow");
        }
        if let Err(e) = db.permitted(&app.jobs, &steps) {
            db.finish(id, "blocked")?;
            return Err(e);
        }
        let running: i64 = db.0.query_row(
            "SELECT count(*) FROM workflows WHERE state IN ('running','stopping')",
            [],
            |r| r.get(0),
        )?;
        ensure!(running < 2, "Two workflows are already running");
        let tx = db.0.unchecked_transaction()?;
        tx.execute("UPDATE workflows SET state='running',position=0,last_at=unixepoch(),next_at=NULL WHERE id=?",[id])?;
        db.audit(
            if scheduled { "Scheduler" } else { "Owner" },
            &format!("workflow {id}"),
            "started",
        )?;
        tx.commit()?;
        steps
    };
    let app = app.clone();
    tokio::spawn(async move {
        let ok = tokio::select! {
            biased;
            _=stop.changed()=>false,
            reply=run_steps(&app,id,steps)=>reply.is_ok(),
        };
        if app
            .db
            .lock()
            .await
            .finish(id, if ok { "ok" } else { "failed" })
            .is_err()
        {
            eprintln!("Could not finalize workflow {id}");
        }
    });
    Ok(json!({"started":id}))
}

pub async fn admin(app: &App, op: &str, args: Value) -> Result<Value> {
    let id = args["id"].as_i64().unwrap_or(-1);
    if op == "workflow_run" {
        return launch(app, id, false).await;
    }
    let db = app.db.lock().await;
    match op {
        "workflow_save" => db.create_workflow(&app.jobs, serde_json::from_value(args)?),
        "workflow_delete" | "workflow_stop" => {
            let sql = if op == "workflow_stop" {
                "UPDATE workflows SET state=CASE WHEN state='running' THEN 'stopping' ELSE 'stopped' END,
                minutes=0,next_at=NULL WHERE id=? AND state!='stopping'"
            } else {
                "DELETE FROM workflows WHERE id=? AND state NOT IN ('running','stopping')"
            };
            ensure!(
                db.0.execute(sql, [id])? == 1,
                "Wait for running steps to finish"
            );
            db.audit("Owner", &format!("{op} {id}"), "ok")?;
            Ok(json!({"ok":true}))
        }
        _ => Ok(json!(db.workflows()?)),
    }
}

pub fn start(app: &App) {
    let gateway = Arc::downgrade(app);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Some(app) = gateway.upgrade() else {
                break;
            };
            let due = app
                .db
                .lock()
                .await
                .0
                .query_row(
                    "SELECT id FROM workflows WHERE next_at<=unixepoch() ORDER BY next_at LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional();
            if let Ok(Some(id)) = due {
                let _ = launch(&app, id, true).await;
            }
        }
    });
}
