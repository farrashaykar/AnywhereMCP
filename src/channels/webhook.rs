//! Direction-specific signatures prevent a notification from being reflected
//! back as an owner decision. Only a delivered, unexpired nonce can be used.
use super::{outbox::Delivery, required};
use crate::App;
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use ring::hmac;
use serde_json::{Value, json};
use std::env;

pub struct Hook {
    url: String,
    key: hmac::Key,
    pub port: u16,
}
impl Hook {
    pub fn load() -> Result<Option<Self>> {
        if env::var_os("AMCP_WEBHOOK_URL").is_none() {
            return Ok(None);
        }
        let url = required("AMCP_WEBHOOK_URL")?;
        crate::oauth::endpoint(&url)?;
        let secret = required("AMCP_WEBHOOK_SECRET")?;
        let port = env::var("AMCP_WEBHOOK_PORT")
            .unwrap_or_else(|_| "8934".into())
            .parse()?;
        ensure!(
            port != 0 && secret.len() >= 32,
            "Set a webhook secret of at least 32 bytes and a nonzero port"
        );
        Ok(Some(Self {
            url,
            key: hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes()),
            port,
        }))
    }
    pub fn identity(&self) -> String {
        format!(
            "{}|{}|{}",
            self.url,
            self.port,
            hex::encode(hmac::sign(&self.key, b"binding").as_ref())
        )
    }
    pub async fn test(&self, client: &reqwest::Client) -> bool {
        let body = json!({"test": true, "message": "AnywhereMCP test notification"}).to_string();
        let tag = hmac::sign(&self.key, format!("notify.{body}").as_bytes());
        client
            .post(&self.url)
            .header("content-type", "application/json")
            .header("x-amcp-signature", hex::encode(tag.as_ref()))
            .body(body)
            .send()
            .await
            .is_ok_and(|response| response.status().is_success())
    }

    pub async fn send(&self, client: &reqwest::Client, d: &Delivery) -> Option<String> {
        let body =
            json!({"nonce":d.nonce,"card":d.card(),"can_approve":d.remote_allowed()}).to_string();
        let tag = hmac::sign(&self.key, format!("notify.{body}").as_bytes());
        let response = client
            .post(&self.url)
            .header("content-type", "application/json")
            .header("x-amcp-signature", hex::encode(tag.as_ref()))
            .body(body)
            .send()
            .await
            .ok()?;
        response.status().is_success().then(|| d.nonce.clone())
    }
}

async fn receive(State(app): State<App>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let hook = app.channels.webhook.as_ref().unwrap();
    let sig = crate::server::single_header(&headers, "x-amcp-signature")
        .ok()
        .flatten()
        .and_then(|v| hex::decode(v).ok())
        .unwrap_or_default();
    if hmac::verify(&hook.key, &[b"decide.", body.as_ref()].concat(), &sig).is_err() {
        let _ = app
            .db
            .lock()
            .await
            .audit("webhook", "decision", "bad_signature");
        return StatusCode::FORBIDDEN;
    }
    let Ok(v) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    let (Some(nonce), Some(action)) = (v["nonce"].as_str(), v["action"].as_str()) else {
        return StatusCode::BAD_REQUEST;
    };
    if app
        .db
        .lock()
        .await
        .button(
            "webhook",
            nonce,
            &format!("{action}:{nonce}"),
            app.channels.paths,
        )
        .is_ok()
    {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::CONFLICT
    }
}
pub fn router(app: App) -> Router {
    Router::new()
        .route("/webhooks/decision", post(receive))
        .layer(DefaultBodyLimit::max(1024))
        .with_state(app)
}
