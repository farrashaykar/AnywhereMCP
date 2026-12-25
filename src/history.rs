//! Owner-only file recovery and bounded execution records. Never attach
//! command arguments, file contents or model responses to run metadata.
use crate::{
    App,
    config::digest,
    store::{Store, now},
    workspace,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::time::Instant;

impl Store {
    fn backups(&self) -> Result<bool> {
        Ok(self
            .0
            .query_row(
                "SELECT value='on' FROM settings WHERE key='checkpoints'",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    pub fn history(&self) -> Result<Value> {
        let checks = self.rows(
            "SELECT json_object('id',id,'at',at,'actor',actor,'path',path,
          'new',original IS NULL) FROM checkpoints ORDER BY id DESC",
        )?;
        let runs=self.rows("SELECT json_object('id',id,'at',at,'actor',actor,'tool',tool,
          'outcome',outcome,'ms',elapsed_ms) FROM runs ORDER BY outcome='running' DESC,id DESC LIMIT 100")?;
        Ok(json!({"enabled":self.backups()?,"checkpoints":checks,"runs":runs}))
    }

    pub fn start_run(&self, actor: &str, tool: &str) -> Result<i64> {
        self.0.execute(
            "INSERT INTO runs(at,actor,tool,outcome) VALUES (?,?,?,'running')",
            params![now(), actor, tool],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    fn finish_run(&self, id: i64, outcome: &str, start: Instant) -> Result<()> {
        self.0.execute(
            "UPDATE runs SET outcome=?,elapsed_ms=? WHERE id=?",
            params![outcome, start.elapsed().as_millis() as i64, id],
        )?;
        self.0.execute(
            "DELETE FROM runs WHERE outcome!='running' AND id <= (SELECT max(id)-500 FROM runs)",
            [],
        )?;
        Ok(())
    }
}

// A client can disconnect before its handler returns. Finalize the run even
// when the future is dropped, and reconcile any remaining runs on startup.
pub struct Run {
    app: App,
    id: i64,
    started: Instant,
    complete: bool,
}
impl Run {
    pub fn new(app: &App, id: i64) -> Self {
        Self {
            app: app.clone(),
            id,
            started: Instant::now(),
            complete: false,
        }
    }
    pub async fn finish(mut self, outcome: &str) -> Result<()> {
        self.app
            .db
            .lock()
            .await
            .finish_run(self.id, outcome, self.started)?;
        self.complete = true;
        Ok(())
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        if !self.complete {
            let (app, id, start) = (self.app.clone(), self.id, self.started);
            tokio::spawn(async move {
                let _ = app.db.lock().await.finish_run(id, "interrupted", start);
            });
        }
    }
}

pub async fn write(app: &App, actor: &str, args: Value) -> Result<Value> {
    let guard = app.files.clone().lock_owned().await;
    let enabled = app.db.lock().await.backups()?;
    let prepared = if enabled {
        let original = if args["expected_sha256"] == "new" {
            None
        } else {
            let version = workspace::run(&guard, "read_file", &args)?;
            ensure!(
                version["sha256"] == args["expected_sha256"],
                "Revision changed"
            );
            Some(
                version["content"]
                    .as_str()
                    .context("Expected text")?
                    .to_owned(),
            )
        };
        let hash = digest(args["content"].as_str().context("Missing content")?);
        let db = app.db.lock().await;
        db.0.execute(
            "INSERT INTO checkpoints(at,actor,path,original,written_hash) VALUES(?,?,?,?,?)",
            params![now(), actor, args["path"].as_str(), original, hash],
        )?;
        Some(db.0.last_insert_rowid())
    } else {
        None
    };
    let (guard, result) = tokio::task::spawn_blocking(move || {
        let output = workspace::run(&guard, "write_file", &args);
        (guard, output)
    })
    .await?;
    if let Some(id) = prepared {
        let db = app.db.lock().await;
        if result.is_err() {
            db.0.execute("DELETE FROM checkpoints WHERE id=?", [id])?;
        } else {
            db.0.execute("DELETE FROM checkpoints WHERE id NOT IN (SELECT id FROM checkpoints ORDER BY id DESC LIMIT 20)",[])?;
        }
    }
    drop(guard);
    result
}

pub async fn admin(app: &App, op: &str, args: &Value) -> Result<Value> {
    let guard = app.files.lock().await;
    let db = app.db.lock().await;
    match op {
        "checkpoints" => {
            let enabled = args["enabled"].as_bool().context("Choose on or off")?;
            let tx = db.0.unchecked_transaction()?;
            tx.execute(
                "INSERT OR REPLACE INTO settings VALUES('checkpoints',?)",
                [if enabled { "on" } else { "off" }],
            )?;
            if !enabled {
                tx.execute("DELETE FROM checkpoints", [])?;
            }
            db.audit("Owner", op, if enabled { "on" } else { "off" })?;
            tx.commit()?;
        }
        "preview" => {
            db.expire()?;
            let id = args["id"].as_str().context("Expected approval id")?;
            let text: String = db.0.query_row(
                "SELECT args FROM approvals WHERE id=? AND state='pending' AND tool='write_file'",
                [id],
                |r| r.get(0),
            )?;
            let request: Value = serde_json::from_str(&text)?;
            let original = if request["expected_sha256"] == "new" {
                Value::Null
            } else {
                let current = workspace::run(&guard, "read_file", &request)?;
                ensure!(
                    current["sha256"] == request["expected_sha256"],
                    "File changed since the request. Reject this write."
                );
                current["content"].clone()
            };
            return Ok(json!({"original":original,"proposed":request["content"]}));
        }
        "rollback" => {
            let id = args["id"].as_i64().context("Expected checkpoint id")?;
            let (path, original, hash): (String, Option<String>, String) = db.0.query_row(
                "SELECT path,original,written_hash FROM checkpoints WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            if let Some(body) = original {
                workspace::run(
                    &guard,
                    "write_file",
                    &json!({"path":path,"content":body,"expected_sha256":hash}),
                )?;
            } else {
                workspace::remove_created(&guard, &path, &hash)?;
            }
            db.0.execute("DELETE FROM checkpoints WHERE id=?", [id])?;
            db.audit("Owner", &format!("rollback {id}"), "ok")?;
        }
        _ => anyhow::bail!("Unknown operation"),
    }
    Ok(json!({"ok":true}))
}
