//! Automatic one-click public Quick Tunnel managed by the gateway.
//! Supports Cloudflare Quick Tunnel and OpenSSH-based localhost.run or Pinggy
//! free tunnels. The persisted provider field also leaves room for a managed
//! AnywhereMCP relay without a schema change.
use crate::{App, config};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::watch,
};
use url::Url;

#[cfg(target_os = "linux")]
const PR_SET_PDEATHSIG: i32 = 1;
#[cfg(target_os = "linux")]
const SIGTERM: i32 = 15;
#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn prctl(option: i32, arg2: i32, arg3: usize, arg4: usize, arg5: usize) -> i32;
}

const FILE: &str = "quick.toml";
const CLOUDFLARED_VERSION: &str = "2026.12.2";
const MAX_DOWNLOAD_BYTES: u64 = 128 * 1024 * 1024;
const QUICK_SSH_KEY: &str = "quick_ssh_key";
const QUICK_KNOWN_HOSTS: &str = "quick_known_hosts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Provider {
    Cloudflare,
    LocalhostRun,
    Pinggy,
}

impl Provider {
    const ALL: [Provider; 3] = [
        Provider::Cloudflare,
        Provider::LocalhostRun,
        Provider::Pinggy,
    ];

    fn id(self) -> &'static str {
        match self {
            Provider::Cloudflare => "cloudflare",
            Provider::LocalhostRun => "localhostrun",
            Provider::Pinggy => "pinggy",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.id() == value)
    }

    fn host_allowed(self, host: &str) -> bool {
        let suffixes: &[&str] = match self {
            Provider::Cloudflare => &[".trycloudflare.com"],
            Provider::LocalhostRun => &[".lhr.life", ".lhr.rocks"],
            Provider::Pinggy => &[".pinggy-free.link", ".free.pinggy.net"],
        };
        suffixes.iter().any(|suffix| host.ends_with(suffix))
    }
}

fn default_provider() -> String {
    Provider::Cloudflare.id().to_owned()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct QuickConfig {
    #[serde(default = "default_provider")]
    provider: String,
    enabled: bool,
    #[serde(default)]
    host: Option<String>,
}

struct State {
    config: Option<QuickConfig>,
    phase: String,
    endpoint: Option<String>,
    host: Option<String>,
    error: Option<String>,
    cancel: Option<watch::Sender<bool>>,
    generation: u64,
}

pub struct QuickTunnel {
    state: Mutex<State>,
    provider_cache: Mutex<Option<(Instant, Vec<Value>)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn load_config(home: &Path) -> Result<Option<QuickConfig>> {
    let Some(raw) = config::read_optional_private_file(home, FILE, true)? else {
        return Ok(None);
    };
    let config: QuickConfig = toml::from_str(&raw).context("Invalid quick.toml")?;
    let provider = Provider::parse(&config.provider)
        .context("Unsupported Quick Tunnel provider in quick.toml")?;
    if let Some(host) = &config.host {
        let host = crate::access::parse_host_name(host)?;
        ensure!(
            provider.host_allowed(&host),
            "Invalid Quick Tunnel hostname in quick.toml"
        );
    }
    Ok(Some(config))
}

fn save_config(home: &Path, config: &QuickConfig) -> Result<()> {
    config::write_private_atomic(home, FILE, toml::to_string(config)?.as_bytes())
}

impl QuickTunnel {
    pub fn load(home: &Path) -> Result<Self> {
        let config = load_config(home)?;
        let phase = if config.as_ref().is_some_and(|item| item.enabled) {
            "starting"
        } else {
            "off"
        };
        Ok(Self {
            state: Mutex::new(State {
                config,
                phase: phase.into(),
                endpoint: None,
                host: None,
                error: None,
                cancel: None,
                generation: 0,
            }),
            provider_cache: Mutex::new(None),
        })
    }

    fn providers(&self) -> Vec<Value> {
        const CACHE_TTL: Duration = Duration::from_secs(30);
        let now = Instant::now();
        let mut cache = lock(&self.provider_cache);
        if let Some((at, providers)) = cache.as_ref()
            && now.duration_since(*at) < CACHE_TTL
        {
            return providers.clone();
        }
        let providers: Vec<Value> = Provider::ALL
            .iter()
            .map(|provider| {
                let reason = provider_unavailable_reason(*provider);
                json!({
                    "id": provider.id(),
                    "available": reason.is_none(),
                    "reason": reason,
                })
            })
            .collect();
        *cache = Some((now, providers.clone()));
        providers
    }

    pub fn status(&self) -> Value {
        let state = lock(&self.state);
        let enabled = state.config.as_ref().is_some_and(|item| item.enabled);
        let providers = self.providers();
        json!({
            "configured": state.config.is_some(),
            "enabled": enabled,
            "provider": state.config.as_ref().map(|item| item.provider.clone()).unwrap_or_else(default_provider),
            "providers": providers,
            "state": state.phase,
            "endpoint": state.endpoint,
            "host": state.host,
            "error": state.error,
        })
    }

    fn config(&self) -> Option<QuickConfig> {
        lock(&self.state).config.clone()
    }

    fn set_config(&self, config: QuickConfig) {
        lock(&self.state).config = Some(config);
    }

    fn clear_config(&self) {
        let mut state = lock(&self.state);
        state.config = None;
        state.phase = "off".into();
        state.endpoint = None;
        state.host = None;
        state.error = None;
    }

    fn begin_task(&self) -> (watch::Receiver<bool>, u64) {
        let mut state = lock(&self.state);
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        if let Some(cancel) = state.cancel.take() {
            let _ = cancel.send(true);
        }
        let (sender, receiver) = watch::channel(false);
        state.cancel = Some(sender);
        state.phase = "starting".into();
        state.endpoint = None;
        state.host = None;
        state.error = None;
        (receiver, generation)
    }

    fn stop_active(&self, phase: &str, error: Option<String>) -> Option<String> {
        let mut state = lock(&self.state);
        state.generation = state.generation.wrapping_add(1);
        if let Some(cancel) = state.cancel.take() {
            let _ = cancel.send(true);
        }
        state.phase = phase.into();
        state.endpoint = None;
        state.error = error;
        state.host.take()
    }

    fn commit_on(
        &self,
        generation: u64,
        home: &Path,
        config: QuickConfig,
        host: &str,
    ) -> Result<bool> {
        let mut state = lock(&self.state);
        if state.generation != generation {
            return Ok(false);
        }
        save_config(home, &config)?;
        state.config = Some(config);
        state.phase = "on".into();
        state.endpoint = Some(format!("https://{host}/mcp"));
        state.host = Some(host.to_owned());
        state.error = None;
        Ok(true)
    }

    fn fail(&self, generation: u64, home: &Path, error: String) -> (bool, Option<String>) {
        let mut state = lock(&self.state);
        if state.generation != generation {
            return (false, None);
        }
        state.phase = "error".into();
        state.endpoint = None;
        state.host = None;
        state.error = Some(error);
        let Some(stale) = state.config.as_ref().and_then(|item| item.host.clone()) else {
            return (true, None);
        };
        if let Some(config) = state.config.as_mut() {
            config.host = None;
            let _ = save_config(home, config);
        }
        (true, Some(stale))
    }
}

async fn remove_host(app: &App, host: &str) -> Result<()> {
    let db = app.db.lock().await;
    if db.hosts(&app.config)?.iter().any(|saved| saved == host) {
        db.tunnel(
            &app.config,
            json!({"url": format!("https://{host}/mcp"), "mode": "remove"}),
        )?;
    }
    Ok(())
}

async fn remove_registered_hosts(
    app: &App,
    config: &Option<QuickConfig>,
    live: Option<String>,
) -> Result<()> {
    let mut hosts = Vec::new();
    if let Some(host) = config.as_ref().and_then(|item| item.host.clone()) {
        hosts.push(host);
    }
    if let Some(host) = live
        && !hosts.contains(&host)
    {
        hosts.push(host);
    }
    for host in hosts {
        remove_host(app, &host).await?;
    }
    Ok(())
}

async fn switch_host(app: &App, old: Option<&str>, new: &str) -> Result<()> {
    let db = app.db.lock().await;
    if let Some(old) = old
        && old != new
        && db.hosts(&app.config)?.iter().any(|saved| saved == old)
    {
        db.tunnel(
            &app.config,
            json!({"url": format!("https://{old}/mcp"), "mode": "remove"}),
        )?;
    }
    if !db.hosts(&app.config)?.iter().any(|saved| saved == new) {
        db.tunnel(
            &app.config,
            json!({"url": format!("https://{new}/mcp"), "mode": "add"}),
        )?;
    }
    Ok(())
}

fn parse_quick_url(provider: Provider, line: &str) -> Option<String> {
    let clean: String = line.chars().filter(|c| !c.is_control()).collect();
    let start = clean.find("https://")?;
    let rest = &clean[start + "https://".len()..];
    let end = rest
        .find(|c: char| {
            !(c.is_ascii_alphanumeric()
                || matches!(c, '-' | '.' | '/' | '?' | '#' | ':' | '@' | '%'))
        })
        .unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains(':') {
        return None;
    }
    let url = Url::parse(&format!("https://{authority}")).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    if !provider.host_allowed(&host) {
        return None;
    }
    crate::access::parse_host_name(&host).ok()
}

fn find_program(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let candidate = dir.join(&file);
            candidate.is_file().then_some(candidate)
        })
    })
}

fn provider_unavailable_reason(provider: Provider) -> Option<String> {
    match provider {
        Provider::Cloudflare => None,
        Provider::LocalhostRun => find_program("ssh")
            .is_none()
            .then(|| "Install OpenSSH (ssh) to use localhost.run".to_owned()),
        Provider::Pinggy => {
            if find_program("ssh").is_none() {
                Some("Install OpenSSH (ssh) to use Pinggy".to_owned())
            } else if find_program("ssh-keygen").is_none() {
                Some("Install OpenSSH ssh-keygen to use Pinggy".to_owned())
            } else {
                None
            }
        }
    }
}

fn outside_workspace(app: &App, path: PathBuf) -> Result<PathBuf> {
    let workspace = app
        .config
        .workspace
        .canonicalize()
        .unwrap_or_else(|_| app.config.workspace.clone());
    let resolved = path.canonicalize().unwrap_or(path);
    ensure!(
        !resolved.starts_with(&workspace),
        "Keep Quick Tunnel helpers outside the workspace"
    );
    Ok(resolved)
}

fn ensure_known_hosts(app: &App) -> Result<()> {
    let path = app.home.join(QUICK_KNOWN_HOSTS);
    if let Ok(meta) = fs::symlink_metadata(&path) {
        ensure!(
            !meta.file_type().is_symlink() && meta.is_file(),
            "{} must be a regular file",
            path.display()
        );
    }
    Ok(())
}

fn restrict_private_file(path: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

async fn ensure_ssh_key(app: &App) -> Result<()> {
    let key = app.home.join(QUICK_SSH_KEY);
    if is_regular_file(&key)? {
        restrict_private_file(&key, 0o600)?;
        return Ok(());
    }
    let keygen = outside_workspace(
        app,
        find_program("ssh-keygen").context("OpenSSH ssh-keygen is required for Pinggy")?,
    )?;
    let public = app.home.join(format!("{QUICK_SSH_KEY}.pub"));
    if let Ok(meta) = fs::symlink_metadata(&public) {
        ensure!(
            !meta.file_type().is_symlink() && meta.is_file(),
            "{} must be a regular file",
            public.display()
        );
        let _ = fs::remove_file(&public);
    }
    let status = Command::new(&keygen)
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            "anywheremcp-quick-tunnel",
            "-f",
        ])
        .arg(&key)
        .current_dir(&app.home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .context("Generate Pinggy SSH key")?;
    ensure!(
        status.success() || is_regular_file(&key)?,
        "Generate Pinggy SSH key"
    );
    let meta = fs::symlink_metadata(&key)?;
    ensure!(
        !meta.file_type().is_symlink() && meta.is_file(),
        "{} must be a regular file",
        key.display()
    );
    restrict_private_file(&key, 0o600)?;
    Ok(())
}

fn remove_quick_ssh_state(app: &App) {
    let public = format!("{QUICK_SSH_KEY}.pub");
    for name in [QUICK_SSH_KEY, public.as_str(), QUICK_KNOWN_HOSTS] {
        let path = app.home.join(name);
        if let Ok(meta) = fs::symlink_metadata(&path)
            && !meta.file_type().is_symlink()
            && meta.is_file()
        {
            let _ = fs::remove_file(&path);
        }
    }
}

struct Launch {
    program: PathBuf,
    args: Vec<String>,
}

async fn build_launch(app: &App, provider: Provider) -> Result<Launch> {
    let port = app.config.mcp_port;
    match provider {
        Provider::Cloudflare => {
            let binary = ensure_cloudflared(app).await?;
            let local = format!("http://127.0.0.1:{port}/");
            Ok(Launch {
                program: binary,
                args: vec![
                    "tunnel".into(),
                    "--no-autoupdate".into(),
                    "--url".into(),
                    local,
                ],
            })
        }
        Provider::LocalhostRun => {
            let program = outside_workspace(
                app,
                find_program("ssh").context("OpenSSH ssh is required for localhost.run")?,
            )?;
            ensure_known_hosts(app)?;
            let mut args: Vec<String> = [
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "StrictHostKeyChecking=accept-new",
                "-o",
                "UserKnownHostsFile=quick_known_hosts",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ConnectTimeout=15",
                "-o",
                "ServerAliveInterval=30",
                "-o",
                "ServerAliveCountMax=3",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            args.push("-R".into());
            args.push(format!("80:127.0.0.1:{port}"));
            args.push("nokey@localhost.run".into());
            Ok(Launch { program, args })
        }
        Provider::Pinggy => {
            let program = outside_workspace(
                app,
                find_program("ssh").context("OpenSSH ssh is required for Pinggy")?,
            )?;
            ensure_ssh_key(app).await?;
            ensure_known_hosts(app)?;
            let key = app.home.join(QUICK_SSH_KEY);
            let mut args: Vec<String> = [
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "StrictHostKeyChecking=accept-new",
                "-o",
                "UserKnownHostsFile=quick_known_hosts",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ConnectTimeout=15",
                "-o",
                "ServerAliveInterval=30",
                "-o",
                "ServerAliveCountMax=3",
                "-o",
                "IdentitiesOnly=yes",
                "-i",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            args.push(key.display().to_string());
            args.extend(["-p".into(), "443".into()]);
            args.push(format!("-R0:127.0.0.1:{port}"));
            args.push("free.pinggy.io".into());
            Ok(Launch { program, args })
        }
    }
}

fn cloudflared_asset() -> Result<(&'static str, &'static str, bool)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok((
            "cloudflared-windows-amd64.exe",
            "6957105acaf646bd45a85f651057bde93738a7124dc41d6324f8abfe530a7264",
            false,
        )),
        ("linux", "x86_64") => Ok((
            "cloudflared-linux-amd64",
            "758796d8fdea3c095a6899865e50a7a80b99d12d63a6e0e881ac14dcb1da51c2",
            false,
        )),
        ("linux", "aarch64") => Ok((
            "cloudflared-linux-arm64",
            "4dcab96c353485a9b7f3919c2762f2875560553469460c821a696b6f16e2d947",
            false,
        )),
        ("macos", "x86_64") => Ok((
            "cloudflared-darwin-amd64.tgz",
            "9baf2bba0c2d8e7cf4e78e7a452cd69a045d4c02d4b46e2267d2bb8e5230bbe7",
            true,
        )),
        ("macos", "aarch64") => Ok((
            "cloudflared-darwin-arm64.tgz",
            "fc141a98e7ea45a691b9c5b72fde614b1e5f17bf4ae3e499084a8da6d6595082",
            true,
        )),
        _ => bail!("Quick Tunnel is not available for this platform"),
    }
}

fn ensure_private_dir(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => ensure!(
            !meta.file_type().is_symlink() && meta.is_dir(),
            "{} must be a regular directory",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            #[allow(unused_mut)]
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.recursive(true).create(path)?;
        }
        Err(error) => return Err(error.into()),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn is_regular_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink() && meta.is_file(),
                "{} must be a regular file",
                path.display()
            );
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn cloudflared_file_name() -> String {
    if cfg!(windows) {
        format!("cloudflared-{CLOUDFLARED_VERSION}.exe")
    } else {
        format!("cloudflared-{CLOUDFLARED_VERSION}")
    }
}

fn private_write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o700);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

async fn download_cloudflared(tools: &Path, target: &Path) -> Result<()> {
    let (asset, expected, archive) = cloudflared_asset()?;
    let url = format!(
        "https://github.com/cloudflare/cloudflared/releases/download/{CLOUDFLARED_VERSION}/{asset}"
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()?;
    let response = client
        .get(&url)
        .send()
        .await
        .context("Download the Quick Tunnel helper")?;
    ensure!(
        response.status().is_success(),
        "Cannot download the Quick Tunnel helper (HTTP {})",
        response.status().as_u16()
    );
    let bytes = response.bytes().await.context("Read Quick Tunnel helper")?;
    ensure!(!bytes.is_empty(), "Quick Tunnel helper download was empty");
    ensure!(
        bytes.len() as u64 <= MAX_DOWNLOAD_BYTES,
        "Quick Tunnel helper download is too large"
    );
    let actual = hex::encode(Sha256::digest(&bytes));
    ensure!(
        actual.eq_ignore_ascii_case(expected),
        "Quick Tunnel helper checksum mismatch"
    );
    let tmp = tools.join(format!(".cloudflared-{}.tmp", config::secret()));
    let extract = tools.join(format!(".cloudflared-{}.extract", config::secret()));
    let result = (|| -> Result<()> {
        private_write_new(&tmp, &bytes)?;
        if archive {
            ensure_private_dir(&extract)?;
            let status = std::process::Command::new("tar")
                .args(["-xzf"])
                .arg(&tmp)
                .arg("-C")
                .arg(&extract)
                .status()
                .context("Extract Quick Tunnel helper")?;
            ensure!(status.success(), "Cannot extract Quick Tunnel helper");
            let source = extract.join("cloudflared");
            ensure!(
                source.is_file(),
                "Quick Tunnel archive did not contain cloudflared"
            );
            fs::rename(source, target)?;
        } else {
            fs::rename(&tmp, target)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(target, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&tmp);
    let _ = fs::remove_dir_all(&extract);
    result
}

async fn ensure_cloudflared(app: &App) -> Result<PathBuf> {
    if let Some(raw) = std::env::var_os("AMCP_CLOUDFLARED_BIN") {
        let path = PathBuf::from(raw);
        ensure!(
            path.is_absolute(),
            "AMCP_CLOUDFLARED_BIN must be an absolute path"
        );
        let path = path
            .canonicalize()
            .context("AMCP_CLOUDFLARED_BIN does not exist")?;
        ensure!(path.is_file(), "AMCP_CLOUDFLARED_BIN must be a file");
        let workspace = app
            .config
            .workspace
            .canonicalize()
            .unwrap_or_else(|_| app.config.workspace.clone());
        ensure!(
            !path.starts_with(&workspace),
            "Keep AMCP_CLOUDFLARED_BIN outside the workspace"
        );
        return Ok(path);
    }
    let tools = app.home.join("tools");
    ensure_private_dir(&tools)?;
    let target = tools.join(cloudflared_file_name());
    if is_regular_file(&target)? {
        return Ok(target);
    }
    download_cloudflared(&tools, &target).await?;
    Ok(target)
}

async fn wait_cancel(receiver: &mut watch::Receiver<bool>) {
    if *receiver.borrow() {
        return;
    }
    let _ = receiver.changed().await;
}

fn push_tail(tail: &mut VecDeque<String>, line: &str) {
    let clean: String = line.chars().filter(|c| !c.is_control()).take(240).collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return;
    }
    if tail.len() == 5 {
        tail.pop_front();
    }
    tail.push_back(clean.to_owned());
}

async fn run(app: App, config: QuickConfig, mut cancel: watch::Receiver<bool>, generation: u64) {
    match run_inner(&app, &config, &mut cancel, generation).await {
        Err(error) if !*cancel.borrow() => {
            let (current, stale) = app.quick.fail(generation, &app.home, error.to_string());
            if let Some(host) = stale {
                let _ = remove_host(&app, &host).await;
            }
            if current {
                let _ = app.db.lock().await.audit("Owner", "quick_tunnel", "failed");
            }
        }
        _ => {}
    }
}

async fn run_inner(
    app: &App,
    config: &QuickConfig,
    cancel: &mut watch::Receiver<bool>,
    generation: u64,
) -> Result<()> {
    let provider =
        Provider::parse(&config.provider).context("Unsupported Quick Tunnel provider")?;
    let launch = build_launch(app, provider).await?;
    if *cancel.borrow() {
        return Ok(());
    }
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        .current_dir(&app.home)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(target_os = "linux")]
    unsafe {
        command.pre_exec(|| {
            // SAFETY: prctl with PR_SET_PDEATHSIG and SIGTERM uses only
            // constant arguments and does not touch shared memory.
            if prctl(PR_SET_PDEATHSIG, SIGTERM, 0, 0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    #[cfg(windows)]
    command.creation_flags(crate::harness::win_job::CREATE_SUSPENDED | 0x0800_0000);
    let mut child = command
        .spawn()
        .with_context(|| format!("Start Quick Tunnel helper {}", launch.program.display()))?;
    #[cfg(windows)]
    let _process_job = {
        let raw = child
            .raw_handle()
            .ok_or_else(|| anyhow::anyhow!("Quick Tunnel process handle unavailable"))?;
        let pid = child
            .id()
            .ok_or_else(|| anyhow::anyhow!("Quick Tunnel process id unavailable"))?;
        let job = crate::harness::win_job::Job::attach(raw)?;
        job.set_kill_on_close()?;
        crate::harness::win_job::resume(pid)?;
        job
    };
    let stdout = child.stdout.take().context("Quick Tunnel stdout")?;
    let stderr = child.stderr.take().context("Quick Tunnel stderr")?;
    let mut out = BufReader::new(stdout).lines();
    let mut err = BufReader::new(stderr).lines();
    let mut out_done = false;
    let mut err_done = false;
    let mut tail = VecDeque::new();
    let mut host = None;

    while host.is_none() && !(out_done && err_done) {
        tokio::select! {
            _ = wait_cancel(cancel) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Ok(());
            }
            line = out.next_line(), if !out_done => {
                match line {
                    Ok(Some(text)) => {
                        if let Some(found) = parse_quick_url(provider, &text) {
                            host = Some(found);
                        } else {
                            push_tail(&mut tail, &text);
                        }
                    }
                    Ok(None) => out_done = true,
                    Err(error) => { out_done = true; push_tail(&mut tail, &error.to_string()); }
                }
            }
            line = err.next_line(), if !err_done => {
                match line {
                    Ok(Some(text)) => {
                        if let Some(found) = parse_quick_url(provider, &text) {
                            host = Some(found);
                        } else {
                            push_tail(&mut tail, &text);
                        }
                    }
                    Ok(None) => err_done = true,
                    Err(error) => { err_done = true; push_tail(&mut tail, &error.to_string()); }
                }
            }
        }
    }
    let Some(host) = host else {
        let _ = child.kill().await;
        let _ = child.wait().await;
        let detail = tail
            .back()
            .cloned()
            .unwrap_or_else(|| "closed before printing a public URL".into());
        bail!("Quick Tunnel helper {detail}");
    };
    let updated = QuickConfig {
        provider: config.provider.clone(),
        enabled: true,
        host: Some(host.clone()),
    };
    if *cancel.borrow() {
        let _ = child.kill().await;
        let _ = child.wait().await;
        return Ok(());
    }
    if let Err(error) = switch_host(app, config.host.as_deref(), &host).await {
        let _ = child.kill().await;
        let _ = child.wait().await;
        return Err(error).context("Register Quick Tunnel hostname");
    }
    match app.quick.commit_on(generation, &app.home, updated, &host) {
        Ok(true) => {}
        Ok(false) => {
            let _ = remove_host(app, &host).await;
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Ok(());
        }
        Err(error) => {
            let _ = remove_host(app, &host).await;
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(error);
        }
    }
    let _ = app
        .db
        .lock()
        .await
        .audit("Owner", &format!("quick_tunnel {host}"), "connected");

    loop {
        tokio::select! {
            _ = wait_cancel(cancel) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Ok(());
            }
            line = out.next_line(), if !out_done => {
                if matches!(line, Ok(None) | Err(_)) {
                    out_done = true;
                }
            }
            line = err.next_line(), if !err_done => {
                if matches!(line, Ok(None) | Err(_)) {
                    err_done = true;
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(500)) => {
                if let Ok(Some(status)) = child.try_wait() {
                    bail!("Quick Tunnel helper stopped ({status})");
                }
            }
        }
    }
}

pub async fn control(app: &App, args: Value) -> Result<Value> {
    let object = args.as_object().context("Expected a Quick Tunnel action")?;
    ensure!(
        object
            .keys()
            .all(|key| matches!(key.as_str(), "action" | "provider")),
        "Unknown Quick Tunnel setting"
    );
    let action = object
        .get("action")
        .and_then(Value::as_str)
        .context("Choose start, stop, cleanup or status")?;
    if action != "start" {
        ensure!(
            !object.contains_key("provider"),
            "Provider only applies to start"
        );
    }
    match action {
        "start" => {
            ensure!(
                !app.db.lock().await.locked()?,
                "Emergency lock active. Review and unlock before making changes."
            );
            let requested = match object.get("provider") {
                None | Some(Value::Null) => None,
                Some(Value::String(value)) => {
                    Some(Provider::parse(value).context("Unsupported Quick Tunnel provider")?)
                }
                Some(_) => bail!("Provider must be a string"),
            };
            let config = app.quick.config();
            let current_provider = config
                .as_ref()
                .and_then(|item| Provider::parse(&item.provider))
                .unwrap_or(Provider::Cloudflare);
            let provider = requested.unwrap_or(current_provider);
            if let Some(reason) = provider_unavailable_reason(provider) {
                bail!("{reason}");
            }
            if provider != current_provider {
                let live = app.quick.stop_active("off", None);
                remove_registered_hosts(app, &config, live).await?;
            }
            let host = if provider == current_provider {
                config.as_ref().and_then(|item| item.host.clone())
            } else {
                None
            };
            let updated = QuickConfig {
                provider: provider.id().to_owned(),
                enabled: true,
                host,
            };
            save_config(&app.home, &updated)?;
            app.quick.set_config(updated.clone());
            let (cancel, generation) = app.quick.begin_task();
            let task_app = app.clone();
            tokio::spawn(async move {
                run(task_app, updated, cancel, generation).await;
            });
            app.db
                .lock()
                .await
                .audit("Owner", "quick_tunnel_start", "ok")?;
            Ok(app.quick.status())
        }
        "stop" => {
            let config = app.quick.config();
            let live = app.quick.stop_active("off", None);
            remove_registered_hosts(app, &config, live).await?;
            if let Some(config) = config {
                let updated = QuickConfig {
                    provider: config.provider,
                    enabled: false,
                    host: None,
                };
                save_config(&app.home, &updated)?;
                app.quick.set_config(updated);
            }
            app.db
                .lock()
                .await
                .audit("Owner", "quick_tunnel_stop", "ok")?;
            Ok(app.quick.status())
        }
        "cleanup" => {
            let config = app.quick.config();
            let live = app.quick.stop_active("off", None);
            remove_registered_hosts(app, &config, live).await?;
            config::remove_private_file(&app.home, FILE)?;
            remove_quick_ssh_state(app);
            app.quick.clear_config();
            app.db
                .lock()
                .await
                .audit("Owner", "quick_tunnel_cleanup", "ok")?;
            Ok(app.quick.status())
        }
        "status" => Ok(app.quick.status()),
        _ => bail!("Unknown Quick Tunnel action"),
    }
}

pub async fn start(app: &App) {
    let Some(config) = app.quick.config() else {
        return;
    };
    if !config.enabled {
        return;
    }
    if app.db.lock().await.locked().unwrap_or(false) {
        let _ = app
            .quick
            .stop_active("stopped", Some("Emergency lock active".into()));
        return;
    }
    let (cancel, generation) = app.quick.begin_task();
    let task_app = app.clone();
    tokio::spawn(async move {
        run(task_app, config, cancel, generation).await;
    });
}

pub async fn emergency_stop(app: &App) {
    let config = app.quick.config();
    let live = app
        .quick
        .stop_active("stopped", Some("Emergency lock active".into()));
    let _ = remove_registered_hosts(app, &config, live).await;
    remove_quick_ssh_state(app);
    if let Some(config) = config {
        let updated = QuickConfig {
            provider: config.provider,
            enabled: false,
            host: None,
        };
        let _ = save_config(&app.home, &updated);
        app.quick.set_config(updated);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quick_urls_per_provider() {
        assert_eq!(
            parse_quick_url(
                Provider::Cloudflare,
                "INF |  https://blue-cat.trycloudflare.com  |"
            )
            .as_deref(),
            Some("blue-cat.trycloudflare.com")
        );
        assert_eq!(
            parse_quick_url(Provider::Cloudflare, "INF https://a-b.trycloudflare.com/").as_deref(),
            Some("a-b.trycloudflare.com")
        );
        assert_eq!(
            parse_quick_url(
                Provider::LocalhostRun,
                "tunneled with tls termination, https://5eda5bba193d6e.app.lhr.life"
            )
            .as_deref(),
            Some("5eda5bba193d6e.app.lhr.life")
        );
        assert_eq!(
            parse_quick_url(Provider::Pinggy, "https://bkare-2402.run.pinggy-free.link").as_deref(),
            Some("bkare-2402.run.pinggy-free.link")
        );
        for bad in [
            "https://evil.example/mcp",
            "http://blue-cat.trycloudflare.com",
            "https://blue-cat.trycloudflare.com/extra",
            "https://user@blue-cat.trycloudflare.com",
            "https://blue-cat.trycloudflare.com?x=1",
            "https://blue-cat.trycloudflare.com#frag",
            "https://blue-cat.trycloudflare.com:443",
            "https://blue-cat.trycloudflare.com.evil.example",
            "no url here",
        ] {
            assert_eq!(parse_quick_url(Provider::Cloudflare, bad), None, "{bad}");
        }
        assert_eq!(
            parse_quick_url(Provider::LocalhostRun, "https://blue-cat.trycloudflare.com"),
            None
        );
        assert_eq!(
            parse_quick_url(Provider::Pinggy, "https://evil.example"),
            None
        );
        assert_eq!(
            parse_quick_url(Provider::LocalhostRun, "https://admin.localhost.run/"),
            None
        );
        assert_eq!(
            parse_quick_url(Provider::Cloudflare, "https://5eda5bba193d6e.app.lhr.life"),
            None
        );
    }
}
