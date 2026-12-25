//! Outbound requests are opt-in per destination. No messaging adapter ever
//! receives the owner key or a reusable agent credential.
mod chat;
mod outbox;
mod telegram;
mod webhook;
mod whatsapp;

use crate::{App, config::digest, store::Store};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{env, time::Duration};
use tokio::{net::TcpListener, sync::Notify, time::sleep};

pub struct Channels {
    client: reqwest::Client,
    telegram: Option<telegram::Bot>,
    whatsapp: Option<whatsapp::Business>,
    webhook: Option<webhook::Hook>,
    ntfy: Option<String>,
    chat: bool,
    job_token: Option<String>,
    paths: bool,
    wake: [Notify; 4],
}

const NAMES: [&str; 4] = ["telegram", "whatsapp", "webhook", "ntfy"];

fn required(key: &str) -> Result<String> {
    env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("Set {key} or remove the channel token"))
}

fn numeric(name: &str) -> Result<String> {
    let value = required(name)?;
    ensure!(
        value.len() <= 20 && value.bytes().all(|c| c.is_ascii_digit()),
        "{name} must contain digits only"
    );
    Ok(value)
}

impl Channels {
    pub fn load() -> Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(32))
                .build()?,
            telegram: telegram::Bot::load()?,
            whatsapp: whatsapp::Business::load()?,
            webhook: webhook::Hook::load()?,
            ntfy: env::var("AMCP_NTFY_URL")
                .ok()
                .map(|u| crate::oauth::endpoint(&u).map(|_| u))
                .transpose()?,
            chat: matches!(env::var("AMCP_OWNER_CHAT").as_deref(), Ok("true")),
            job_token: env::var("AMCP_CHAT_JOB_TOKEN").ok(),
            paths: matches!(env::var("AMCP_SHARE_PATHS").as_deref(), Ok("true")),
            wake: std::array::from_fn(|_| Notify::new()),
        })
    }

    fn binding(&self, name: &str) -> Option<String> {
        let target = match name {
            "telegram" => self.telegram.as_ref()?.identity(),
            "whatsapp" => self.whatsapp.as_ref()?.identity(),
            "webhook" => self.webhook.as_ref()?.identity(),
            "ntfy" => self.ntfy.clone()?,
            _ => return None,
        };
        Some(digest(format!(
            "{name}|{target}|{}|{}|{}",
            self.paths,
            self.chat,
            self.job_token.as_deref().map(digest).unwrap_or_default()
        )))
    }

    pub fn status(&self, db: &Store) -> Result<Value> {
        let mut state = json!({"share_paths":self.paths,"owner_chat":self.chat});
        for name in NAMES {
            state[name] =
                json!({"configured":self.binding(name).is_some(),"enabled":db.enabled(name)?});
        }
        Ok(state)
    }

    pub fn configure(&self, db: &Store, args: &Value) -> Result<Value> {
        let name = args["channel"].as_str().context("Missing channel name")?;
        ensure!(NAMES.contains(&name), "Unknown channel");
        let enabled = args["enabled"]
            .as_bool()
            .context("Choose a channel state")?;
        let binding = if enabled {
            Some(
                self.binding(name)
                    .context("Set the channel credentials and restart first")?,
            )
        } else {
            None
        };
        db.set_channel(name, binding.as_deref())?;
        self.wake();
        self.status(db)
    }

    pub fn wake(&self) {
        for event in &self.wake {
            event.notify_one();
        }
    }

    pub async fn start(&self, app: &App) -> Result<()> {
        for name in NAMES {
            app.db
                .lock()
                .await
                .reconcile(name, self.binding(name).as_deref())?;
        }
        // Keep pending payloads from accumulating when nobody has the console open.
        let weak = std::sync::Arc::downgrade(app);
        tokio::spawn(async move {
            loop {
                sleep(Duration::from_secs(30)).await;
                let Some(app) = weak.upgrade() else { break };
                if app.db.lock().await.expire().is_err() {
                    eprintln!("Could not expire pending approvals");
                }
            }
        });
        if let Some(hook) = &self.webhook {
            let listener = TcpListener::bind(("127.0.0.1", hook.port))
                .await
                .context("Cannot bind decision webhook")?;
            let router = webhook::router(app.clone());
            tokio::spawn(async move {
                if axum::serve(listener, router).await.is_err() {
                    eprintln!("Decision webhook stopped");
                }
            });
        }
        if let Some(wa) = &self.whatsapp {
            let listener = TcpListener::bind(("127.0.0.1", wa.port))
                .await
                .context("Cannot bind the WhatsApp webhook")?;
            let router = whatsapp::router(app.clone());
            tokio::spawn(async move {
                if axum::serve(listener, router).await.is_err() {
                    eprintln!("WhatsApp webhook stopped");
                }
            });
        }
        if self.telegram.is_some() {
            tokio::spawn(telegram::poll(app.clone()));
        }
        for (i, name) in NAMES.iter().enumerate() {
            if self.binding(name).is_some() {
                tokio::spawn(deliver(app.clone(), i));
            }
        }
        Ok(())
    }
}

async fn deliver(app: App, index: usize) {
    let channels = &app.channels;
    let name = NAMES[index];
    loop {
        let next = app.db.lock().await.pending_delivery(name, channels.paths);
        match next {
            Ok(Some(item)) => {
                // Drop the database guard during network I/O. Failure leaves
                // the original request in the local queue for review.
                let message = match name {
                    "telegram" => {
                        channels
                            .telegram
                            .as_ref()
                            .unwrap()
                            .send(&channels.client, &item)
                            .await
                    }
                    "whatsapp" => {
                        channels
                            .whatsapp
                            .as_ref()
                            .unwrap()
                            .send(&channels.client, &item)
                            .await
                    }
                    "webhook" => {
                        channels
                            .webhook
                            .as_ref()
                            .unwrap()
                            .send(&channels.client, &item)
                            .await
                    }
                    "ntfy" => channels
                        .client
                        .post(channels.ntfy.as_ref().unwrap())
                        .body(
                            item.card()
                                .replace("Approve once or reject.", "Review in the local console."),
                        )
                        .send()
                        .await
                        .ok()
                        .filter(|r| r.status().is_success())
                        .map(|_| item.nonce.clone()),
                    _ => unreachable!(),
                };
                if app
                    .db
                    .lock()
                    .await
                    .finish_delivery(name, &item.nonce, message.as_deref())
                    .is_err()
                {
                    eprintln!("Could not record {name} delivery");
                    return;
                }
                sleep(Duration::from_secs(1)).await;
            }
            Ok(None) => channels.wake[index].notified().await,
            Err(_) => sleep(Duration::from_secs(5)).await,
        }
    }
}

#[cfg(test)]
mod tests;
