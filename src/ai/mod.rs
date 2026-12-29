mod chat;
pub mod memory;
mod provider;

use crate::{App, store::Store};
use anyhow::{Context, Result, ensure};
use provider::Providers;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Provider {
    Ollama,
    Compatible,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Task {
    Chat,
    Embedding,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Model {
    provider: Provider,
    name: String,
    endpoint: String,
    #[serde(default)]
    allow_remote: bool,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Keyword,
    Semantic,
    Hybrid,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    chat: Option<Model>,
    embedding: Option<Model>,
    mode: Mode,
    threshold: f64,
    retention_days: u32,
}

pub struct Ai {
    providers: Providers,
    index: Mutex<()>,
    initial: Settings,
}

impl Ai {
    #[cfg(test)]
    pub(crate) fn use_fixture(&mut self, url: &str) {
        self.providers.ollama.base = url.into();
        self.initial.chat = Some(Model {
            endpoint: url.into(),
            name: "test".into(),
            provider: Provider::Ollama,
            allow_remote: false,
        });
    }
    pub fn load() -> Result<Self> {
        let providers = Providers::load()?;
        let local = providers.endpoint(Task::Chat, Provider::Ollama);
        let chat = std::env::var("AMCP_OLLAMA_MODEL")
            .ok()
            .filter(|s| !s.trim().is_empty() && !local.remote)
            .map(|name| Model {
                provider: Provider::Ollama,
                name,
                endpoint: local.base.clone(),
                allow_remote: false,
            });
        Ok(Self {
            providers,
            index: Mutex::new(()),
            initial: Settings {
                chat,
                embedding: None,
                mode: Mode::Keyword,
                threshold: 0.3,
                retention_days: 0,
            },
        })
    }
    fn settings(&self, db: &Store) -> Result<Settings> {
        let saved: Option<String> =
            db.0.query_row("SELECT value FROM settings WHERE key='ai'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(match saved {
            None => self.initial.clone(),
            Some(text) => serde_json::from_str(&text)?,
        })
    }
    pub fn status(&self, db: &Store) -> Result<Value> {
        let cfg = self.settings(db)?;
        let endpoints = |task| {
            let info = |provider| {
                let ep = self.providers.endpoint(task, provider);
                json!({"base":ep.base,"remote":ep.remote})
            };
            json!({"ollama":info(Provider::Ollama),"compatible":info(Provider::Compatible)})
        };
        let (indexed,dimensions,total):(i64,i64,i64)=db.0.query_row(
            "SELECT count(*),coalesce(max(length(vector))/4,0),(SELECT count(*) FROM memory) FROM embeddings",
            [],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        Ok(
            json!({"settings":cfg,"indexed":indexed,"dimensions":dimensions,"total":total,
            "endpoints":{"embedding":endpoints(Task::Embedding),"chat":endpoints(Task::Chat)}}),
        )
    }
    pub fn prune(&self, db: &Store) -> Result<()> {
        let days = self.settings(db)?.retention_days;
        if days > 0 {
            let cutoff = crate::store::now() - 86400 * i64::from(days);
            let tx = db.0.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM embeddings WHERE note IN (SELECT rowid FROM memory WHERE created<?)",
                [cutoff],
            )?;
            if tx.execute("DELETE FROM memory WHERE created<?", [cutoff])? > 0 {
                db.audit("Gateway", "memory_retention", "ok")?;
            }
            tx.commit()?;
        }
        Ok(())
    }

    fn configure(&self, db: &Store, cfg: Settings) -> Result<Value> {
        ensure!(
            (0.0..=1.0).contains(&cfg.threshold) && cfg.retention_days <= 36500,
            "Invalid threshold or retention period"
        );
        ensure!(
            cfg.embedding.is_some() || cfg.mode == Mode::Keyword,
            "Choose an embedding model first"
        );
        if let Some(model) = &cfg.embedding {
            self.providers.checked(Task::Embedding, model)?;
        }
        if let Some(model) = &cfg.chat {
            self.providers.checked(Task::Chat, model)?;
        }
        let tx = db.0.unchecked_transaction()?;
        if self.settings(db)?.embedding != cfg.embedding {
            tx.execute("DELETE FROM embeddings", [])?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES('ai',?)",
            [serde_json::to_string(&cfg)?],
        )?;
        db.audit("Owner", "model_settings", "ok")?;
        tx.commit()?;
        self.prune(db)?;
        self.status(db)
    }
}

pub async fn admin(app: &App, op: &str, args: Value) -> Result<Value> {
    let ai = &app.ai;
    let providers = &ai.providers;
    match op {
        "models" => {
            providers
                .list(
                    serde_json::from_value(args["task"].clone())?,
                    serde_json::from_value(args["provider"].clone())?,
                )
                .await
        }
        "test_model" => {
            let model = serde_json::from_value(args["model"].clone())?;
            match serde_json::from_value(args["task"].clone())? {
                Task::Embedding => {
                    Ok(json!({"dimensions":providers.embed(&model,"Connection test").await?.len()}))
                }
                Task::Chat => {
                    let reply = providers
                        .chat(
                            &model,
                            vec![json!({"role":"user","content":"Reply OK."})],
                            &[],
                        )
                        .await?;
                    ensure!(
                        reply["content"]
                            .as_str()
                            .is_some_and(|s| !s.trim().is_empty()),
                        "Empty chat response"
                    );
                    Ok(json!({"ok":true}))
                }
            }
        }
        "ai" => {
            let _guard = ai
                .index
                .try_lock()
                .context("Index busy. Try again in a moment")?;
            let db = app.db.lock().await;
            if args == json!({}) {
                ai.status(&db)
            } else {
                ai.configure(&db, serde_json::from_value(args)?)
            }
        }
        "rebuild" | "clear_index" => {
            let _guard = ai
                .index
                .try_lock()
                .context("Index busy. Try again in a moment")?;
            if op == "rebuild" {
                let settings = ai.settings(&*app.db.lock().await)?;
                memory::index(
                    app,
                    settings
                        .embedding
                        .as_ref()
                        .context("Select an embedding model")?,
                    true,
                )
                .await?;
            }
            let db = app.db.lock().await;
            if op == "clear_index" {
                db.0.execute("DELETE FROM embeddings", [])?;
            }
            db.audit("Owner", op, "ok")?;
            ai.status(&db)
        }
        "search" => memory::search(app, &args, "all").await,
        "export_memory" => {
            let db = app.db.lock().await;
            db.audit("Owner", "export_memory", "ok")?;
            memory::export(&db, args["after"].as_i64().unwrap_or(0))
        }
        "run_proposal" => {
            let token = args["token"].as_str().context("Enter an agent token")?;
            let tool = args["tool"].as_str().context("Missing tool")?;
            crate::mcp::call(app, token, tool, args["args"].clone()).await
        }
        _ => chat::reply(app, args).await,
    }
}
