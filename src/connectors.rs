//! Each named connector pins its destination at startup. Enabling a changed
//! definition requires a new owner decision, even if the job name is reused.
use crate::{App, config::digest, harness::Jobs, store::Store};
use anyhow::{Context, Result, ensure};
use ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};

#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Connector {
    GitLog,
    Sqlite { database: PathBuf, view: String },
    Github { repository: String },
}

impl Connector {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::GitLog => (),
            Self::Sqlite { database, view } => {
                ensure!(
                    database.is_absolute()
                        && database.is_file()
                        && !view.is_empty()
                        && view.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                    "Expected an absolute database path and a simple view name"
                );
            }
            Self::Github { repository } => {
                let parts: Vec<_> = repository.split('/').collect();
                ensure!(
                    parts.len() == 2
                        && parts.iter().all(|s| !s.is_empty()
                            && !matches!(*s, "." | "..")
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))),
                    "Use owner/repository"
                );
            }
        }
        Ok(())
    }
    fn binding(&self, name: &str) -> Result<String> {
        Ok(digest(serde_json::to_vec(&(name, self))?))
    }
}

#[derive(Default)]
pub struct Vault(Option<LessSafeKey>);

impl Vault {
    pub fn load() -> Result<Self> {
        let Some(value) = std::env::var_os("AMCP_VAULT_KEY") else {
            return Ok(Self::default());
        };
        let bytes =
            hex::decode(value.to_str().unwrap_or_default()).context("Expected a hex vault key")?;
        let key = UnboundKey::new(&aead::CHACHA20_POLY1305, &bytes)
            .map_err(|_| anyhow::anyhow!("Expected a 32-byte vault key"))?;
        Ok(Self(Some(LessSafeKey::new(key))))
    }
    fn seal(&self, binding: &str, secret: &str) -> Result<Vec<u8>> {
        ensure!(
            (1..=512).contains(&secret.len()) && secret.bytes().all(|b| b.is_ascii_graphic()),
            "Invalid token format"
        );
        let nonce = rand::random::<[u8; 12]>();
        let mut data = secret.as_bytes().to_vec();
        self.0
            .as_ref()
            .context("Set AMCP_VAULT_KEY first")?
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(binding.as_bytes()),
                &mut data,
            )
            .map_err(|_| anyhow::anyhow!("Could not seal token"))?;
        Ok([nonce.as_slice(), &data].concat())
    }
    fn open(&self, binding: &str, mut data: Vec<u8>) -> Result<String> {
        let (nonce, data) = data.split_at_mut_checked(12).context("Bad vault record")?;
        let bytes = self
            .0
            .as_ref()
            .context("Vault locked")?
            .open_in_place(
                Nonce::assume_unique_for_key(nonce.try_into()?),
                Aad::from(binding.as_bytes()),
                data,
            )
            .map_err(|_| anyhow::anyhow!("Vault key or record changed"))?;
        Ok(std::str::from_utf8(bytes)?.to_owned())
    }
    pub fn status(&self, db: &Store, jobs: &Jobs) -> Result<Value> {
        let mut entries = json!({});
        for (name, job) in jobs {
            if let Some(spec) = &job.connector {
                let (enabled,stored)=db.0.query_row("SELECT enabled,secret IS NOT NULL FROM connectors WHERE name=? AND binding=?",params![name,spec.binding(name)?],|r|Ok((r.get::<_,bool>(0)?,r.get::<_,bool>(1)?))).optional()?.unwrap_or_default();
                entries[name] = json!({"enabled":enabled,"stored":stored});
            }
        }
        Ok(json!({"unlocked":self.0.is_some(),"entries":entries}))
    }

    pub fn update(&self, db: &Store, jobs: &Jobs, args: &Value) -> Result<Value> {
        let name = args["name"].as_str().context("Missing connector")?;
        let spec = jobs
            .get(name)
            .and_then(|j| j.connector.as_ref())
            .context("Unknown connector")?;
        let binding = spec.binding(name)?;
        let tx = db.0.unchecked_transaction()?;
        let action = args["action"].as_str().context("Missing action")?;
        match action {
            "enable" | "disable" => {
                tx.execute("INSERT INTO connectors(name,binding,enabled) VALUES(?,?,?) ON CONFLICT(name) DO UPDATE SET enabled=excluded.enabled, secret=CASE WHEN binding=excluded.binding THEN secret END, binding=excluded.binding", params![name,binding,action=="enable"])?;
            }
            "save" => {
                ensure!(
                    matches!(spec, Connector::Github { .. }),
                    "This connector does not use credentials"
                );
                let blob = self.seal(&binding, args["token"].as_str().context("Missing token")?)?;
                tx.execute("INSERT OR REPLACE INTO connectors(name,binding,secret,enabled) VALUES(?,?,?,0)",params![name,binding,blob])?;
            }
            "forget" => {
                tx.execute("DELETE FROM connectors WHERE name=?", [name])?;
            }
            _ => anyhow::bail!("Unknown connector action"),
        }
        db.audit("Owner", &format!("connector/{name}"), action)?;
        tx.commit()?;
        Ok(json!({"ok":true}))
    }
}

pub async fn run(app: &App, name: &str, spec: &Connector) -> Result<Value> {
    let binding = spec.binding(name)?;
    let secret: Option<Vec<u8>> = app
        .db
        .lock()
        .await
        .0
        .query_row(
            "SELECT secret FROM connectors WHERE name=? AND binding=? AND enabled=1",
            params![name, binding],
            |r| r.get(0),
        )
        .optional()?
        .context("Connector disabled")?;
    match spec {
        Connector::GitLog => {
            crate::harness::run_process(&app.config.workspace, &app.jobs, "git_log", &json!({}))
                .await
        }
        Connector::Sqlite { database, view } => {
            let database = database.clone();
            let view = view.clone();
            tokio::task::spawn_blocking(move || report(database, view))
                .await?
                .map_err(|_| anyhow::anyhow!("Report unavailable or too large"))
        }
        Connector::Github { repository } => {
            let token = app
                .vault
                .open(&binding, secret.context("Missing GitHub token")?)?;
            let mut response = crate::remote::client()?
                .get(format!("https://api.github.com/repos/{repository}"))
                .bearer_auth(&token)
                .send()
                .await?;
            let data = crate::remote::read_json(&mut response).await?;
            let result = json!({"ok":true,"repository":repository,"branch":data["default_branch"],"issues":data["open_issues_count"],"pushed_at":data["pushed_at"]});
            ensure!(
                !result.to_string().contains(&token),
                "Unexpected provider response"
            );
            Ok(result)
        }
    }
}

fn report(path: PathBuf, view: String) -> Result<Value> {
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_millis(250))?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")?;
    db.query_row(
        "SELECT 1 FROM sqlite_schema WHERE type='view' AND name=?",
        [&view],
        |_| Ok(()),
    )?;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    db.progress_handler(1000, Some(move || std::time::Instant::now() > deadline))?;
    db.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH, 96 * 1024)?;
    let mut stmt = db.prepare(&format!("SELECT * FROM main.\"{view}\" LIMIT 100"))?;
    let columns = stmt.column_names().map(str::to_owned).collect::<Vec<_>>();
    let mut rows = stmt.query([])?;
    let mut data = Vec::new();
    let mut total = serde_json::to_vec(&columns)?.len();
    while let Some(row) = rows.next()? {
        let mut values = Vec::new();
        for i in 0..columns.len() {
            use rusqlite::types::ValueRef::*;
            let v = match row.get_ref(i)? {
                Null => Value::Null,
                Integer(n) => json!(n),
                Real(n) => json!(n),
                Text(s) => json!(std::str::from_utf8(s)?),
                Blob(_) => anyhow::bail!("Unsupported binary cell"),
            };
            total += serde_json::to_vec(&v)?.len() + 1;
            ensure!(total <= 96 * 1024);
            values.push(v);
        }
        data.push(values);
    }
    Ok(json!({"ok":true,"columns":columns,"rows":data}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vault_pins_records_to_a_connector() -> Result<()> {
        let vault = Vault(Some(LessSafeKey::new(
            UnboundKey::new(&aead::CHACHA20_POLY1305, &rand::random::<[u8; 32]>()).unwrap(),
        )));
        let encrypted = vault.seal("one", "sample")?;
        assert_eq!(vault.open("one", encrypted.clone())?, "sample");
        assert!(vault.open("two", encrypted.clone()).is_err());
        assert!(Vault::default().open("one", encrypted).is_err());
        Ok(())
    }
}
