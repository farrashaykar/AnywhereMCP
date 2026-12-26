use crate::{
    config::{digest, secret},
    policy::{Policy, Rule},
};
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Clock predates Unix epoch")
        .as_secs() as i64
}

pub struct Store(pub(crate) Connection);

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
        db.execute_batch(include_str!("schema.sql"))?;
        // The first schema constrained channel names. Rebuild the two
        // related tables in one transaction. A restart expires all buttons.
        db.execute_batch(include_str!("channels/schema.sql"))?;
        let schema: String = db.query_row(
            "SELECT sql FROM sqlite_schema WHERE name='channels'",
            [],
            |r| r.get(0),
        )?;
        if !schema.contains("'webhook'") {
            let tx = db.unchecked_transaction()?;
            tx.execute_batch("DROP TRIGGER close_deliveries; DROP TABLE deliveries; ALTER TABLE channels RENAME TO old_channels;")?;
            tx.execute_batch(include_str!("channels/schema.sql"))?;
            tx.execute_batch(
                "INSERT INTO channels SELECT * FROM old_channels; DROP TABLE old_channels;",
            )?;
            tx.commit()?;
        }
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
                let name = args["name"].as_str().unwrap_or_default().trim();
                ensure!(
                    !name.is_empty()
                        && name.len() <= 48
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || " _-.".contains(c))
                        && !name.eq_ignore_ascii_case("Owner"),
                    "Use a short display name"
                );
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
