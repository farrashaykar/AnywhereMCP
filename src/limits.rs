//! MCP Streamable HTTP is stateless. Count live tool requests by authenticated
//! agent ID across transports. A token can optionally hold its slot between calls.
use crate::{
    Config,
    store::{Store, now},
};
use anyhow::{Context, Result, ensure};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    agents: u32,
    calls: u32,
    idle_seconds: u32,
    pub tunnels: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            agents: 8,
            calls: 8,
            idle_seconds: 0,
            tunnels: 1,
        }
    }
}

impl Store {
    pub fn limits(&self) -> Result<Limits> {
        let raw: Option<String> = self
            .0
            .query_row("SELECT value FROM settings WHERE key='limits'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(raw
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default())
    }
}

struct Session {
    running: u32,
    finished: Option<Instant>,
}
type Active = BTreeMap<i64, Session>;
#[derive(Default)]
pub struct Sessions(Mutex<Active>);

pub struct Permit<'a> {
    sessions: &'a Sessions,
    id: i64,
    pub admitted: bool,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut active = self.sessions.lock();
        if let Some(item) = active.get_mut(&self.id) {
            item.running -= 1;
            if self.admitted {
                item.finished = Some(Instant::now());
            }
            if item.running == 0 && item.finished.is_none() {
                active.remove(&self.id);
            }
        }
    }
}

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, Active> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }

    fn current(&self, db: &Store, limits: Limits) -> Result<MutexGuard<'_, Active>> {
        let mut active = self.lock();
        let idle = Duration::from_secs(u64::from(limits.idle_seconds));
        active.retain(|_, session| {
            session.running > 0 || session.finished.is_some_and(|when| when.elapsed() < idle)
        });
        // Revocation and token expiry release idle slots, never running calls.
        let mut remove = Vec::new();
        for (&id, _) in active.iter().filter(|(_, s)| s.running == 0) {
            let valid: bool = db.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM agents WHERE id=? AND revoked=0
                               AND (expires IS NULL OR expires>?))",
                rusqlite::params![id, now()],
                |r| r.get(0),
            )?;
            if !valid {
                remove.push(id);
            }
        }
        for id in remove {
            active.remove(&id);
        }
        Ok(active)
    }

    pub fn reserve(&self, db: &Store, id: i64) -> Result<Permit<'_>> {
        let limits = db.limits()?;
        let mut active = self.current(db, limits)?;
        ensure!(
            active.contains_key(&id) || active.len() < limits.agents as usize,
            "Active agent limit reached. Retry after the current agent is idle"
        );
        ensure!(
            active.values().map(|s| s.running).sum::<u32>() < limits.calls,
            "Parallel call limit reached. Retry later"
        );
        active
            .entry(id)
            .or_insert(Session {
                running: 0,
                finished: None,
            })
            .running += 1;
        Ok(Permit {
            sessions: self,
            id,
            admitted: false,
        })
    }

    pub fn status(&self, db: &Store) -> Result<Value> {
        let limits = db.limits()?;
        let active = self.current(db, limits)?;
        let entries = active
            .iter()
            .map(|(id, session)| {
                let remaining = session
                    .finished
                    .filter(|_| session.running == 0)
                    .map(|last| {
                        u64::from(limits.idle_seconds).saturating_sub(last.elapsed().as_secs())
                    });
                json!({"id": id, "running": session.running, "remaining": remaining})
            })
            .collect::<Vec<_>>();
        Ok(json!({"limits":limits,"active":entries}))
    }

    pub fn update(&self, db: &Store, config: &Config, args: Value) -> Result<Value> {
        let mut settings = json!(db.limits()?);
        for (field, value) in args.as_object().context("Expected access settings")? {
            ensure!(settings.get(field).is_some(), "Unknown concurrency setting");
            if !value.is_null() {
                settings[field] = value.clone();
            }
        }
        let limits: Limits = serde_json::from_value(settings)?;
        ensure!(
            (1..=8).contains(&limits.agents)
                && (1..=8).contains(&limits.calls)
                && (1..=8).contains(&limits.tunnels)
                && limits.idle_seconds <= 3600,
            "Use 1 to 8 agents, calls and hostnames, and 0 to 3600 idle seconds"
        );
        ensure!(
            db.hosts(config)?.len() <= limits.tunnels,
            "Remove extra tunnel URLs first"
        );
        let mut active = self.lock();
        ensure!(
            active.values().filter(|s| s.running > 0).count() <= limits.agents as usize
                && active.values().map(|s| s.running).sum::<u32>() <= limits.calls,
            "Wait for active calls before lowering limits"
        );
        let tx = db.0.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES('limits',?)",
            [serde_json::to_string(&limits)?],
        )?;
        db.audit("Owner", "access_limits", "ok")?;
        tx.commit()?;
        active.retain(|_, s| s.running > 0);
        drop(active);
        self.status(db)
    }

    pub fn release(&self, db: &Store, args: &Value) -> Result<Value> {
        let id = args["id"].as_i64().context("Choose an agent ID")?;
        let mut active = self.current(db, db.limits()?)?;
        ensure!(
            active.get(&id).is_some_and(|s| s.running == 0),
            "Only an idle agent slot can be released"
        );
        active.remove(&id);
        db.audit("Owner", &format!("release_slot {id}"), "ok")?;
        Ok(json!({"ok":true}))
    }
}
