mod client;
mod server;
mod ws;

use crate::{
    App, config,
    store::now,
    tunnel::ws::{ClientTls, Prefixed},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use tokio::sync::watch;
use url::Url;

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelConfig {
    pub server: String,
    pub host: String,
    pub client_id: String,
    pub client_secret: String,
}

impl TunnelConfig {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            crate::access::parse_host_name(&self.host)? == self.host,
            "Invalid tunnel hostname"
        );
        parse_server_url(&self.server)?;
        ensure!(
            self.client_id.len() == 16
                && self.client_id.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "Invalid tunnel client identifier"
        );
        ensure!(
            self.client_secret.len() == 64
                && self
                    .client_secret
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit()),
            "Invalid tunnel credential"
        );
        Ok(())
    }
}

pub(crate) fn parse_server_url(value: &str) -> Result<Url> {
    let url = Url::parse(value.trim()).context("Enter a wss:// tunnel server URL")?;
    ensure!(
        url.scheme() == "wss"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/tunnel"
            && url.host().is_some(),
        "Use wss://host/tunnel or wss://host:port/tunnel"
    );
    Ok(url)
}

pub(crate) fn public_endpoint(config: &TunnelConfig) -> Result<String> {
    let url = parse_server_url(&config.server)?;
    let port = url.port().unwrap_or(443);
    Ok(if port == 443 {
        format!("https://{}/mcp", config.host)
    } else {
        format!("https://{}:{port}/mcp", config.host)
    })
}

fn load_config(home: &Path) -> Result<Option<TunnelConfig>> {
    let Some(raw) = config::read_optional_private_file(home, "tunnel.toml", true)? else {
        return Ok(None);
    };
    let config: TunnelConfig = toml::from_str(&raw).context("Invalid tunnel.toml")?;
    config.validate()?;
    Ok(Some(config))
}

fn save_config(home: &Path, config: &TunnelConfig) -> Result<()> {
    config::write_private_atomic(home, "tunnel.toml", toml::to_string(config)?.as_bytes())
}

struct State {
    config: Option<TunnelConfig>,
    phase: String,
    error: Option<String>,
    connected_at: Option<i64>,
    cancel: Option<watch::Sender<bool>>,
    generation: u64,
}

pub struct Tunnel {
    home: PathBuf,
    state: Mutex<State>,
}

impl Tunnel {
    pub fn load(home: &Path) -> Result<Self> {
        let config = load_config(home)?;
        let phase = if config.is_some() {
            "disconnected"
        } else {
            "unconfigured"
        };
        Ok(Self {
            home: home.to_owned(),
            state: Mutex::new(State {
                config,
                phase: phase.into(),
                error: None,
                connected_at: None,
                cancel: None,
                generation: 0,
            }),
        })
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn config(&self) -> Option<TunnelConfig> {
        lock(&self.state).config.clone()
    }

    pub fn status(&self) -> Value {
        let state = lock(&self.state);
        let endpoint = state
            .config
            .as_ref()
            .and_then(|config| public_endpoint(config).ok());
        json!({
            "configured": state.config.is_some(),
            "host": state.config.as_ref().map(|config| config.host.clone()),
            "server": state.config.as_ref().map(|config| config.server.clone()),
            "endpoint": endpoint,
            "state": state.phase,
            "error": state.error,
            "connected_at": state.connected_at,
        })
    }

    pub(crate) fn begin_task(&self, config: TunnelConfig) -> (watch::Receiver<bool>, u64) {
        let mut state = lock(&self.state);
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        if let Some(cancel) = state.cancel.take() {
            let _ = cancel.send(true);
        }
        let (sender, receiver) = watch::channel(false);
        state.cancel = Some(sender);
        state.config = Some(config);
        state.phase = "connecting".into();
        state.error = None;
        state.connected_at = None;
        (receiver, generation)
    }

    pub(crate) fn mark_stopped(&self, error: Option<String>) {
        let mut state = lock(&self.state);
        state.phase = "stopped".into();
        state.error = error;
        state.connected_at = None;
    }

    pub(crate) fn stop_active(&self, phase: &str, error: Option<String>) -> u64 {
        let mut state = lock(&self.state);
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        if let Some(cancel) = state.cancel.take() {
            let _ = cancel.send(true);
        }
        state.phase = phase.into();
        state.error = error;
        state.connected_at = None;
        generation
    }

    pub(crate) fn set_phase(&self, generation: u64, phase: &str, error: Option<String>) {
        let mut state = lock(&self.state);
        if state.generation != generation {
            return;
        }
        if phase == "connected" {
            state.connected_at = Some(now());
        } else if phase != "reconnecting" {
            state.connected_at = None;
        }
        state.phase = phase.into();
        state.error = error;
    }

    pub(crate) fn clear_config(&self) {
        let mut state = lock(&self.state);
        state.config = None;
        state.phase = "unconfigured".into();
        state.error = None;
        state.connected_at = None;
    }
}

async fn ensure_host(app: &App, host: &str) -> Result<()> {
    let db = app.db.lock().await;
    if !db.hosts(&app.config)?.iter().any(|saved| saved == host) {
        db.tunnel(
            &app.config,
            json!({"url": format!("https://{host}/mcp"), "mode": "add"}),
        )?;
    }
    Ok(())
}

async fn unregister_host(app: &App, host: &str) -> Result<()> {
    let db = app.db.lock().await;
    if db.hosts(&app.config)?.iter().any(|saved| saved == host) {
        db.tunnel(
            &app.config,
            json!({"url": format!("https://{host}/mcp"), "mode": "remove"}),
        )?;
    }
    Ok(())
}

pub async fn start(app: &App) {
    let Some(config) = app.reverse.config() else {
        return;
    };
    if app.db.lock().await.locked().unwrap_or(false) {
        app.reverse
            .stop_active("stopped", Some("Emergency lock active".into()));
        return;
    }
    if let Err(error) = ensure_host(app, &config.host).await {
        app.reverse.stop_active("error", Some(error.to_string()));
        return;
    }
    client::spawn_saved(app.clone(), config);
}

pub async fn connect(app: &App, args: Value) -> Result<Value> {
    client::connect(app, args).await
}

pub async fn disconnect(app: &App, args: Value) -> Result<Value> {
    ensure!(
        args.as_object()
            .is_some_and(|object| object.keys().all(|key| key == "forget"))
            && (args["forget"].is_null() || args["forget"].is_boolean()),
        "Unknown tunnel setting"
    );
    let forget = args["forget"].as_bool().unwrap_or(false);
    let config = app.reverse.config();
    app.reverse.stop_active("disconnected", None);
    if forget {
        if let Some(config) = &config {
            unregister_host(app, &config.host).await?;
        }
        config::remove_private_file(app.reverse.home(), "tunnel.toml")?;
        app.reverse.clear_config();
        app.db.lock().await.audit("Owner", "tunnel_forget", "ok")?;
    } else {
        app.db
            .lock()
            .await
            .audit("Owner", "tunnel_disconnect", "ok")?;
    }
    Ok(app.reverse.status())
}

pub async fn serve(
    host: String,
    bind: String,
    cert: PathBuf,
    key: PathBuf,
    home: PathBuf,
) -> Result<()> {
    server::serve(host, bind, cert, key, home).await
}

pub(crate) struct IncomingRequest {
    pub method: String,
    pub path: String,
    pub headers: std::collections::BTreeMap<String, String>,
    pub body: Vec<u8>,
}

pub(crate) struct GatewayResponse {
    pub status: u16,
    pub headers: std::collections::BTreeMap<String, String>,
    pub body: Vec<u8>,
}

pub(crate) type TunnelStream = Prefixed<ClientTls>;

pub(crate) fn handshake_host(host: &str, port: u16) -> String {
    if port == 443 {
        host.to_owned()
    } else {
        format!("{host}:{port}")
    }
}

pub(crate) fn allowed_request_header(name: &str) -> bool {
    matches!(
        name,
        "authorization" | "content-type" | "accept" | "host" | "origin" | "mcp-protocol-version"
    )
}

pub(crate) fn allowed_response_header(name: &str) -> bool {
    matches!(
        name,
        "content-type"
            | "www-authenticate"
            | "mcp-session-id"
            | "mcp-protocol-version"
            | "retry-after"
            | "cache-control"
            | "x-content-type-options"
            | "content-security-policy"
    )
}

pub(crate) fn tunnel_http_allowed(method: &str, path: &str) -> bool {
    matches!(
        (method, path),
        ("POST", "/mcp")
            | ("GET", "/.well-known/oauth-protected-resource/mcp")
            | ("GET", "/.well-known/oauth-protected-resource")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_tunnel_urls_and_hosts() {
        assert!(parse_server_url("wss://tunnel.example.org/tunnel").is_ok());
        assert!(parse_server_url("wss://tunnel.example.org:9443/tunnel").is_ok());
        for bad in [
            "https://tunnel.example.org/tunnel",
            "ws://tunnel.example.org/tunnel",
            "wss://tunnel.example.org/other",
            "wss://user:pass@tunnel.example.org/tunnel",
            "wss://tunnel.example.org/tunnel?key=x",
        ] {
            assert!(parse_server_url(bad).is_err(), "{bad}");
        }
        assert!(
            crate::access::parse_host_name("Tunnel.Example.org").unwrap() == "tunnel.example.org"
        );
        assert!(crate::access::parse_host_name("127.0.0.1").is_err());
        assert!(crate::access::parse_host_name("localhost").is_err());
    }

    #[test]
    fn builds_public_endpoint_with_server_port() {
        let config = TunnelConfig {
            server: "wss://relay.example.org:9443/tunnel".into(),
            host: "mcp.example.org".into(),
            client_id: "0123456789abcdef".into(),
            client_secret: "a".repeat(64),
        };
        assert_eq!(
            public_endpoint(&config).unwrap(),
            "https://mcp.example.org:9443/mcp"
        );
    }
}
