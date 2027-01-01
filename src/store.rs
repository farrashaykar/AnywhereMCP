use crate::{
    config::{digest, secret},
    policy::{Policy, Rule},
};
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type Migration = fn(&Transaction<'_>) -> Result<()>;

// Ordered schema migrations. Each step runs once in a transaction and bumps
// PRAGMA user_version to its target. Append new steps; never edit old ones.
const MIGRATIONS: &[(i64, Migration)] = &[(1, migrate_0_to_1)];
const ACTIVITY_LIMIT: i64 = 1000;
pub(crate) const NOTE_LIMIT: i64 = 10_000;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Clock predates Unix epoch")
        .as_secs() as i64
}

fn connection_label(raw: &str) -> Result<&str> {
    let name = raw.trim();
    ensure!(
        !name.is_empty()
            && name.len() <= 48
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " _-.".contains(c))
            && !name.eq_ignore_ascii_case("Owner"),
        "Use a short display name"
    );
    Ok(name)
}

pub struct Store(pub(crate) Connection);

#[derive(Clone)]
pub struct Agent {
    pub id: i64,
    pub name: String,
    pub readonly: bool,
    pub expires: Option<i64>,
}

pub enum Access {
    Run(String, Value),
    Reply(Value),
}

impl Store {
    pub fn open(path: &Path, workspace: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(5000))?;
        migrate(&db)?;
        let root = workspace.canonicalize()?.to_string_lossy().into_owned();
        db.execute(
            "INSERT OR IGNORE INTO settings VALUES('workspace',?)",
            [&root],
        )?;
        let original: String = db.query_row(
            "SELECT value FROM settings WHERE key='workspace'",
            [],
            |r| r.get(0),
        )?;
        ensure!(
            original == root,
            "Use a separate state directory for each workspace"
        );
        db.execute(
            "INSERT OR IGNORE INTO settings VALUES('policy',?)",
            [serde_json::to_string(&Policy::default())?],
        )?;
        // Registered job definitions can change between starts.
        db.execute(
            "UPDATE approvals SET state='expired', args='{}' WHERE state IN ('pending','approved')",
            [],
        )?;
        db.execute(
            "UPDATE runs SET outcome='interrupted' WHERE outcome='running'",
            [],
        )?;
        db.execute("UPDATE workflows SET state='interrupted',next_at=NULL WHERE state IN ('running','stopping')",[])?;
        db.execute("UPDATE settings SET value=json_set(value, '$.rules.desktop', 'deny') WHERE key='policy' AND json_type(value,'$.rules.desktop') IS NULL",[])?;
        let s = Self(db);
        s.policy()?.validate()?;
        Ok(s)
    }
    pub fn policy(&self) -> Result<Policy> {
        let text: String =
            self.0
                .query_row("SELECT value FROM settings WHERE key='policy'", [], |r| {
                    r.get(0)
                })?;
        Ok(serde_json::from_str(&text)?)
    }

    pub fn audit(&self, actor: &str, op: &str, outcome: &str) -> Result<()> {
        self.0.execute(
            "INSERT INTO activity(at,actor,operation,outcome) VALUES (?,?,?,?)",
            params![now(), actor, op, outcome],
        )?;
        self.0.execute(
            "DELETE FROM activity WHERE id < COALESCE(
                (SELECT id FROM activity ORDER BY id DESC LIMIT 1 OFFSET ?1), 0)",
            [ACTIVITY_LIMIT - 1],
        )?;
        Ok(())
    }

    pub fn authenticate(&self, token: &str) -> Result<Agent> {
        ensure!(token.len() == 64, "Invalid token");
        Ok(self.0.query_row(
            "SELECT id,label,readonly,expires FROM agents
             WHERE digest=? AND (expires IS NULL OR expires>?) AND revoked=0",
            params![digest(token), now()],
            |r| {
                Ok(Agent {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    readonly: r.get(2)?,
                    expires: r.get(3)?,
                })
            },
        )?)
    }

    pub(crate) fn expire(&self) -> Result<()> {
        self.0.execute("UPDATE approvals SET state='expired', args='{}' WHERE expires<=? AND state IN ('pending','approved')",[now()])?;
        Ok(())
    }

    pub(crate) fn rows(&self, query: &str) -> Result<Vec<Value>> {
        self.0
            .prepare(query)?
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|s| Ok(serde_json::from_str(&s?)?))
            .collect()
    }

    fn approval_rows(&self) -> Result<Vec<Value>> {
        self.rows(
            "SELECT json_object(
                'id',a.id,'name',b.label,'agent',b.id,'tool',a.tool,'args',json(a.args),
                'expires',a.expires,'state',a.state,'deliveries',json((
                    SELECT json_group_object(channel,state) FROM deliveries WHERE request=a.id)))
             FROM approvals a JOIN agents b ON b.id=a.agent
             WHERE a.state IN ('pending','approved') ORDER BY a.rowid DESC LIMIT 50",
        )
    }

    fn event_rows(&self) -> Result<Vec<Value>> {
        self.rows(
            "SELECT json_object('actor',actor,'operation',operation,'outcome',outcome,'at',at)
             FROM activity ORDER BY id DESC LIMIT 100",
        )
    }

    pub fn approvals(&self) -> Result<Value> {
        self.expire()?;
        Ok(Value::Array(self.approval_rows()?))
    }

    pub fn logs(&self) -> Result<Value> {
        Ok(Value::Array(self.event_rows()?))
    }

    pub fn dashboard(&self) -> Result<Value> {
        self.expire()?;
        let agents=self.rows(
            "SELECT json_object('id',id,'name',label,'expires',expires,'readonly',readonly,
             'scope',json((SELECT grants FROM scopes WHERE agent=agents.id)))
             FROM agents WHERE revoked=0 AND (expires IS NULL OR expires>unixepoch()) ORDER BY id DESC"
        )?;
        let approvals = self.approval_rows()?;
        let events = self.event_rows()?;
        let memory=self.rows(
            "SELECT json_object('id',rowid,'kind',kind,'author',author,'created',created,'body',body)
             FROM memory ORDER BY rowid DESC LIMIT 50"
        )?;
        Ok(
            json!({"agents":agents,"approvals":approvals,"events":events,"memory":memory,"policy":self.policy()?}),
        )
    }

    // The owner console, CLI and messaging adapters share one decision point.
    pub(crate) fn decide(&self, id: &str, allow: bool, source: &str) -> Result<()> {
        self.expire()?;
        let tx = self.0.unchecked_transaction()?;
        let state = if allow { "approved" } else { "rejected" };
        let changed = tx.execute(
            "UPDATE approvals
             SET state=?1, args=CASE WHEN ?1='rejected' THEN '{}' ELSE args END
             WHERE id=?2 AND state='pending' AND expires>?3
             AND EXISTS(SELECT 1 FROM agents WHERE agents.id=approvals.agent
                        AND revoked=0 AND (expires IS NULL OR expires>?3))",
            params![state, id, now()],
        )?;
        ensure!(changed == 1, "Request expired or already decided");
        self.audit(source, &format!("decision {id}"), state)?;
        tx.commit()?;
        Ok(())
    }

    pub fn admin(&mut self, op: &str, args: &Value) -> Result<Value> {
        if matches!(op, "approve" | "reject") {
            let id = args["id"].as_str().unwrap_or_default();
            self.decide(id, op == "approve", "Owner")?;
            return Ok(json!({"ok":true}));
        }
        self.expire()?;
        if op == "note" {
            let reply = self.memory(
                "Owner",
                if args["kind"] == "handoff" {
                    "handoff_create"
                } else {
                    "memory_save"
                },
                args,
            )?;
            self.audit("Owner", "note", "ok")?;
            return Ok(reply);
        }
        let tx = self.0.unchecked_transaction()?;
        let mut reply = json!({"ok":true});
        match op {
            "issue" => {
                let name = connection_label(args["name"].as_str().unwrap_or_default())?;
                let p = self.policy()?;
                ensure!(!p.paused, "Gateway paused");
                ensure!(
                    args["minutes"].is_null() || args["minutes"].is_i64(),
                    "Invalid duration"
                );
                for field in ["no_lease", "readonly"] {
                    ensure!(
                        args[field].is_null() || args[field].is_boolean(),
                        "Expected boolean setting"
                    );
                }
                let ttl = args["minutes"].as_i64().unwrap_or(p.lease_minutes.into());
                ensure!(ttl > 0 && ttl <= 1440, "Lease exceeds policy");
                let token = secret();
                let unlimited = args["no_lease"]
                    .as_bool()
                    .unwrap_or(args["minutes"].is_null() && p.no_lease);
                ensure!(
                    !unlimited || args["minutes"].is_null(),
                    "Choose a timed lease or no lease"
                );
                let expires = (!unlimited).then(|| now() + ttl * 60);
                let readonly = args["readonly"].as_bool().unwrap_or(p.readonly);
                tx.execute(
                    "INSERT INTO agents(label,digest,readonly,expires) VALUES (?,?,?,?)",
                    params![name, digest(&token), readonly, expires],
                )?;
                let id = tx.last_insert_rowid();
                if !args["scope"].is_null() {
                    tx.execute(
                        "INSERT INTO scopes VALUES (?,?)",
                        params![id, args["scope"].to_string()],
                    )?;
                }
                reply = json!({"token":token,"id":id,"expires":expires});
            }
            "connection_update" => {
                let id = args["id"].as_i64().unwrap_or(-1);
                let current: Option<(String, bool, Option<i64>)> = tx
                    .query_row(
                        "SELECT label,readonly,expires FROM agents
                         WHERE id=? AND revoked=0 AND (expires IS NULL OR expires>?)",
                        params![id, now()],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?;
                let Some((current_name, current_readonly, current_expires)) = current else {
                    bail!("Connection not found or no longer active");
                };
                let name = if args.get("name").is_some() {
                    connection_label(args["name"].as_str().unwrap_or_default())?.to_owned()
                } else {
                    current_name
                };
                let readonly = if args.get("readonly").is_some() {
                    args["readonly"]
                        .as_bool()
                        .ok_or_else(|| anyhow::anyhow!("Expected boolean setting"))?
                } else {
                    current_readonly
                };
                let expires = if args.get("minutes").is_some() || args.get("no_lease").is_some() {
                    ensure!(
                        args.get("minutes")
                            .is_none_or(|value| value.is_null() || value.is_i64()),
                        "Invalid duration"
                    );
                    ensure!(
                        args.get("no_lease")
                            .is_none_or(|value| value.is_null() || value.is_boolean()),
                        "Expected boolean setting"
                    );
                    let p = self.policy()?;
                    let minutes = args.get("minutes").cloned().unwrap_or(Value::Null);
                    let ttl = minutes.as_i64().unwrap_or(p.lease_minutes.into());
                    ensure!(ttl > 0 && ttl <= 1440, "Lease exceeds policy");
                    let unlimited = args
                        .get("no_lease")
                        .and_then(Value::as_bool)
                        .unwrap_or(minutes.is_null() && p.no_lease);
                    ensure!(
                        !unlimited || minutes.is_null(),
                        "Choose a timed lease or no lease"
                    );
                    (!unlimited).then(|| now() + ttl * 60)
                } else {
                    current_expires
                };
                tx.execute(
                    "UPDATE agents SET label=?,readonly=?,expires=? WHERE id=?",
                    params![name.as_str(), readonly, expires, id],
                )?;
                let security_changed = args.get("scope").is_some() || readonly != current_readonly;
                if let Some(scope) = args.get("scope") {
                    if scope.is_null() {
                        tx.execute("DELETE FROM scopes WHERE agent=?", [id])?;
                    } else {
                        tx.execute(
                            "INSERT OR REPLACE INTO scopes VALUES (?,?)",
                            params![id, scope.to_string()],
                        )?;
                    }
                }
                if security_changed {
                    tx.execute(
                        "UPDATE approvals SET state='expired',args='{}'
                         WHERE agent=? AND state IN ('pending','approved')",
                        [id],
                    )?;
                }
                reply = json!({
                    "ok": true,
                    "id": id,
                    "name": name,
                    "readonly": readonly,
                    "expires": expires
                });
            }
            "revoke" => {
                let id = args["id"].as_i64().unwrap_or(-1);
                ensure!(
                    tx.execute("UPDATE agents SET revoked=1 WHERE id=? AND revoked=0", [id])? == 1,
                    "Unknown lease"
                );
                tx.execute("UPDATE approvals SET state='expired',args='{}' WHERE agent=? AND state IN ('pending','approved')",[id])?;
            }
            "policy" => {
                let p: Policy = serde_json::from_value(args.clone())?;
                p.validate()?;
                tx.execute(
                    "UPDATE settings SET value=? WHERE key='policy'",
                    [serde_json::to_string(&p)?],
                )?;
                // A decision was made under the old policy. Never carry it forward.
                tx.execute("UPDATE approvals SET state='expired',args='{}' WHERE state IN ('approved','pending')",[])?;
            }
            "forget" => {
                tx.execute(
                    "DELETE FROM embeddings WHERE note=?",
                    [args["id"].as_i64().unwrap_or(-1)],
                )?;
                ensure!(
                    tx.execute(
                        "DELETE FROM memory WHERE rowid=?",
                        [args["id"].as_i64().unwrap_or(-1)]
                    )? == 1,
                    "Unknown note"
                );
            }
            _ => bail!("Unknown operation"),
        }
        let resource = if op == "issue" {
            reply["id"].to_string()
        } else {
            args.get("id").map(Value::to_string).unwrap_or_default()
        };
        self.audit("Owner", format!("{op} {resource}").trim(), "ok")?;
        tx.commit()?;
        Ok(reply)
    }

    pub fn check(&self, agent: &Agent, tool: &str, args: &Value) -> Result<Access> {
        self.expire()?;
        let policy = self.policy()?;
        ensure!(
            !policy.paused && agent.expires.is_none_or(|t| t > now()),
            "Access paused or expired"
        );
        if matches!(tool, "approval_status" | "approval_resume") {
            let id = args["id"].as_str().unwrap_or_default();
            let (state, name, stored): (String, String, String) = self
                .0
                .query_row(
                    "SELECT state,tool,args FROM approvals WHERE id=? AND agent=?",
                    params![id, agent.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?
                .ok_or_else(|| anyhow::anyhow!("Unknown approval"))?;
            if state != "approved" || tool == "approval_status" {
                return Ok(Access::Reply(json!({"status":state})));
            }
            ensure!(
                policy.resolve(&name, agent.readonly) == Rule::Ask,
                "Permission changed"
            );
            // Claim first. If the process crashes after this commit, never replay a side effect.
            let claimed = self.0.execute(
                "UPDATE approvals SET state='consumed',args='{}'
                 WHERE id=? AND state='approved' AND expires>?",
                params![id, now()],
            )?;
            ensure!(claimed == 1, "Approval unavailable");
            return Ok(Access::Run(name, serde_json::from_str(&stored)?));
        }
        if let Some(scope) = self.scope(agent.id)? {
            ensure!(
                scope.permits(tool, args),
                "Outside the scope of this connection"
            );
        }
        match policy.resolve(tool, agent.readonly) {
            Rule::Deny => bail!("Denied by policy"),
            Rule::Allow => Ok(Access::Run(tool.to_string(), args.clone())),
            Rule::Ask => {
                let body = serde_json::to_string(args)?;
                let existing: Option<String> = self
                    .0
                    .query_row(
                        "SELECT id FROM approvals WHERE agent=? AND tool=? AND args=?
                     AND state IN ('pending','approved')",
                        params![agent.id, tool, body],
                        |r| r.get(0),
                    )
                    .optional()?;
                let id = if let Some(id) = existing {
                    id
                } else {
                    let (count, owned): (i64, i64) = self.0.query_row(
                        "SELECT count(*),count(*) FILTER (WHERE agent=?)
                         FROM approvals WHERE state IN ('pending','approved')",
                        [agent.id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )?;
                    ensure!(
                        count < 32 && owned < 8,
                        "Approval queue full. Resolve outstanding requests first"
                    );
                    let id = secret()[..24].to_owned();
                    let expires = agent
                        .expires
                        .unwrap_or(i64::MAX)
                        .min(now() + 60 * i64::from(policy.approval_minutes));
                    let tx = self.0.unchecked_transaction()?;
                    tx.execute(
                        "INSERT INTO approvals VALUES (?,?,?,?,?,'pending')",
                        params![id, agent.id, tool, body, expires],
                    )?;
                    tx.execute(
                        "INSERT INTO deliveries(request,channel,nonce,state)
                                SELECT ?,name,lower(hex(randomblob(16))),'queued' FROM channels",
                        [&id],
                    )?;
                    tx.commit()?;
                    id
                };
                Ok(Access::Reply(
                    json!({"status":"approval_required","id":id,"next":"Wait for owner approval, then call approval_resume with this id."}),
                ))
            }
        }
    }

    pub fn memory(&mut self, actor: &str, tool: &str, args: &Value) -> Result<Value> {
        let kind = if tool.starts_with("handoff") {
            "handoff"
        } else {
            "note"
        };
        let body = args["body"].as_str().unwrap_or("").trim();
        ensure!(
            !body.is_empty() && body.len() <= 4096 && !body.contains('\0'),
            "Enter 1 to 4096 bytes of text"
        );
        ensure!(
            !contains_credential(body),
            "Remove credentials before saving to shared memory"
        );
        let savepoint = rusqlite::Savepoint::new(&mut self.0)?;
        let count: i64 =
            savepoint.query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
        ensure!(
            count < NOTE_LIMIT,
            "Shared memory is full ({NOTE_LIMIT} entries). Delete old entries before saving a new one."
        );
        savepoint.execute("INSERT INTO note_sequence DEFAULT VALUES", [])?;
        let id = savepoint.last_insert_rowid();
        savepoint.execute("DELETE FROM note_sequence WHERE id<>?", [id])?;
        savepoint.execute(
            "INSERT INTO memory(rowid,body,kind,author,created) VALUES (?,?,?,?,?)",
            params![id, body, kind, actor, now()],
        )?;
        savepoint.commit()?;
        Ok(json!({"saved":id}))
    }
}

pub(crate) fn contains_credential(body: &str) -> bool {
    body.contains("PRIVATE KEY-----")
        || body.to_ascii_lowercase().contains("authorization: bearer ")
        || body
            .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_'))
            .any(|word| {
                word.len() == 64 && word.bytes().all(|c| c.is_ascii_hexdigit())
                    || word.len() > 20
                        && ["sk-", "ghp_", "github_pat_", "xoxb-", "AKIA"]
                            .iter()
                            .any(|prefix| word.starts_with(prefix))
            })
}

fn migrate(db: &Connection) -> Result<()> {
    let mut version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    ensure!(version >= 0, "Invalid state database schema version");
    if let Some((latest, _)) = MIGRATIONS.last() {
        ensure!(
            version <= *latest,
            "State database schema version {version} is newer than this binary supports \
             ({latest}). Downgrade is not supported; use a binary that supports schema {version}."
        );
    }
    // Persistent PRAGMAs run only after the version check so opening a newer
    // database cannot change its journal mode before refusing the downgrade.
    db.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;",
    )?;
    for (target, step) in MIGRATIONS {
        if version >= *target {
            continue;
        }
        ensure!(
            version + 1 == *target,
            "No migration from state database schema version {version} to {target}"
        );
        let tx = db.unchecked_transaction()?;
        step(&tx)?;
        tx.pragma_update(None, "user_version", *target)?;
        tx.commit()?;
        version = *target;
    }
    if let Some((latest, _)) = MIGRATIONS.last() {
        ensure!(
            version == *latest,
            "State database migration did not reach schema version {latest}"
        );
    }
    Ok(())
}

// Migration 0 -> 1 creates the baseline schema. Databases from the first
// release have user_version 0 and channel DDL that predates the webhook
// channel, so rebuild those two tables in the same transaction. A restart
// expires pending cards and buttons.
fn migrate_0_to_1(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(include_str!("schema.sql"))?;
    tx.execute_batch(include_str!("channels/schema.sql"))?;
    let schema: String = tx.query_row(
        "SELECT sql FROM sqlite_schema WHERE name='channels'",
        [],
        |r| r.get(0),
    )?;
    if !schema.contains("'webhook'") {
        tx.execute_batch(
            "DROP TRIGGER close_deliveries; DROP TABLE deliveries; \
             ALTER TABLE channels RENAME TO old_channels;",
        )?;
        tx.execute_batch(include_str!("channels/schema.sql"))?;
        tx.execute_batch(
            "INSERT INTO channels SELECT * FROM old_channels; DROP TABLE old_channels;",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn fresh_store_records_schema_version_and_busy_timeout() -> Result<()> {
        let dir = tempdir()?;
        let db = Store::open(&dir.path().join("gateway.db"), dir.path())?;
        let version: i64 =
            db.0.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        assert_eq!(version, MIGRATIONS.last().unwrap().0);
        let timeout: i64 =
            db.0.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
        assert_eq!(timeout, 5000);
        Ok(())
    }

    #[test]
    fn upgrades_legacy_channel_schema_once() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("gateway.db");
        {
            let db = Connection::open(&path)?;
            db.execute_batch(include_str!("schema.sql"))?;
            db.execute_batch(
                "CREATE TABLE channels (
                    name TEXT PRIMARY KEY CHECK(name IN ('telegram','whatsapp','ntfy')),
                    binding TEXT NOT NULL
                );
                CREATE TABLE deliveries (
                    request TEXT NOT NULL REFERENCES approvals(id),
                    channel TEXT NOT NULL REFERENCES channels(name) ON DELETE CASCADE,
                    nonce TEXT NOT NULL UNIQUE,
                    message TEXT,
                    state TEXT NOT NULL CHECK(state IN ('queued','sent','failed')),
                    PRIMARY KEY(request,channel)
                );
                CREATE TRIGGER close_deliveries
                AFTER UPDATE OF state ON approvals WHEN NEW.state != 'pending'
                BEGIN
                    DELETE FROM deliveries WHERE request=NEW.id;
                END;
                CREATE TABLE received_commands (
                    fingerprint TEXT PRIMARY KEY,
                    received INTEGER NOT NULL
                );
                INSERT INTO channels VALUES('telegram','test');",
            )?;
        }
        let db = Store::open(&path, dir.path())?;
        let version: i64 =
            db.0.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        assert_eq!(version, MIGRATIONS.last().unwrap().0);
        let schema: String = db.0.query_row(
            "SELECT sql FROM sqlite_schema WHERE name='channels'",
            [],
            |row| row.get(0),
        )?;
        assert!(schema.contains("'webhook'"));
        let binding: String = db.0.query_row(
            "SELECT binding FROM channels WHERE name='telegram'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(binding, "test");
        drop(db);
        let reopened = Store::open(&path, dir.path())?;
        let version: i64 = reopened
            .0
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        assert_eq!(version, MIGRATIONS.last().unwrap().0);
        Ok(())
    }

    #[test]
    fn audit_keeps_a_capped_ring_of_recent_activity() -> Result<()> {
        let dir = tempdir()?;
        let db = Store::open(&dir.path().join("gateway.db"), dir.path())?;
        for i in 0..=ACTIVITY_LIMIT + 4 {
            db.audit("test", &format!("op {i}"), "ok")?;
        }
        let count: i64 =
            db.0.query_row("SELECT count(*) FROM activity", [], |row| row.get(0))?;
        assert_eq!(count, ACTIVITY_LIMIT);
        let oldest: String = db.0.query_row(
            "SELECT operation FROM activity ORDER BY id LIMIT 1",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(oldest, "op 5");
        let logs = db.logs()?;
        assert_eq!(logs.as_array().unwrap().len(), 100);
        assert_eq!(logs[0]["operation"], format!("op {}", ACTIVITY_LIMIT + 4));
        Ok(())
    }

    #[test]
    fn note_cap_returns_a_clear_error() -> Result<()> {
        let dir = tempdir()?;
        let mut db = Store::open(&dir.path().join("gateway.db"), dir.path())?;
        {
            let tx = db.0.transaction()?;
            for id in 1..=NOTE_LIMIT {
                tx.execute(
                    "INSERT INTO memory(rowid,body,kind,author,created) VALUES (?,'note','note','test',1)",
                    [id],
                )?;
            }
            tx.commit()?;
        }
        let error = db
            .memory("Owner", "memory_save", &json!({"body":"one more"}))
            .unwrap_err();
        assert!(error.to_string().contains("Shared memory is full"));
        let count: i64 =
            db.0.query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
        assert_eq!(count, NOTE_LIMIT);
        Ok(())
    }

    #[test]
    fn waits_for_an_external_writer_to_release_the_lock() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("gateway.db");
        let db = Store::open(&path, dir.path())?;
        let (ready, wait) = std::sync::mpsc::channel();
        let other = path.clone();
        let writer = std::thread::spawn(move || -> Result<()> {
            let blocker = Connection::open(other)?;
            blocker.execute_batch("BEGIN IMMEDIATE")?;
            ready.send(())?;
            std::thread::sleep(Duration::from_millis(200));
            blocker.execute_batch("COMMIT")?;
            Ok(())
        });
        wait.recv()?;
        let started = std::time::Instant::now();
        db.audit("test", "wait", "ok")?;
        assert!(started.elapsed() >= Duration::from_millis(150));
        writer.join().unwrap()?;
        Ok(())
    }

    #[test]
    fn failed_migration_rolls_back_and_keeps_version_zero() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("gateway.db");
        {
            let db = Connection::open(&path)?;
            db.execute_batch(include_str!("schema.sql"))?;
            db.execute_batch(
                "CREATE TABLE channels (name TEXT PRIMARY KEY, binding TEXT NOT NULL);
                CREATE TABLE deliveries (
                    request TEXT NOT NULL REFERENCES approvals(id),
                    channel TEXT NOT NULL REFERENCES channels(name) ON DELETE CASCADE,
                    nonce TEXT NOT NULL UNIQUE,
                    message TEXT,
                    state TEXT NOT NULL CHECK(state IN ('queued','sent','failed')),
                    PRIMARY KEY(request,channel)
                );
                CREATE TRIGGER close_deliveries
                AFTER UPDATE OF state ON approvals WHEN NEW.state != 'pending'
                BEGIN
                    DELETE FROM deliveries WHERE request=NEW.id;
                END;
                CREATE TABLE received_commands (
                    fingerprint TEXT PRIMARY KEY,
                    received INTEGER NOT NULL
                );
                INSERT INTO channels VALUES('telegram','test'),('invalid','x');",
            )?;
        }
        assert!(Store::open(&path, dir.path()).is_err());
        let db = Connection::open(&path)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let schema: String = db.query_row(
            "SELECT sql FROM sqlite_schema WHERE name='channels'",
            [],
            |row| row.get(0),
        )?;
        let rows: i64 = db.query_row("SELECT count(*) FROM channels", [], |row| row.get(0))?;
        assert_eq!(version, 0);
        assert!(!schema.contains("'webhook'"));
        assert_eq!(rows, 2);
        Ok(())
    }

    #[test]
    fn rejects_newer_schema_without_touching_it() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("gateway.db");
        let future = MIGRATIONS.last().unwrap().0 + 1;
        let before_mode: String = {
            let db = Connection::open(&path)?;
            db.pragma_update(None, "user_version", future)?;
            db.query_row("PRAGMA journal_mode", [], |row| row.get(0))?
        };
        let error = Store::open(&path, dir.path()).err().expect("must reject");
        assert!(error.to_string().contains("Downgrade is not supported"));
        let db = Connection::open(&path)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let after_mode: String = db.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        let objects: i64 =
            db.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
        assert_eq!(version, future);
        assert_eq!(after_mode, before_mode);
        assert_eq!(objects, 0);
        Ok(())
    }
}
