use super::{numeric, outbox::Delivery, required};
use crate::App;
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use reqwest::Client;
use ring::hmac;
use serde_json::{Value, json};
use std::{collections::HashMap, env};
use subtle::ConstantTimeEq;

pub struct Business {
    token: String,
    recipient: String,
    phone: String,
    endpoint: String,
    verify: String,
    signing: hmac::Key,
    pub port: u16,
}

impl Business {
    pub fn load() -> Result<Option<Self>> {
        if env::var_os("AMCP_WA_TOKEN").is_none() {
            return Ok(None);
        }
        let version = required("AMCP_WA_VERSION")?;
        let major = version
            .strip_prefix('v')
            .and_then(|s| s.strip_suffix(".0"))
            .and_then(|s| s.parse::<u16>().ok());
        ensure!(
            major.is_some(),
            "AMCP_WA_VERSION must be a Graph version such as v23.0"
        );
        let verify = required("AMCP_WA_VERIFY_TOKEN")?;
        ensure!(
            verify.len() >= 24,
            "Choose a dedicated WhatsApp verify token of at least 24 characters"
        );
        let port = env::var("AMCP_WA_PORT")
            .unwrap_or_else(|_| "8933".into())
            .parse::<u16>()?;
        ensure!(port > 0, "Set a nonzero WhatsApp webhook port");
        let phone = numeric("AMCP_WA_PHONE_ID")?;
        Ok(Some(Self {
            token: required("AMCP_WA_TOKEN")?,
            recipient: numeric("AMCP_WA_OWNER")?,
            endpoint: format!("https://graph.facebook.com/{version}/{phone}/messages"),
            phone,
            verify,
            port,
            signing: hmac::Key::new(
                hmac::HMAC_SHA256,
                required("AMCP_WA_APP_SECRET")?.as_bytes(),
            ),
        }))
    }
    #[cfg(test)]
    pub(super) fn fixture(endpoint: String) -> Self {
        Self {
            token: "offline".into(),
            recipient: "42".into(),
            phone: "99".into(),
            endpoint,
            verify: "local".into(),
            signing: hmac::Key::new(hmac::HMAC_SHA256, b"local-test-only"),
            port: 0,
        }
    }

    pub fn identity(&self) -> String {
        format!("{}|{}", self.phone, self.recipient)
    }
    fn card(&self, d: &Delivery) -> Value {
        let mut buttons = vec![];
        if d.remote_allowed() {
            buttons.push(json!({"type":"reply","reply":{"id":format!("approve:{}",d.nonce),"title":"Approve once"}}));
        }
        buttons.push(
            json!({"type":"reply","reply":{"id":format!("reject:{}",d.nonce),"title":"Reject"}}),
        );
        json!({"messaging_product":"whatsapp","recipient_type":"individual","to":self.recipient,
            "type":"interactive","interactive":{"type":"button","body":{"text":d.card()},"action":{"buttons":buttons}}})
    }

    pub async fn send(&self, client: &Client, d: &Delivery) -> Option<String> {
        let result = client
            .post(&self.endpoint)
            .bearer_auth(&self.token)
            .json(&self.card(d))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json::<Value>()
            .await
            .ok()?;
        Some(result["messages"][0]["id"].as_str()?.to_owned())
    }

    fn verified(&self, headers: &HeaderMap, body: &[u8]) -> bool {
        let Some(sig) = crate::server::single_header(headers, "x-hub-signature-256")
            .ok()
            .flatten()
            .and_then(|s| s.strip_prefix("sha256="))
            .and_then(|s| hex::decode(s).ok())
        else {
            return false;
        };
        hmac::verify(&self.signing, body, &sig).is_ok()
    }

    pub async fn reply(&self, client: &Client, text: &str) -> bool {
        client.post(&self.endpoint).bearer_auth(&self.token).json(&json!({"messaging_product":"whatsapp","to":self.recipient,"type":"text","text":{"body":text,"preview_url":false}})).send().await.is_ok_and(|r|r.status().is_success())
    }

    fn replies<'a>(&self, app: &App, data: &'a Value) -> Vec<(&'a str, &'a str)> {
        let mut replies = Vec::new();
        if data["object"] != "whatsapp_business_account" {
            return replies;
        }
        for entry in data["entry"].as_array().into_iter().flatten() {
            for change in entry["changes"].as_array().into_iter().flatten() {
                let v = &change["value"];
                if change["field"] != "messages" || v["metadata"]["phone_number_id"] != self.phone {
                    continue;
                }
                for m in v["messages"].as_array().into_iter().flatten() {
                    if m["from"] == self.recipient
                        && m["type"] == "text"
                        && m["context"].get("forwarded").is_none()
                        && m["context"].get("frequently_forwarded").is_none()
                        && let (Some(id), Some(at), Some(text)) = (
                            m["id"].as_str(),
                            m["timestamp"].as_str().and_then(|t| t.parse().ok()),
                            m["text"]["body"].as_str(),
                        )
                    {
                        super::chat::receive(app, "whatsapp", id, at, text);
                    }
                    if m["from"] != self.recipient
                        || m["type"] != "interactive"
                        || m["interactive"]["type"] != "button_reply"
                    {
                        continue;
                    }
                    if let (Some(message), Some(button)) = (
                        m["context"]["id"].as_str(),
                        m["interactive"]["button_reply"]["id"].as_str(),
                    ) {
                        replies.push((message, button));
                    }
                }
            }
        }
        replies
    }
}

async fn challenge(
    State(app): State<App>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<String, StatusCode> {
    let wa = app.channels.whatsapp.as_ref().unwrap();
    let valid = query.get("hub.verify_token").is_some_and(|token| {
        query.get("hub.mode").map(String::as_str) == Some("subscribe")
            && bool::from(wa.verify.as_bytes().ct_eq(token.as_bytes()))
    });
    if !valid {
        let _ = app
            .db
            .lock()
            .await
            .audit("whatsapp", "webhook verify", "forbidden");
        return Err(StatusCode::FORBIDDEN);
    }
    query
        .get("hub.challenge")
        .filter(|c| !c.is_empty() && c.len() <= 100 && c.bytes().all(|b| b.is_ascii_digit()))
        .cloned()
        .ok_or(StatusCode::BAD_REQUEST)
}

async fn receive(State(app): State<App>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let wa = app.channels.whatsapp.as_ref().unwrap();
    if !wa.verified(&headers, &body) {
        let _ = app
            .db
            .lock()
            .await
            .audit("whatsapp", "webhook", "bad_signature");
        return StatusCode::FORBIDDEN;
    }
    let Ok(data) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    for (message, button) in wa.replies(&app, &data) {
        let _ = app
            .db
            .lock()
            .await
            .button("whatsapp", message, button, app.channels.paths);
    }
    // Acknowledge signed duplicates and status messages without disclosing state.
    StatusCode::OK
}

pub fn router(app: App) -> Router {
    Router::new()
        .route("/webhooks/whatsapp", get(challenge).post(receive))
        .layer(DefaultBodyLimit::max(262144))
        .with_state(app)
}
