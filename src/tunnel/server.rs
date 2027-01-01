use super::{
    GatewayResponse, IncomingRequest, allowed_response_header, lock, pairing_invite,
    ws::{self, Prefixed, RequestHead, ServerTls, WsFrame},
};
use crate::{config, store::now};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, mpsc, oneshot, watch},
    time::timeout,
};

#[derive(Clone, Serialize, Deserialize)]
struct PairedClient {
    id: String,
    digest: String,
    created: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct ServerState {
    #[serde(default)]
    clients: Vec<PairedClient>,
}

struct Active {
    conn_id: String,
    commands: mpsc::Sender<HubCommand>,
    cancel: watch::Sender<bool>,
}

enum HubCommand {
    Request {
        request: IncomingRequest,
        reply: oneshot::Sender<GatewayResponse>,
    },
}

struct ServerShared {
    host: String,
    port: u16,
    state_dir: PathBuf,
    pairing: Mutex<Option<String>>,
    clients: Mutex<ServerState>,
    active: Mutex<Option<Active>>,
}

enum Auth {
    Pair,
    Client(String),
}

enum ServerEvent {
    Cancelled,
    Command(Option<HubCommand>),
    Frame(Result<Option<WsFrame>>),
    Ping,
}

fn constant_eq(left: &str, right: &str) -> bool {
    left.len() == right.len() && bool::from(left.as_bytes().ct_eq(right.as_bytes()))
}

fn load_server_state(home: &Path) -> Result<ServerState> {
    let Some(raw) = config::read_optional_private_file(home, "tunnel-server.json", true)? else {
        return Ok(ServerState::default());
    };
    let state: ServerState = serde_json::from_str(&raw).context("Invalid tunnel-server.json")?;
    for client in &state.clients {
        ensure!(
            client.id.len() == 16
                && client.id.bytes().all(|byte| byte.is_ascii_hexdigit())
                && client.digest.len() == 64
                && client.digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "Invalid client record in tunnel-server.json"
        );
    }
    Ok(state)
}

fn save_server_state(shared: &ServerShared, state: &ServerState) -> Result<()> {
    config::write_private_atomic(
        &shared.state_dir,
        "tunnel-server.json",
        serde_json::to_string_pretty(state)?.as_bytes(),
    )
}

pub async fn serve(
    host: String,
    bind: String,
    cert: PathBuf,
    key: PathBuf,
    home: PathBuf,
) -> Result<()> {
    let host = crate::access::parse_host_name(&host)?;
    let address: std::net::SocketAddr = bind
        .parse()
        .context("Use --bind 0.0.0.0:443 or another IP:port")?;
    ensure!(address.port() != 0, "Choose a nonzero tunnel port");
    config::create_state_dir(&home)?;
    let state = load_server_state(&home)?;
    let acceptor = ws::server_tls(&cert, &key)?;
    let listener = TcpListener::bind(address)
        .await
        .context("Bind tunnel listener")?;
    let port = listener.local_addr()?.port();
    let pairing_token = config::secret();
    let server_url = format!("wss://{host}:{port}/tunnel");
    let public_endpoint = format!("https://{host}:{port}/mcp");
    let invite = pairing_invite(&server_url, &host, &pairing_token)?;
    let shared = Arc::new(ServerShared {
        host: host.clone(),
        port,
        state_dir: home,
        pairing: Mutex::new(Some(config::digest(&pairing_token))),
        clients: Mutex::new(state),
        active: Mutex::new(None),
    });
    println!("Tunnel server listening on {server_url}");
    println!("Public MCP endpoint: {public_endpoint}");
    println!("Pairing code (one-time): {pairing_token}");
    println!("Pairing invite (one-time): {invite}");
    std::io::Write::flush(&mut std::io::stdout())?;
    drop(invite);
    drop(pairing_token);
    let connections = Arc::new(Semaphore::new(64));
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (tcp, peer) = accepted?;
                let Ok(permit) = connections.clone().try_acquire_owned() else {
                    drop(tcp);
                    continue;
                };
                let acceptor = acceptor.clone();
                let shared = shared.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    if let Err(error) = handle_connection(acceptor, tcp, shared).await {
                        eprintln!("Tunnel connection from {peer} ended: {error}");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn handle_connection(
    acceptor: tokio_rustls::TlsAcceptor,
    tcp: TcpStream,
    shared: Arc<ServerShared>,
) -> Result<()> {
    tcp.set_nodelay(true)?;
    let tls = timeout(Duration::from_secs(15), acceptor.accept(tcp))
        .await
        .context("TLS handshake timed out")??;
    handle_http_connection(tls, shared).await
}

async fn handle_http_connection(mut tls: ServerTls, shared: Arc<ServerShared>) -> Result<()> {
    let Some((head_bytes, extra)) = timeout(Duration::from_secs(20), ws::read_head(&mut tls))
        .await
        .context("HTTP request timed out")??
    else {
        return Ok(());
    };
    let mut stream = Prefixed::new(extra, tls);
    let mut pending_head = Some(head_bytes);
    loop {
        let head_bytes = match pending_head.take() {
            Some(bytes) => bytes,
            None => match timeout(Duration::from_secs(75), ws::read_head(&mut stream)).await {
                Err(_) => return Ok(()),
                Ok(Ok(Some((head, extra)))) => {
                    stream.prepend(extra);
                    head
                }
                Ok(Ok(None)) | Ok(Err(_)) => return Ok(()),
            },
        };
        let head = match ws::parse_head(&head_bytes) {
            Ok(head) => head,
            Err(_) => {
                let _ = send_error(&mut stream, 400, "Bad request").await;
                let _ = stream.shutdown().await;
                return Ok(());
            }
        };
        if head.target == "/tunnel" {
            return handle_tunnel_upgrade(stream, head, shared).await;
        }
        let keep_alive = match process_http(&mut stream, &head, &shared).await {
            Ok(keep_alive) => keep_alive,
            Err(_) => {
                let _ = send_error(&mut stream, 400, "Bad request").await;
                false
            }
        };
        if !keep_alive {
            let _ = stream.shutdown().await;
            return Ok(());
        }
    }
}

async fn process_http(
    stream: &mut Prefixed<ServerTls>,
    head: &RequestHead,
    shared: &Arc<ServerShared>,
) -> Result<bool> {
    let keep_alive = head.version == "HTTP/1.1"
        && !head.header("connection")?.is_some_and(|value| {
            value
                .split(',')
                .any(|part| part.trim().eq_ignore_ascii_case("close"))
        });
    let host_ok = match head.header("host") {
        Ok(Some(host)) => {
            let host = host.trim().to_ascii_lowercase();
            host == shared.host || host == format!("{}:{}", shared.host, shared.port)
        }
        Ok(None) => false,
        Err(_) => {
            send_error(stream, 400, "Duplicate Host header").await?;
            return Ok(false);
        }
    };
    if !host_ok {
        send_error(stream, 403, "Forbidden host").await?;
        return Ok(false);
    }
    let forwarded_origin = match head.header("origin") {
        Ok(None) => None,
        Ok(Some(origin)) => {
            let origin = origin.trim();
            let base = format!("https://{}", shared.host);
            let with_port = format!("https://{}:{}", shared.host, shared.port);
            if origin != base && (shared.port == 443 || origin != with_port) {
                send_error(stream, 403, "Forbidden origin").await?;
                return Ok(false);
            }
            Some(base)
        }
        Err(_) => {
            send_error(stream, 400, "Duplicate Origin header").await?;
            return Ok(false);
        }
    };
    let body = if head.method == "POST" {
        if head.header("transfer-encoding")?.is_some() {
            send_error(stream, 400, "Transfer encoding is not supported").await?;
            return Ok(false);
        }
        let length = match head.header("content-length") {
            Ok(Some(value)) => match value.trim().parse::<usize>() {
                Ok(length) if length <= 262_144 => length,
                Ok(_) => {
                    send_error(stream, 413, "Request too large").await?;
                    return Ok(false);
                }
                Err(_) => {
                    send_error(stream, 400, "Invalid Content-Length").await?;
                    return Ok(false);
                }
            },
            Ok(None) => {
                send_error(stream, 411, "Content-Length required").await?;
                return Ok(false);
            }
            Err(_) => {
                send_error(stream, 400, "Duplicate Content-Length header").await?;
                return Ok(false);
            }
        };
        let mut body = vec![0u8; length];
        if stream.read_exact(&mut body).await.is_err() {
            return Ok(false);
        }
        body
    } else {
        if let Ok(Some(length)) = head.header("content-length")
            && length.trim() != "0"
        {
            send_error(stream, 400, "Unexpected request body").await?;
            return Ok(false);
        }
        Vec::new()
    };
    let mcp_path = crate::mcp::valid_path(head.target.as_str());
    let path_known = mcp_path
        || matches!(
            head.target.as_str(),
            "/.well-known/oauth-protected-resource/mcp" | "/.well-known/oauth-protected-resource"
        );
    if !path_known {
        send_error(stream, 404, "Not found").await?;
        return Ok(false);
    }
    let expected_method = if mcp_path { "POST" } else { "GET" };
    if head.method != expected_method {
        send_allow(stream, expected_method).await?;
        return Ok(false);
    }
    let mut headers = BTreeMap::new();
    headers.insert("host".to_owned(), shared.host.clone());
    for name in [
        "authorization",
        "content-type",
        "accept",
        "mcp-protocol-version",
    ] {
        let value = match head.header(name) {
            Ok(Some(value)) if !value.trim().is_empty() => value.trim().to_owned(),
            Ok(_) => continue,
            Err(_) => {
                send_error(stream, 400, "Duplicate request header").await?;
                return Ok(false);
            }
        };
        headers.insert(name.to_owned(), value);
    }
    if let Some(origin) = forwarded_origin {
        headers.insert("origin".to_owned(), origin);
    }
    let commands = {
        let active = lock(&shared.active);
        active.as_ref().map(|route| route.commands.clone())
    };
    let Some(commands) = commands else {
        send_error(stream, 503, "Tunnel offline").await?;
        return Ok(false);
    };
    let (reply, reply_rx) = oneshot::channel();
    let request = IncomingRequest {
        method: head.method.clone(),
        path: head.target.clone(),
        headers,
        body,
    };
    if commands
        .send(HubCommand::Request { request, reply })
        .await
        .is_err()
    {
        send_error(stream, 503, "Tunnel offline").await?;
        return Ok(false);
    }
    let response = match timeout(Duration::from_secs(65), reply_rx).await {
        Ok(Ok(response)) => response,
        _ => {
            send_error(stream, 504, "Tunnel timeout").await?;
            return Ok(false);
        }
    };
    let headers: Vec<(&str, &str)> = response
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    send_response(
        stream,
        response.status,
        &headers,
        &response.body,
        keep_alive,
    )
    .await?;
    Ok(keep_alive)
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Payload Too Large",
        421 => "Misdirected Request",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Status",
    }
}

async fn send_response<S: AsyncWrite + Unpin>(
    stream: &mut S,
    status: u16,
    headers: &[(&str, &str)],
    body: &[u8],
    keep_alive: bool,
) -> Result<()> {
    let mut text = format!(
        "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nConnection: {}\r\n",
        reason(status),
        body.len(),
        if keep_alive { "keep-alive" } else { "close" }
    );
    let mut has_type = false;
    for (name, value) in headers {
        if !value
            .bytes()
            .all(|byte| (byte >= 0x20 && byte != 0x7f) || byte == b'\t')
        {
            continue;
        }
        if name.eq_ignore_ascii_case("content-type") {
            has_type = true;
        }
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    if !has_type {
        text.push_str("Content-Type: application/json\r\n");
    }
    text.push_str("\r\n");
    stream.write_all(text.as_bytes()).await?;
    if !body.is_empty() {
        stream.write_all(body).await?;
    }
    stream.flush().await?;
    Ok(())
}

async fn send_error<S: AsyncWrite + Unpin>(
    stream: &mut S,
    status: u16,
    message: &str,
) -> Result<()> {
    let body = serde_json::to_vec(&json!({"error": message}))?;
    send_response(
        stream,
        status,
        &[("content-type", "application/json")],
        &body,
        false,
    )
    .await
}

async fn send_allow<S: AsyncWrite + Unpin>(stream: &mut S, allow: &str) -> Result<()> {
    let body = serde_json::to_vec(&json!({"error": "Method not allowed"}))?;
    send_response(
        stream,
        405,
        &[("content-type", "application/json"), ("allow", allow)],
        &body,
        false,
    )
    .await
}

fn upgrade_header<'a>(
    head: &'a RequestHead,
    name: &str,
) -> std::result::Result<Option<&'a str>, (u16, &'static str)> {
    head.header(name).map_err(|_| (400u16, "Invalid header"))
}

fn validate_upgrade(
    head: &RequestHead,
) -> std::result::Result<(String, String, Option<String>), (u16, &'static str)> {
    if head.method != "GET" {
        return Err((405, "Method not allowed"));
    }
    if !upgrade_header(head, "upgrade")?
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
    {
        return Err((400, "Expected WebSocket upgrade"));
    }
    if !upgrade_header(head, "connection")?.is_some_and(|value| {
        value
            .split(',')
            .any(|part| part.trim().eq_ignore_ascii_case("upgrade"))
    }) {
        return Err((400, "Expected Connection: Upgrade"));
    }
    if upgrade_header(head, "sec-websocket-version")? != Some("13") {
        return Err((400, "Unsupported WebSocket version"));
    }
    let key = upgrade_header(head, "sec-websocket-key")?.ok_or((400, "Missing WebSocket key"))?;
    if !ws::valid_websocket_key(key) {
        return Err((400, "Invalid WebSocket key"));
    }
    if let Some(length) = upgrade_header(head, "content-length")?
        && length.trim() != "0"
    {
        return Err((400, "Unexpected request body"));
    }
    let auth = upgrade_header(head, "authorization")?
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or((401, "Unauthorized tunnel client"))?;
    let client = upgrade_header(head, "x-amcp-client")?
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned);
    Ok((key.to_owned(), auth.to_owned(), client))
}

fn authorize(shared: &ServerShared, token: &str, client_header: Option<&str>) -> Result<Auth> {
    ensure!(!token.is_empty(), "Unauthorized tunnel client");
    let digest = config::digest(token);
    {
        let clients = lock(&shared.clients);
        if let Some(client) = clients
            .clients
            .iter()
            .find(|client| constant_eq(&client.digest, &digest))
        {
            ensure!(
                client_header == Some(client.id.as_str()),
                "Unknown tunnel client"
            );
            return Ok(Auth::Client(client.id.clone()));
        }
    }
    let mut pairing = lock(&shared.pairing);
    if let Some(expected) = pairing.as_deref()
        && constant_eq(expected, &digest)
    {
        *pairing = None;
        return Ok(Auth::Pair);
    }
    bail!("Unauthorized tunnel client")
}

fn pair_client(shared: &ServerShared) -> Result<(String, String)> {
    let mut clients = lock(&shared.clients);
    ensure!(clients.clients.len() < 8, "Tunnel client limit reached");
    let id = config::secret()[..16].to_owned();
    let secret = config::secret();
    clients.clients.push(PairedClient {
        id: id.clone(),
        digest: config::digest(&secret),
        created: now(),
    });
    if let Err(error) = save_server_state(shared, &clients) {
        clients.clients.pop();
        return Err(error);
    }
    eprintln!("Tunnel paired client {id}");
    Ok((id, secret))
}

async fn handle_tunnel_upgrade(
    mut stream: Prefixed<ServerTls>,
    head: RequestHead,
    shared: Arc<ServerShared>,
) -> Result<()> {
    let (key, token, client_header) = match validate_upgrade(&head) {
        Ok(value) => value,
        Err((status, message)) => {
            send_error(&mut stream, status, message).await?;
            return Ok(());
        }
    };
    let auth = match authorize(&shared, &token, client_header.as_deref()) {
        Ok(auth) => auth,
        Err(_) => {
            send_error(&mut stream, 401, "Unauthorized tunnel client").await?;
            return Ok(());
        }
    };
    let (client_id, message) = match auth {
        Auth::Pair => match pair_client(&shared) {
            Ok((id, secret)) => {
                let message = json!({
                    "type": "welcome",
                    "client_id": id.clone(),
                    "client_secret": secret,
                    "host": shared.host,
                });
                (id, message)
            }
            Err(error) => {
                send_error(&mut stream, 503, "Cannot save tunnel state").await?;
                return Err(error);
            }
        },
        Auth::Client(id) => {
            let message = json!({
                "type": "ready",
                "client_id": id.clone(),
                "host": shared.host,
            });
            (id, message)
        }
    };
    let accept = ws::websocket_accept(&key);
    let response = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await?;
    ws::write_json(&mut stream, &message, false).await?;
    let (command_tx, command_rx) = mpsc::channel::<HubCommand>(32);
    let (cancel_tx, cancel_rx) = watch::channel(false);
    let conn_id = config::secret()[..24].to_owned();
    {
        let mut active = lock(&shared.active);
        if let Some(old) = active.take() {
            let _ = old.cancel.send(true);
        }
        *active = Some(Active {
            conn_id: conn_id.clone(),
            commands: command_tx,
            cancel: cancel_tx,
        });
    }
    ws_connection(
        shared,
        &mut stream,
        conn_id,
        client_id,
        command_rx,
        cancel_rx,
    )
    .await
}

async fn ws_connection(
    shared: Arc<ServerShared>,
    stream: &mut Prefixed<ServerTls>,
    conn_id: String,
    client_id: String,
    commands: mpsc::Receiver<HubCommand>,
    cancel: watch::Receiver<bool>,
) -> Result<()> {
    let result = connection_loop(stream, commands, cancel).await;
    {
        let mut active = lock(&shared.active);
        if active
            .as_ref()
            .is_some_and(|route| route.conn_id == conn_id)
        {
            *active = None;
        }
    }
    ws::write_close(stream, false).await;
    eprintln!("Tunnel client {client_id} disconnected");
    result
}

async fn wait_cancel(receiver: &mut watch::Receiver<bool>) {
    if *receiver.borrow() {
        return;
    }
    let _ = receiver.changed().await;
}

async fn connection_loop(
    stream: &mut Prefixed<ServerTls>,
    mut commands: mpsc::Receiver<HubCommand>,
    mut cancel: watch::Receiver<bool>,
) -> Result<()> {
    let mut pending: HashMap<String, oneshot::Sender<GatewayResponse>> = HashMap::new();
    let mut ping = tokio::time::interval(Duration::from_secs(20));
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ping.tick().await;
    let mut last_rx = Instant::now();
    loop {
        if *cancel.borrow() {
            return Ok(());
        }
        let event = tokio::select! {
            biased;
            _ = wait_cancel(&mut cancel) => ServerEvent::Cancelled,
            command = commands.recv() => ServerEvent::Command(command),
            frame = ws::read_frame(stream, true) => {
                last_rx = Instant::now();
                ServerEvent::Frame(frame)
            }
            _ = ping.tick() => ServerEvent::Ping,
        };
        match event {
            ServerEvent::Cancelled => return Ok(()),
            ServerEvent::Command(None) => return Ok(()),
            ServerEvent::Command(Some(HubCommand::Request { request, reply })) => {
                if pending.len() >= 16 {
                    let _ = reply.send(json_response(429, "Tunnel busy"));
                    continue;
                }
                let id = config::secret()[..24].to_owned();
                let body = STANDARD.encode(&request.body);
                let message = json!({
                    "type": "request",
                    "id": id.clone(),
                    "method": request.method,
                    "path": request.path,
                    "headers": request.headers,
                    "body": body,
                });
                pending.insert(id, reply);
                ws::write_json(stream, &message, false).await?;
            }
            ServerEvent::Frame(Ok(Some(WsFrame::Text(bytes)))) => {
                let value: Value = serde_json::from_slice(&bytes)?;
                let (id, response) = parse_gateway_response(&value)?;
                let Some(reply) = pending.remove(&id) else {
                    bail!("Unknown tunnel response");
                };
                let _ = reply.send(response);
            }
            ServerEvent::Frame(Ok(Some(WsFrame::Ping(payload)))) => {
                ws::write_frame(stream, 0xa, &payload, false).await?;
            }
            ServerEvent::Frame(Ok(Some(WsFrame::Pong))) => {}
            ServerEvent::Frame(Ok(Some(WsFrame::Close))) | ServerEvent::Frame(Ok(None)) => {
                return Ok(());
            }
            ServerEvent::Frame(Ok(Some(WsFrame::Binary))) => {
                bail!("Unexpected binary tunnel frame");
            }
            ServerEvent::Frame(Err(error)) => return Err(error),
            ServerEvent::Ping => {
                if last_rx.elapsed() > Duration::from_secs(60) {
                    bail!("Tunnel heartbeat timed out");
                }
                ws::write_frame(stream, 0x9, b"", false).await?;
            }
        }
    }
}

fn parse_gateway_response(value: &Value) -> Result<(String, GatewayResponse)> {
    ensure!(
        value["type"].as_str() == Some("response"),
        "Unexpected tunnel response"
    );
    let id = value["id"]
        .as_str()
        .context("Missing response id")?
        .to_owned();
    let status = value["status"]
        .as_u64()
        .filter(|status| (100..=599).contains(status))
        .context("Invalid response status")? as u16;
    let raw_headers = value["headers"]
        .as_object()
        .context("Missing response headers")?;
    let mut headers = BTreeMap::new();
    for (name, raw) in raw_headers {
        let lower = name.to_ascii_lowercase();
        ensure!(
            allowed_response_header(&lower),
            "Unsupported tunnel response header"
        );
        let text = raw.as_str().context("Invalid response header")?;
        ensure!(
            text.len() <= 8192
                && !text
                    .bytes()
                    .any(|byte| (byte < 0x20 && byte != b'\t') || byte == 0x7f),
            "Invalid response header"
        );
        ensure!(
            headers.insert(lower, text.to_owned()).is_none(),
            "Duplicate response header"
        );
    }
    let body = match value.get("body") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(text)) if text.is_empty() => Vec::new(),
        Some(Value::String(text)) => STANDARD.decode(text).context("Invalid response body")?,
        Some(_) => bail!("Invalid response body"),
    };
    ensure!(body.len() <= 1024 * 1024, "Tunnel response too large");
    Ok((
        id,
        GatewayResponse {
            status,
            headers,
            body,
        },
    ))
}

fn json_response(status: u16, message: &str) -> GatewayResponse {
    let body = serde_json::to_vec(&json!({"error": message})).unwrap_or_default();
    GatewayResponse {
        status,
        headers: BTreeMap::from([("content-type".to_owned(), "application/json".to_owned())]),
        body,
    }
}
