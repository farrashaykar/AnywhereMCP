//! Outbound requests are opt-in per destination. No messaging adapter ever
//! receives the owner key or a reusable agent credential.
mod chat;
mod outbox;
mod telegram;
mod webhook;
mod whatsapp;

use crate::{App, config::digest, secret, store::Store};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, time::Duration};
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

const CONFIG_FIELDS: [(&str, &[&str]); 4] = [
    ("telegram", &["AMCP_TELEGRAM_TOKEN", "AMCP_TELEGRAM_OWNER"]),
    (
        "whatsapp",
        &[
            "AMCP_WA_TOKEN",
            "AMCP_WA_PHONE_ID",
            "AMCP_WA_OWNER",
            "AMCP_WA_APP_SECRET",
            "AMCP_WA_VERIFY_TOKEN",
            "AMCP_WA_VERSION",
            "AMCP_WA_PORT",
        ],
    ),
    (
        "webhook",
        &[
            "AMCP_WEBHOOK_URL",
            "AMCP_WEBHOOK_SECRET",
            "AMCP_WEBHOOK_PORT",
        ],
    ),
    ("ntfy", &["AMCP_NTFY_URL"]),
];

fn channel_fields(name: &str) -> Option<&'static [&'static str]> {
    CONFIG_FIELDS
        .iter()
        .find(|(channel, _)| *channel == name)
        .map(|(_, fields)| *fields)
}

fn required_value<'a>(values: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str> {
    values
        .get(key)
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty())
        .with_context(|| format!("Set {key}"))
}

fn numeric_value(values: &BTreeMap<String, String>, key: &str) -> Result<String> {
    let value = required_value(values, key)?;
    ensure!(
        value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit()),
        "{key} must contain digits only"
    );
    Ok(value.to_owned())
}

fn validate_channel(name: &str, values: &BTreeMap<String, String>) -> Result<()> {
    match name {
        "telegram" => {
            let token = required_value(values, "AMCP_TELEGRAM_TOKEN")?;
            ensure!(
                token.contains(':')
                    && token
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b":_-".contains(&byte)),
                "Invalid Telegram token format"
            );
            let owner = numeric_value(values, "AMCP_TELEGRAM_OWNER")?.parse::<i64>()?;
            ensure!(owner > 0, "Set a private Telegram user ID");
        }
        "whatsapp" => {
            required_value(values, "AMCP_WA_TOKEN")?;
            let version = required_value(values, "AMCP_WA_VERSION")?;
            let major = version
                .strip_prefix('v')
                .and_then(|value| value.strip_suffix(".0"))
                .and_then(|value| value.parse::<u16>().ok());
            ensure!(
                major.is_some(),
                "AMCP_WA_VERSION must be a Graph version such as v23.0"
            );
            let verify = required_value(values, "AMCP_WA_VERIFY_TOKEN")?;
            ensure!(
                verify.len() >= 24,
                "Choose a dedicated WhatsApp verify token of at least 24 characters"
            );
            if let Some(port) = values
                .get("AMCP_WA_PORT")
                .map(String::as_str)
                .filter(|value| !value.is_empty())
            {
                let port = port.parse::<u16>()?;
                ensure!(port > 0, "Set a nonzero WhatsApp webhook port");
            }
            numeric_value(values, "AMCP_WA_PHONE_ID")?;
            numeric_value(values, "AMCP_WA_OWNER")?;
            required_value(values, "AMCP_WA_APP_SECRET")?;
        }
        "webhook" => {
            let url = required_value(values, "AMCP_WEBHOOK_URL")?;
            crate::oauth::endpoint(url)?;
            let signing = required_value(values, "AMCP_WEBHOOK_SECRET")?;
            ensure!(
                signing.len() >= 32,
                "Set a webhook secret of at least 32 bytes"
            );
            if let Some(port) = values
                .get("AMCP_WEBHOOK_PORT")
                .map(String::as_str)
                .filter(|value| !value.is_empty())
            {
                let port = port.parse::<u16>()?;
                ensure!(port != 0, "Set a nonzero webhook listener port");
            }
        }
        "ntfy" => {
            let url = required_value(values, "AMCP_NTFY_URL")?;
            crate::oauth::endpoint(url)?;
        }
        _ => anyhow::bail!("Unknown channel"),
    }
    Ok(())
}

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

    pub async fn configure_console(&self, app: &App, args: &Value) -> Result<Value> {
        let object = args.as_object().context("Expected channel configuration")?;
        ensure!(
            object
                .keys()
                .all(|key| matches!(key.as_str(), "channel" | "values" | "clear")),
            "Unknown channel setting"
        );
        let name = object
            .get("channel")
            .and_then(Value::as_str)
            .context("Missing channel name")?;
        let fields = channel_fields(name).context("Unknown channel")?;
        let clear = match object.get("clear") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => anyhow::bail!("Expected clear to be a boolean"),
        };
        if clear {
            ensure!(
                object.len() == 2 && object.contains_key("channel"),
                "Use clear on its own"
            );
            secret::remove_many(&app.home, fields)?;
            let db = app.db.lock().await;
            db.set_channel(name, None)?;
            db.audit("Owner", &format!("channel_config {name}"), "cleared")?;
            return Ok(json!({
                "saved": true,
                "cleared": true,
                "restart_required": true,
                "channels": self.status(&db)?,
            }));
        }
        let values = object
            .get("values")
            .and_then(Value::as_object)
            .context("Enter channel settings")?;
        let mut updates = Vec::new();
        for (key, raw) in values {
            ensure!(
                fields.contains(&key.as_str()),
                "Unknown setting for this channel"
            );
            let value = raw
                .as_str()
                .with_context(|| format!("Expected a string for {key}"))?;
            ensure!(!value.is_empty(), "{key} cannot be empty");
            updates.push((key.clone(), value.to_owned()));
        }
        ensure!(!updates.is_empty(), "Enter at least one setting");
        let mut merged: BTreeMap<String, String> = secret::read(&app.home)?.into_iter().collect();
        for (key, value) in &updates {
            merged.insert(key.clone(), value.clone());
        }
        validate_channel(name, &merged)?;
        secret::set_many(&app.home, &updates)?;
        let db = app.db.lock().await;
        db.set_channel(name, None)?;
        db.audit("Owner", &format!("channel_config {name}"), "saved")?;
        Ok(json!({
            "saved": true,
            "restart_required": true,
            "channels": self.status(&db)?,
        }))
    }

    pub async fn test(&self, app: &App, args: &Value) -> Result<Value> {
        let object = args.as_object().context("Expected channel name")?;
        ensure!(
            object.len() == 1 && object.contains_key("channel"),
            "Unknown channel setting"
        );
        let name = args["channel"].as_str().context("Missing channel name")?;
        ensure!(NAMES.contains(&name), "Unknown channel");
        ensure!(
            self.binding(name).is_some(),
            "Configure the channel and restart the gateway first"
        );
        ensure!(
            app.db.lock().await.enabled(name)?,
            "Enable the channel before testing it"
        );
        let message = "AnywhereMCP test notification. Approval buttons appear on real requests.";
        let sent = match name {
            "telegram" => {
                self.telegram
                    .as_ref()
                    .unwrap()
                    .reply(&self.client, message)
                    .await
            }
            "whatsapp" => {
                self.whatsapp
                    .as_ref()
                    .unwrap()
                    .reply(&self.client, message)
                    .await
            }
            "webhook" => self.webhook.as_ref().unwrap().test(&self.client).await,
            "ntfy" => self
                .client
                .post(self.ntfy.as_ref().unwrap())
                .body(message)
                .send()
                .await
                .is_ok_and(|response| response.status().is_success()),
            _ => unreachable!(),
        };
        app.db.lock().await.audit(
            name,
            "test_notification",
            if sent { "sent" } else { "failed" },
        )?;
        ensure!(
            sent,
            "Test notification failed. Check the provider credentials and Activity."
        );
        Ok(json!({"sent": true}))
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
