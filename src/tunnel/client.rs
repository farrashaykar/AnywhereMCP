use super::{
    GatewayResponse, IncomingRequest, TunnelConfig, TunnelStream, allowed_request_header,
    allowed_response_header, ensure_host, handshake_host, parse_server_url, save_config,
    tunnel_http_allowed, validate_pairing_code,
    ws::{self, WsFrame},
};
use crate::App;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncWriteExt,
    sync::{Semaphore, mpsc, watch},
    time::timeout,
};
use url::Url;

struct OpenOptions<'a> {
    server: &'a str,
    host: &'a str,
    auth: &'a str,
    client_id: Option<&'a str>,
    ca: Option<&'a Path>,
    pairing: bool,
}

enum SessionEnd {
    Stopped,
    Cancelled,
    Closed,
    Failed(String),
}

enum SessionEvent {
    Cancelled,
    Stopped,
    Out(Value),
    OutClosed,
    Frame(Result<Option<WsFrame>>),
    Ping,
}

fn extra_ca() -> Option<PathBuf> {
    std::env::var_os("AMCP_TUNNEL_CA").map(PathBuf::from)
}

fn optional_string(args: &Value, key: &str) -> Result<Option<String>> {
    match &args[key] {
        Value::Null => Ok(None),
        Value::String(text) if !text.trim().is_empty() => Ok(Some(text.trim().to_owned())),
        Value::String(_) => bail!("{key} cannot be empty"),
        _ => bail!("Expected {key} to be a string"),
    }
}

fn server_host_port(server: &str) -> Result<(String, u16)> {
    let url: Url = parse_server_url(server)?;
    let host = url
        .host_str()
        .context("Tunnel server URL has no host")?
        .to_owned();
    Ok((host, url.port().unwrap_or(443)))
}

async fn open_session(options: OpenOptions<'_>) -> Result<(TunnelStream, Value)> {
    let (host, port) = server_host_port(options.server)?;
    let connector = ws::client_tls(options.ca)?;
    let mut tls = ws::connect_tls(connector, &host, port).await?;
    let key = ws::websocket_key();
    let host_header = handshake_host(&host, port);
    let mut request = format!(
        "GET /tunnel HTTP/1.1\r\nHost: {host_header}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: Bearer {}\r\n",
        options.auth
    );
    if let Some(client_id) = options.client_id {
        request.push_str(&format!("X-AMCP-Client: {client_id}\r\n"));
    }
    request.push_str("\r\n");
    tls.write_all(request.as_bytes()).await?;
    tls.flush().await?;
    let (head_bytes, extra) = timeout(Duration::from_secs(15), ws::read_head(&mut tls))
        .await
        .context("Tunnel handshake timed out")??
        .context("Tunnel server closed during handshake")?;
    let head = ws::parse_response_head(&head_bytes)?;
    if head.status != 101 {
        if matches!(head.status, 401 | 403) {
            if options.pairing {
                bail!("Pairing code rejected or already used");
            }
            bail!("Tunnel credentials rejected. Pair again with a new code.");
        }
        bail!("Tunnel server returned HTTP {}", head.status);
    }
    ensure!(
        head.header("upgrade")?
            .is_some_and(|value| value.eq_ignore_ascii_case("websocket")),
        "Tunnel server did not upgrade the connection"
    );
    let accept = ws::websocket_accept(&key);
    ensure!(
        head.header("sec-websocket-accept")? == Some(accept.as_str()),
        "Invalid WebSocket handshake response"
    );
    let mut stream: TunnelStream = ws::Prefixed::new(extra, tls);
    let first = timeout(
        Duration::from_secs(15),
        ws::read_json_ignoring_control(&mut stream, false, true),
    )
    .await
    .context("Tunnel welcome timed out")??
    .context("Tunnel server closed during welcome")?;
    let host_ok = first["host"].as_str() == Some(options.host);
    ensure!(
        host_ok,
        "Tunnel host does not match the server configuration"
    );
    if options.pairing {
        ensure!(
            first["type"].as_str() == Some("welcome"),
            "Tunnel server did not confirm pairing"
        );
        ensure!(
            first["client_id"].as_str().is_some_and(|id| id.len() == 16
                && id.bytes().all(|byte| byte.is_ascii_hexdigit())),
            "Invalid tunnel client identifier"
        );
        ensure!(
            first["client_secret"]
                .as_str()
                .is_some_and(|secret| secret.len() == 64
                    && secret.bytes().all(|byte| byte.is_ascii_hexdigit())),
            "Invalid tunnel credential from server"
        );
    } else {
        ensure!(
            first["type"].as_str() == Some("ready"),
            "Unexpected tunnel server response"
        );
        ensure!(
            first["client_id"].as_str() == options.client_id,
            "Tunnel client identifier changed"
        );
    }
    Ok((stream, first))
}

pub fn spawn_saved(app: App, config: TunnelConfig) {
    spawn_task(app, config, None);
}

fn spawn_task(app: App, config: TunnelConfig, initial: Option<(TunnelStream, Value)>) {
    let (cancel, generation) = app.reverse.begin_task(config.clone());
    tokio::spawn(async move {
        run(app, config, initial, cancel, generation).await;
    });
}

fn normalize_connect_args(args: Value) -> Result<Value> {
    let object = args.as_object().context("Expected tunnel settings")?;
    for key in object.keys() {
        ensure!(
            matches!(key.as_str(), "server" | "host" | "code" | "invite"),
            "Unknown tunnel setting"
        );
    }
    if let Some(invite) = object.get("invite") {
        ensure!(
            object.len() == 1,
            "Use either the pairing invite or the server, host and code fields"
        );
        let invite = invite.as_str().context("Pairing invite must be text")?;
        let parsed = super::parse_pairing_invite(invite)?;
        return Ok(json!({
            "server": parsed.server,
            "host": parsed.host,
            "code": parsed.code,
        }));
    }
    Ok(args)
}

pub async fn connect(app: &App, args: Value) -> Result<Value> {
    let args = normalize_connect_args(args)?;
    let object = args.as_object().context("Expected tunnel settings")?;
    let requested_code = optional_string(&args, "code")?;
    let requested_server = optional_string(&args, "server")?;
    let requested_host = optional_string(&args, "host")?
        .map(|host| crate::access::parse_host_name(&host))
        .transpose()?;
    let saved = app.reverse.config();
    let mut pairing = false;
    let config = if let Some(code) = requested_code {
        validate_pairing_code(&code)?;
        let server = requested_server.context("Provide --server")?;
        let host = requested_host.context("Provide --host")?;
        parse_server_url(&server)?;
        ensure_host(app, &host).await?;
        pairing = true;
        TunnelConfig {
            server,
            host,
            client_id: String::new(),
            client_secret: code,
        }
    } else if requested_server.is_some() || requested_host.is_some() {
        let server = requested_server.context("Provide --server")?;
        let host = requested_host.context("Provide --host")?;
        let saved = saved.context("Provide --code to pair a new tunnel")?;
        ensure!(
            saved.server == server && saved.host == host,
            "Use --code to pair a different server or host"
        );
        saved
    } else if let Some(saved) = saved {
        saved
    } else {
        bail!("Provide --server, --host and --code to pair a tunnel");
    };
    parse_server_url(&config.server)?;
    let generation = app.reverse.stop_active("connecting", None);
    let ca = extra_ca();
    let result = async {
        if pairing {
            let (stream, first) = open_session(OpenOptions {
                server: &config.server,
                host: &config.host,
                auth: &config.client_secret,
                client_id: None,
                ca: ca.as_deref(),
                pairing: true,
            })
            .await?;
            let saved = TunnelConfig {
                server: config.server.clone(),
                host: config.host.clone(),
                client_id: first["client_id"]
                    .as_str()
                    .context("Missing tunnel client id")?
                    .to_owned(),
                client_secret: first["client_secret"]
                    .as_str()
                    .context("Missing tunnel credential")?
                    .to_owned(),
            };
            saved.validate()?;
            save_config(app.reverse.home(), &saved)?;
            ensure_host(app, &saved.host).await?;
            app.db.lock().await.audit("Owner", "tunnel_pair", "ok")?;
            spawn_task(app.clone(), saved, Some((stream, first)));
        } else {
            let (stream, first) = open_session(OpenOptions {
                server: &config.server,
                host: &config.host,
                auth: &config.client_secret,
                client_id: Some(&config.client_id),
                ca: ca.as_deref(),
                pairing: false,
            })
            .await?;
            ensure_host(app, &config.host).await?;
            spawn_task(app.clone(), config, Some((stream, first)));
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(error) = result {
        app.reverse
            .set_phase(generation, "error", Some(error.to_string()));
        return Err(error);
    }
    app.db.lock().await.audit("Owner", "tunnel_connect", "ok")?;
    Ok(app.reverse.status())
}

async fn wait_cancelled(receiver: &mut watch::Receiver<bool>) {
    if *receiver.borrow() {
        return;
    }
    let _ = receiver.changed().await;
}

async fn wait_stop(receiver: &mut watch::Receiver<()>) {
    let _ = receiver.changed().await;
}

async fn sleep_or_cancel(
    duration: Duration,
    cancel: &mut watch::Receiver<bool>,
    stop: &mut watch::Receiver<()>,
) -> bool {
    tokio::select! {
        biased;
        _ = wait_cancelled(cancel) => false,
        _ = wait_stop(stop) => false,
        _ = tokio::time::sleep(duration) => true,
    }
}

async fn run(
    app: App,
    config: TunnelConfig,
    initial: Option<(TunnelStream, Value)>,
    mut cancel: watch::Receiver<bool>,
    generation: u64,
) {
    let http = match reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(65))
        .tcp_nodelay(true)
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            app.reverse.set_phase(
                generation,
                "error",
                Some(format!("HTTP client error: {error}")),
            );
            return;
        }
    };
    let ca = extra_ca();
    let mut session = initial;
    let mut delay = Duration::from_millis(500);
    let mut first_attempt = true;
    let mut stop = app.stop.subscribe();
    loop {
        if *cancel.borrow() {
            app.reverse.set_phase(generation, "disconnected", None);
            return;
        }
        if session.is_none() {
            if first_attempt {
                app.reverse.set_phase(generation, "connecting", None);
                first_attempt = false;
            } else {
                app.reverse.set_phase(generation, "reconnecting", None);
            }
            let opened = tokio::select! {
                biased;
                _ = wait_cancelled(&mut cancel) => None,
                _ = wait_stop(&mut stop) => None,
                result = open_session(OpenOptions {
                    server: &config.server,
                    host: &config.host,
                    auth: &config.client_secret,
                    client_id: Some(&config.client_id),
                    ca: ca.as_deref(),
                    pairing: false,
                }) => Some(result),
            };
            match opened {
                Some(Ok((stream, first))) => {
                    session = Some((stream, first));
                    delay = Duration::from_millis(500);
                }
                Some(Err(error)) => {
                    app.reverse
                        .set_phase(generation, "reconnecting", Some(error.to_string()));
                    if !sleep_or_cancel(delay, &mut cancel, &mut stop).await {
                        if *cancel.borrow() {
                            app.reverse.set_phase(generation, "disconnected", None);
                        } else {
                            app.reverse.set_phase(
                                generation,
                                "stopped",
                                Some("Emergency stop".into()),
                            );
                        }
                        return;
                    }
                    delay = (delay * 2).min(Duration::from_secs(30));
                    continue;
                }
                None => {
                    if *cancel.borrow() {
                        app.reverse.set_phase(generation, "disconnected", None);
                    } else {
                        app.reverse
                            .set_phase(generation, "stopped", Some("Emergency stop".into()));
                    }
                    return;
                }
            }
        }
        let Some((mut stream, _first)) = session.take() else {
            continue;
        };
        app.reverse.set_phase(generation, "connected", None);
        {
            let db = app.db.lock().await;
            let _ = db.audit("Gateway", "tunnel/connect", "ok");
        }
        let outcome = run_session(&app, &config, &mut stream, &http, &mut cancel, &mut stop).await;
        ws::write_close(&mut stream, true).await;
        let (phase, error, audit) = match &outcome {
            SessionEnd::Stopped => ("stopped", Some("Emergency stop".into()), "stopped"),
            SessionEnd::Cancelled => ("disconnected", None, "closed"),
            SessionEnd::Closed => (
                "reconnecting",
                Some("Tunnel connection closed".into()),
                "closed",
            ),
            SessionEnd::Failed(error) => ("reconnecting", Some(error.clone()), "error"),
        };
        app.reverse.set_phase(generation, phase, error);
        {
            let db = app.db.lock().await;
            let _ = db.audit("Gateway", "tunnel/disconnect", audit);
        }
        if matches!(&outcome, SessionEnd::Stopped | SessionEnd::Cancelled) {
            return;
        }
        if !sleep_or_cancel(delay, &mut cancel, &mut stop).await {
            if *cancel.borrow() {
                app.reverse.set_phase(generation, "disconnected", None);
            } else {
                app.reverse
                    .set_phase(generation, "stopped", Some("Emergency stop".into()));
            }
            return;
        }
        delay = (delay * 2).min(Duration::from_secs(30));
    }
}

async fn run_session(
    app: &App,
    config: &TunnelConfig,
    stream: &mut TunnelStream,
    http: &reqwest::Client,
    cancel: &mut watch::Receiver<bool>,
    stop: &mut watch::Receiver<()>,
) -> SessionEnd {
    let (out_sender, mut out_receiver) = mpsc::channel::<Value>(32);
    let slots = Arc::new(Semaphore::new(16));
    let mut ping = tokio::time::interval(Duration::from_secs(15));
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ping.tick().await;
    let mut last_rx = Instant::now();
    loop {
        let event = tokio::select! {
            biased;
            _ = wait_cancelled(cancel) => SessionEvent::Cancelled,
            _ = wait_stop(stop) => SessionEvent::Stopped,
            value = out_receiver.recv() => match value {
                Some(value) => SessionEvent::Out(value),
                None => SessionEvent::OutClosed,
            },
            frame = ws::read_frame(stream, false) => {
                last_rx = Instant::now();
                SessionEvent::Frame(frame)
            }
            _ = ping.tick() => SessionEvent::Ping,
        };
        match event {
            SessionEvent::Cancelled => return SessionEnd::Cancelled,
            SessionEvent::Stopped => return SessionEnd::Stopped,
            SessionEvent::OutClosed => return SessionEnd::Failed("Tunnel output closed".into()),
            SessionEvent::Out(value) => {
                if let Err(error) = ws::write_json(stream, &value, true).await {
                    return SessionEnd::Failed(error.to_string());
                }
            }
            SessionEvent::Frame(Ok(Some(WsFrame::Text(bytes)))) => {
                let value: Value = match serde_json::from_slice(&bytes) {
                    Ok(value) => value,
                    Err(error) => return SessionEnd::Failed(error.to_string()),
                };
                match value["type"].as_str() {
                    Some("request") => {
                        let (id, request) = match parse_request(&value, &config.host) {
                            Ok(parsed) => parsed,
                            Err(error) => return SessionEnd::Failed(error.to_string()),
                        };
                        let permit = match slots.clone().try_acquire_owned() {
                            Ok(permit) => permit,
                            Err(_) => {
                                let response = error_response(&id, 429, "Tunnel busy");
                                if let Err(error) = out_sender.send(response).await {
                                    return SessionEnd::Failed(error.to_string());
                                }
                                continue;
                            }
                        };
                        let client = http.clone();
                        let sender = out_sender.clone();
                        let port = app.config.mcp_port;
                        tokio::spawn(async move {
                            let response = forward_request(&client, port, &id, request).await;
                            let _ = sender.send(response).await;
                            drop(permit);
                        });
                    }
                    _ => return SessionEnd::Failed("Unexpected tunnel message".into()),
                }
            }
            SessionEvent::Frame(Ok(Some(WsFrame::Ping(payload)))) => {
                if let Err(error) = ws::write_frame(stream, 0xa, &payload, true).await {
                    return SessionEnd::Failed(error.to_string());
                }
            }
            SessionEvent::Frame(Ok(Some(WsFrame::Pong))) => {}
            SessionEvent::Frame(Ok(Some(WsFrame::Close))) | SessionEvent::Frame(Ok(None)) => {
                return SessionEnd::Closed;
            }
            SessionEvent::Frame(Ok(Some(WsFrame::Binary))) => {
                return SessionEnd::Failed("Unexpected binary tunnel frame".into());
            }
            SessionEvent::Frame(Err(error)) => return SessionEnd::Failed(error.to_string()),
            SessionEvent::Ping => {
                if last_rx.elapsed() > Duration::from_secs(50) {
                    return SessionEnd::Failed("Tunnel heartbeat timed out".into());
                }
                if let Err(error) = ws::write_frame(stream, 0x9, b"", true).await {
                    return SessionEnd::Failed(error.to_string());
                }
            }
        }
    }
}

fn parse_request(value: &Value, expected_host: &str) -> Result<(String, IncomingRequest)> {
    let id = value["id"].as_str().context("Missing request id")?;
    ensure!(
        id.len() == 24 && id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "Invalid request id"
    );
    let method = value["method"].as_str().context("Missing request method")?;
    let path = value["path"].as_str().context("Missing request path")?;
    ensure!(
        tunnel_http_allowed(method, path),
        "Tunnel request path is not allowed"
    );
    let raw_headers = value["headers"]
        .as_object()
        .context("Missing request headers")?;
    let mut headers = BTreeMap::new();
    for (name, raw) in raw_headers {
        let lower = name.to_ascii_lowercase();
        ensure!(
            allowed_request_header(&lower),
            "Unsupported tunnel request header"
        );
        let text = raw.as_str().context("Invalid header value")?;
        ensure!(
            text.len() <= 8192
                && !text
                    .bytes()
                    .any(|byte| (byte < 0x20 && byte != b'\t') || byte == 0x7f),
            "Invalid header value"
        );
        ensure!(
            headers.insert(lower, text.to_owned()).is_none(),
            "Duplicate request header"
        );
    }
    ensure!(
        headers.get("host").map(String::as_str) == Some(expected_host),
        "Tunnel Host header does not match"
    );
    if let Some(origin) = headers.get("origin") {
        ensure!(
            origin == &format!("https://{expected_host}"),
            "Tunnel Origin header does not match"
        );
    }
    let body = match value.get("body") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(text)) if text.is_empty() => Vec::new(),
        Some(Value::String(text)) => STANDARD.decode(text).context("Invalid request body")?,
        Some(_) => bail!("Invalid request body"),
    };
    ensure!(body.len() <= 262_144, "Tunnel request body too large");
    Ok((
        id.to_owned(),
        IncomingRequest {
            method: method.to_owned(),
            path: path.to_owned(),
            headers,
            body,
        },
    ))
}

fn error_response(id: &str, status: u16, message: &str) -> Value {
    let body = serde_json::to_vec(&json!({"error": message})).unwrap_or_default();
    let headers = BTreeMap::from([("content-type".to_owned(), "application/json".to_owned())]);
    json!({
        "type": "response",
        "id": id,
        "status": status,
        "headers": headers,
        "body": STANDARD.encode(body),
    })
}

async fn forward_request(
    http: &reqwest::Client,
    port: u16,
    id: &str,
    request: IncomingRequest,
) -> Value {
    match forward_local(http, port, &request).await {
        Ok(GatewayResponse {
            status,
            headers,
            body,
        }) => json!({
            "type": "response",
            "id": id,
            "status": status,
            "headers": headers,
            "body": STANDARD.encode(body),
        }),
        Err(_) => error_response(id, 502, "Tunnel forward failed"),
    }
}

async fn forward_local(
    http: &reqwest::Client,
    port: u16,
    request: &IncomingRequest,
) -> Result<GatewayResponse> {
    let method = reqwest::Method::from_bytes(request.method.as_bytes())?;
    let url = format!("http://127.0.0.1:{port}{}", request.path);
    let mut builder = http.request(method, url);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    if request.method == "POST" {
        builder = builder.body(request.body.clone());
    }
    let mut response = builder.send().await?;
    let status = response.status().as_u16();
    let mut headers = BTreeMap::new();
    for (name, value) in response.headers() {
        let name = name.as_str();
        if allowed_response_header(name)
            && let Ok(value) = value.to_str()
        {
            headers.insert(name.to_owned(), value.to_owned());
        }
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= 1024 * 1024,
            "Tunnel response too large"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(GatewayResponse {
        status,
        headers,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_args_accept_invite_and_reject_conflicts() {
        let code = "a".repeat(64);
        let invite = crate::tunnel::pairing_invite(
            "wss://relay.example.org/tunnel",
            "mcp.example.org",
            &code,
        )
        .unwrap();
        let normalized = normalize_connect_args(json!({"invite": &invite})).unwrap();
        assert_eq!(normalized["server"], "wss://relay.example.org/tunnel");
        assert_eq!(normalized["host"], "mcp.example.org");
        assert_eq!(normalized["code"].as_str(), Some(code.as_str()));
        assert!(
            normalize_connect_args(json!({"invite": &invite, "code": &code})).is_err(),
            "mixed invite and fields must fail"
        );
        assert!(
            normalize_connect_args(json!({"invite": &invite, "extra": true})).is_err(),
            "unknown setting must fail"
        );
    }
}
