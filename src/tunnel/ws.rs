use anyhow::{Context as _, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, pem::PemObject};
use serde_json::Value;
use std::{
    io,
    path::Path,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::TcpStream,
    time::{Duration, timeout},
};
use tokio_rustls::{TlsAcceptor, TlsConnector};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_WS_FRAME: usize = 2 * 1024 * 1024;
const MAX_HTTP_HEAD: usize = 16 * 1024;

pub type ServerTls = tokio_rustls::server::TlsStream<TcpStream>;
pub type ClientTls = tokio_rustls::client::TlsStream<TcpStream>;

pub enum WsFrame {
    Text(Vec<u8>),
    Binary(Vec<u8>),
    Close,
    Ping(Vec<u8>),
    Pong(Vec<u8>),
}

/// A byte stream with already-read bytes pushed back in front of it.
pub struct Prefixed<S> {
    prefix: Vec<u8>,
    pos: usize,
    inner: S,
}

impl<S> Prefixed<S> {
    pub fn new(prefix: Vec<u8>, inner: S) -> Self {
        Self {
            prefix,
            pos: 0,
            inner,
        }
    }

    pub fn prepend(&mut self, data: Vec<u8>) {
        if data.is_empty() {
            return;
        }
        if self.pos < self.prefix.len() {
            let mut combined = data;
            combined.extend_from_slice(&self.prefix[self.pos..]);
            self.prefix = combined;
        } else {
            self.prefix = data;
        }
        self.pos = 0;
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Prefixed<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.pos < this.prefix.len() {
            let remaining = &this.prefix[this.pos..];
            let n = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..n]);
            this.pos += n;
            if this.pos == this.prefix.len() {
                this.prefix.clear();
                this.pos = 0;
            }
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut this.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Prefixed<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

pub struct RequestHead {
    pub method: String,
    pub target: String,
    pub version: String,
    pub headers: Vec<(String, String)>,
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Result<Option<&'a str>> {
    let name = name.to_ascii_lowercase();
    let mut values = headers
        .iter()
        .filter(|(key, _)| key == &name)
        .map(|(_, value)| value.as_str());
    let first = values.next();
    ensure!(values.next().is_none(), "Duplicate {name} header");
    Ok(first)
}

impl RequestHead {
    pub fn header(&self, name: &str) -> Result<Option<&str>> {
        header(&self.headers, name)
    }
}

pub struct ResponseHead {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

impl ResponseHead {
    pub fn header(&self, name: &str) -> Result<Option<&str>> {
        header(&self.headers, name)
    }
}

pub fn parse_response_head(bytes: &[u8]) -> Result<ResponseHead> {
    let text = std::str::from_utf8(bytes).context("Response head is not UTF-8")?;
    let mut lines = text.split("\r\n");
    let status_line = lines.next().context("Empty HTTP response")?;
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or_default();
    let status = parts
        .next()
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|status| (100..600).contains(status))
        .context("Malformed HTTP status line")?;
    ensure!(
        matches!(version, "HTTP/1.1" | "HTTP/1.0"),
        "Malformed HTTP status line"
    );
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').context("Malformed HTTP header")?;
        let name = name.to_ascii_lowercase();
        let value = value.trim();
        ensure!(
            !name.is_empty()
                && name.len() <= 64
                && value.len() <= 8192
                && !value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f),
            "Malformed HTTP header"
        );
        ensure!(headers.len() < 64, "Too many HTTP headers");
        headers.push((name, value.to_owned()));
    }
    Ok(ResponseHead { status, headers })
}

pub fn parse_head(bytes: &[u8]) -> Result<RequestHead> {
    let text = std::str::from_utf8(bytes).context("Request head is not UTF-8")?;
    let mut lines = text.split("\r\n");
    let request = lines.next().context("Empty HTTP request")?;
    let mut parts = request.splitn(3, ' ');
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let version = parts.next().unwrap_or_default();
    ensure!(
        !method.is_empty()
            && method.len() <= 16
            && method.bytes().all(|b| b.is_ascii_uppercase())
            && target.starts_with('/')
            && target.len() <= 2048
            && !target.bytes().any(|b| b.is_ascii_control() || b == b' ')
            && matches!(version, "HTTP/1.1" | "HTTP/1.0"),
        "Malformed HTTP request line"
    );
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').context("Malformed HTTP header")?;
        let name = name.to_ascii_lowercase();
        let value = value.trim();
        ensure!(
            !name.is_empty()
                && name.len() <= 64
                && name.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"!#$%&'*+-.^_`|~".contains(&b))
                && value.len() <= 8192
                && !value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f),
            "Malformed HTTP header"
        );
        ensure!(headers.len() < 64, "Too many HTTP headers");
        headers.push((name, value.to_owned()));
    }
    Ok(RequestHead {
        method: method.to_owned(),
        target: target.to_owned(),
        version: version.to_owned(),
        headers,
    })
}

pub async fn read_head<S: AsyncRead + Unpin>(stream: &mut S) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(end) = buf.windows(4).position(|window| window == b"\r\n\r\n") {
            let split = end + 4;
            return Ok(Some((buf[..end].to_vec(), buf[split..].to_vec())));
        }
        ensure!(buf.len() <= MAX_HTTP_HEAD, "HTTP header too large");
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            if buf.is_empty() {
                return Ok(None);
            }
            bail!("Incomplete HTTP request");
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

pub async fn read_frame<S: AsyncRead + Unpin>(
    stream: &mut S,
    masked: bool,
) -> Result<Option<WsFrame>> {
    let mut header = [0u8; 2];
    match stream.read_exact(&mut header).await {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let fin = header[0] & 0x80 != 0;
    ensure!(header[0] & 0x70 == 0, "Unsupported WebSocket extension");
    let opcode = header[0] & 0x0f;
    let is_masked = header[1] & 0x80 != 0;
    ensure!(is_masked == masked, "Invalid WebSocket masking");
    ensure!(fin, "Fragmented WebSocket frames are not supported");
    let len = match header[1] & 0x7f {
        126 => {
            let mut bytes = [0u8; 2];
            stream.read_exact(&mut bytes).await?;
            usize::from(u16::from_be_bytes(bytes))
        }
        127 => {
            let mut bytes = [0u8; 8];
            stream.read_exact(&mut bytes).await?;
            let len = u64::from_be_bytes(bytes);
            ensure!(len <= MAX_WS_FRAME as u64, "WebSocket frame too large");
            len as usize
        }
        len => usize::from(len),
    };
    ensure!(len <= MAX_WS_FRAME, "WebSocket frame too large");
    ensure!(
        opcode < 8 || len <= 125,
        "Control frame payload is too large"
    );
    let mut mask = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask).await?;
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        stream.read_exact(&mut payload).await?;
    }
    if masked {
        for (index, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[index % 4];
        }
    }
    let frame = match opcode {
        0x1 => WsFrame::Text(payload),
        0x2 => WsFrame::Binary(payload),
        0x8 => WsFrame::Close,
        0x9 => WsFrame::Ping(payload),
        0xa => WsFrame::Pong(payload),
        _ => bail!("Unsupported WebSocket opcode"),
    };
    Ok(Some(frame))
}

pub async fn write_frame<S: AsyncWrite + Unpin>(
    stream: &mut S,
    opcode: u8,
    payload: &[u8],
    masked: bool,
) -> Result<()> {
    ensure!(payload.len() <= MAX_WS_FRAME, "WebSocket frame too large");
    let mut head = Vec::with_capacity(14);
    head.push(0x80 | opcode);
    let mask_bit = if masked { 0x80 } else { 0 };
    if payload.len() <= 125 {
        head.push(mask_bit | payload.len() as u8);
    } else if payload.len() <= usize::from(u16::MAX) {
        head.push(mask_bit | 126);
        head.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        head.push(mask_bit | 127);
        head.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    if masked {
        let mask = rand::random::<[u8; 4]>();
        head.extend_from_slice(&mask);
        let mut body = payload.to_vec();
        for (index, byte) in body.iter_mut().enumerate() {
            *byte ^= mask[index % 4];
        }
        stream.write_all(&head).await?;
        stream.write_all(&body).await?;
    } else {
        stream.write_all(&head).await?;
        stream.write_all(payload).await?;
    }
    stream.flush().await?;
    Ok(())
}

pub async fn write_json<S: AsyncWrite + Unpin>(
    stream: &mut S,
    value: &Value,
    masked: bool,
) -> Result<()> {
    let body = serde_json::to_vec(value)?;
    write_frame(stream, 0x1, &body, masked).await
}

pub async fn write_close<S: AsyncWrite + Unpin>(stream: &mut S, masked: bool) {
    let _ = write_frame(stream, 0x8, &[], masked).await;
}

pub async fn read_json_ignoring_control<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    incoming_masked: bool,
    outgoing_masked: bool,
) -> Result<Option<Value>> {
    loop {
        match read_frame(stream, incoming_masked).await? {
            None => return Ok(None),
            Some(WsFrame::Text(bytes)) => return Ok(Some(serde_json::from_slice(&bytes)?)),
            Some(WsFrame::Ping(payload)) => {
                write_frame(stream, 0xa, &payload, outgoing_masked).await?;
            }
            Some(WsFrame::Pong(_)) => {}
            Some(WsFrame::Close) => return Ok(None),
            Some(WsFrame::Binary(_)) => bail!("Unexpected binary WebSocket message"),
        }
    }
}

pub fn websocket_key() -> String {
    STANDARD.encode(rand::random::<[u8; 16]>())
}

pub fn valid_websocket_key(key: &str) -> bool {
    STANDARD.decode(key).is_ok_and(|bytes| bytes.len() == 16)
}

pub fn websocket_accept(key: &str) -> String {
    let mut context = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
    context.update(key.as_bytes());
    context.update(WS_GUID.as_bytes());
    STANDARD.encode(context.finish().as_ref())
}

pub fn server_tls(cert: &Path, key: &Path) -> Result<TlsAcceptor> {
    let certs = CertificateDer::pem_file_iter(cert)
        .with_context(|| format!("Read certificate {}", cert.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .with_context(|| format!("Parse certificate {}", cert.display()))?;
    ensure!(!certs.is_empty(), "Certificate file has no certificates");
    let key = PrivateKeyDer::from_pem_file(key)
        .with_context(|| format!("Read private key {}", key.display()))?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

pub fn client_tls(extra_ca: Option<&Path>) -> Result<TlsConnector> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(path) = extra_ca {
        for cert in CertificateDer::pem_file_iter(path)
            .with_context(|| format!("Read CA certificate {}", path.display()))?
        {
            roots.add(cert.with_context(|| format!("Parse CA certificate {}", path.display()))?)?;
        }
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

pub async fn connect_tls(connector: TlsConnector, host: &str, port: u16) -> Result<ClientTls> {
    let tcp = timeout(Duration::from_secs(10), TcpStream::connect((host, port)))
        .await
        .context("Tunnel connection timed out")??;
    tcp.set_nodelay(true)?;
    let name = ServerName::try_from(host.to_owned()).context("Invalid tunnel server hostname")?;
    let stream = timeout(Duration::from_secs(15), connector.connect(name, tcp))
        .await
        .context("TLS handshake timed out")??;
    Ok(stream)
}
