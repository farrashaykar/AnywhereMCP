use super::{numeric, outbox::Delivery, required};
use crate::App;
use anyhow::{Result, ensure};
use reqwest::Client;
use serde_json::{Value, json};
use std::{env, time::Duration};
use tokio::time::sleep;

pub struct Bot {
    endpoint: String,
    owner: i64,
}

impl Bot {
    pub fn load() -> Result<Option<Self>> {
        if env::var_os("AMCP_TELEGRAM_TOKEN").is_none() {
            return Ok(None);
        }
        let token = required("AMCP_TELEGRAM_TOKEN")?;
        ensure!(
            token.contains(':')
                && token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b":_-".contains(&b)),
            "Invalid Telegram token format"
        );
        let owner = numeric("AMCP_TELEGRAM_OWNER")?.parse::<i64>()?;
        ensure!(owner > 0, "Set a private Telegram user ID");
        Ok(Some(Self {
            endpoint: format!("https://api.telegram.org/bot{token}"),
            owner,
        }))
    }

    #[cfg(test)]
    pub(super) fn fixture(endpoint: String) -> Self {
        Self {
            owner: 42,
            endpoint,
        }
    }

    pub fn identity(&self) -> String {
        format!("{}|{}", self.owner, self.endpoint)
    }

    async fn post(&self, client: &Client, method: &str, body: Value) -> Option<Value> {
        // Error strings from the HTTP client may contain the bot token.
        let url = format!("{}/{method}", self.endpoint);
        let mut data = client
            .post(url)
            .json(&body)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json::<Value>()
            .await
            .ok()?;
        (data["ok"] == true).then(|| data["result"].take())
    }

    fn card(&self, d: &Delivery) -> Value {
        let mut buttons = vec![];
        if d.remote_allowed() {
            buttons
                .push(json!({"text":"Approve once","callback_data":format!("approve:{}",d.nonce)}));
        }
        buttons.push(json!({"text":"Reject","callback_data":format!("reject:{}",d.nonce)}));
        json!({"chat_id":self.owner,"text":d.card(),"protect_content":true,
            "link_preview_options":{"is_disabled":true},"reply_markup":{"inline_keyboard":[buttons]}})
    }

    pub async fn send(&self, client: &Client, d: &Delivery) -> Option<String> {
        let reply = self.post(client, "sendMessage", self.card(d)).await?;
        Some(reply["message_id"].as_i64()?.to_string())
    }

    pub async fn reply(&self, client: &Client, text: &str) -> bool {
        self.post(client,"sendMessage",json!({"chat_id":self.owner,"text":text,"protect_content":true,"link_preview_options":{"is_disabled":true}})).await.is_some()
    }

    fn parse<'a>(&self, q: &'a Value) -> Option<(String, &'a str)> {
        let chat = &q["message"]["chat"];
        if q["from"]["is_bot"] != false
            || q["from"]["id"] != self.owner
            || chat["type"] != "private"
            || chat["id"] != self.owner
        {
            return None;
        }
        Some((
            q["message"]["message_id"].as_i64()?.to_string(),
            q["data"].as_str()?,
        ))
    }
}

pub async fn poll(app: App) {
    let c = &app.channels;
    let bot = c.telegram.as_ref().unwrap();
    let mut offset = 0i64;
    let mut failing = false;
    loop {
        if !app.db.lock().await.enabled("telegram").unwrap_or(false) {
            sleep(Duration::from_secs(2)).await;
            continue;
        }
        let body = json!({"offset":offset,"timeout":22,"allowed_updates":if c.chat{json!(["callback_query","message"])}else{json!(["callback_query"])},"limit":20});
        let Some(Value::Array(updates)) = bot.post(&c.client, "getUpdates", body).await else {
            if !failing {
                let _ = app.db.lock().await.audit("telegram", "poll", "failed");
            }
            failing = true;
            sleep(Duration::from_secs(10)).await;
            continue;
        };
        if failing {
            let _ = app.db.lock().await.audit("telegram", "poll", "recovered");
        }
        failing = false;
        for update in updates {
            let Some(id) = update["update_id"].as_i64() else {
                continue;
            };
            offset = id.saturating_add(1);
            let m = &update["message"];
            if m["from"]["id"] == bot.owner
                && m["from"]["is_bot"] == false
                && m["chat"]["type"] == "private"
                && m["chat"]["id"] == bot.owner
                && m.get("forward_origin").is_none()
                && let (Some(mid), Some(at), Some(text)) = (
                    m["message_id"].as_i64(),
                    m["date"].as_i64(),
                    m["text"].as_str(),
                )
            {
                super::chat::receive(&app, "telegram", &mid.to_string(), at, text);
            }
            let query = &update["callback_query"];
            let Some((message, button)) = bot.parse(query) else {
                continue;
            };
            let applied = app
                .db
                .lock()
                .await
                .button("telegram", &message, button, c.paths)
                .is_ok();
            let reply = if applied {
                "Decision saved."
            } else {
                "Request unavailable. Check the local console."
            };
            let _ = bot
                .post(
                    &c.client,
                    "answerCallbackQuery",
                    json!({"callback_query_id":query["id"],"text":reply}),
                )
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_private_owner_callbacks() {
        let bot = Bot {
            owner: 42,
            endpoint: String::new(),
        };
        let good = json!({"from":{"id":42,"is_bot":false},"data":"approve:example",
            "message":{"chat":{"type":"private","id":42},"message_id":12}});
        assert_eq!(bot.parse(&good), Some(("12".into(), "approve:example")));
        for (path, value) in [
            ("/from/id", json!(17)),
            ("/from/is_bot", json!(true)),
            ("/message/chat/id", json!(10)),
            ("/message/chat/type", json!("group")),
        ] {
            let mut q = good.clone();
            *q.pointer_mut(path).unwrap() = value;
            assert!(bot.parse(&q).is_none());
        }
    }
}
