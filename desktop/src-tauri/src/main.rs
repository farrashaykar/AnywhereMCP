#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    Manager, State, Url, WebviewWindowBuilder,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::NewWindowResponse,
};

const OWNER_OPERATIONS: &[&str] = &[
    "state",
    "logs",
    "approvals",
    "desktop",
    "connector",
    "channels",
    "channel_config",
    "channel_test",
    "connection_test",
    "checkpoints",
    "preview",
    "rollback",
    "workflows",
    "workflow_save",
    "workflow_run",
    "workflow_delete",
    "workflow_stop",
    "job_save",
    "issue",
    "tunnel",
    "tunnel_connect",
    "tunnel_disconnect",
    "limits",
    "release_slot",
    "chat",
    "models",
    "test_model",
    "ai",
    "rebuild",
    "clear_index",
    "search",
    "export_memory",
    "run_proposal",
    "revoke",
    "policy",
    "forget",
    "approve",
    "reject",
    "note",
    "kill_switch",
    "unlock",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrayAction {
    Open,
    Pause,
    Resume,
    Kill,
    Quit,
}

fn tray_action(id: &str) -> Option<TrayAction> {
    match id {
        "open" => Some(TrayAction::Open),
        "pause" => Some(TrayAction::Pause),
        "resume" => Some(TrayAction::Resume),
        "kill" => Some(TrayAction::Kill),
        "quit" => Some(TrayAction::Quit),
        _ => None,
    }
}

fn allowed_operation(op: &str) -> bool {
    OWNER_OPERATIONS.contains(&op)
}

enum InstanceLock {
    Held(#[allow(dead_code)] fs::File),
    AlreadyRunning,
    Unavailable,
    Skipped,
}

fn acquire_instance_lock(home: &Path) -> InstanceLock {
    if !home.is_dir() {
        return InstanceLock::Skipped;
    }
    let Ok(file) = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(home.join("desktop.lock"))
    else {
        return InstanceLock::Unavailable;
    };
    match file.try_lock() {
        Ok(()) => InstanceLock::Held(file),
        Err(_) => InstanceLock::AlreadyRunning,
    }
}

fn navigation_allowed(url: &Url) -> bool {
    let host = url.host_str();
    if url.scheme() == "tauri" {
        return host == Some("localhost");
    }
    if cfg!(windows) && matches!(url.scheme(), "http" | "https") {
        return host == Some("tauri.localhost");
    }
    false
}

fn trusted_binary(binary: &Path, workspace: &Path) -> bool {
    if !binary.is_absolute() {
        return false;
    }
    let expected = if cfg!(windows) {
        "anywheremcp.exe"
    } else {
        "anywheremcp"
    };
    if binary.file_name().and_then(|name| name.to_str()) != Some(expected) {
        return false;
    }
    let (Ok(binary), Ok(workspace)) = (binary.canonicalize(), workspace.canonicalize()) else {
        return false;
    };
    binary.is_file() && !binary.starts_with(workspace)
}

fn missing_state(home: &Path) -> String {
    format!(
        "No state in {}. Run anywheremcp init <workspace>, or anywheremcp start --init.",
        home.display()
    )
}

fn read_config(home: &Path) -> Result<RawConfig, String> {
    if !home.is_absolute() {
        return Err(format!(
            "State directory must be an absolute path: {}",
            home.display()
        ));
    }
    let home_meta = fs::symlink_metadata(home).map_err(|_| missing_state(home))?;
    if home_meta.file_type().is_symlink() || !home_meta.is_dir() {
        return Err(format!(
            "State directory {} must be a regular directory (mode 0700 on Unix).",
            home.display()
        ));
    }
    let path = home.join("config.toml");
    let meta = fs::symlink_metadata(&path).map_err(|_| missing_state(home))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "Config at {} must be a regular file.",
            path.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if home_meta.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "Unsafe permissions on {}. Set mode 0700 or run anywheremcp start.",
                home.display()
            ));
        }
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "Unsafe permissions on {}. Set mode 0600 or run anywheremcp start.",
                path.display()
            ));
        }
    }
    let text = fs::read_to_string(&path).map_err(|_| missing_state(home))?;
    let raw: RawConfig = toml::from_str(&text)
        .map_err(|err| format!("Invalid config in {}: {err}", path.display()))?;
    if raw.admin_port == 0
        || raw.mcp_port == 0
        || raw.admin_port == raw.mcp_port
        || !raw.workspace.is_absolute()
        || !raw.workspace.is_dir()
    {
        return Err(format!("Invalid ports or workspace in {}", path.display()));
    }
    Ok(raw)
}

fn read_owner_key(path: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = fs::symlink_metadata(path).map_err(|_| {
            format!(
                "Missing owner key at {}. Run anywheremcp admin-key.",
                path.display()
            )
        })?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!(
                "Owner key at {} must be a regular file. Run anywheremcp admin-key.",
                path.display()
            ));
        }
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "Unsafe permissions on {}. Set mode 0600 or run anywheremcp start.",
                path.display()
            ));
        }
    }
    let raw = fs::read_to_string(path).map_err(|_| {
        format!(
            "Cannot read owner key at {}. Run anywheremcp admin-key.",
            path.display()
        )
    })?;
    if raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(raw)
    } else {
        Err(format!("Invalid owner key in {}", path.display()))
    }
}

struct GatewayConfig {
    workspace: PathBuf,
    admin_port: u16,
    mcp_port: u16,
}

#[derive(Deserialize, Debug)]
struct RawConfig {
    workspace: PathBuf,
    admin_port: u16,
    mcp_port: u16,
}

struct DesktopState {
    home: PathBuf,
    config: Option<GatewayConfig>,
    admin_key: Option<String>,
    error: Option<String>,
    client: reqwest::Client,
    gateway: Mutex<Option<Child>>,
}

fn default_home() -> PathBuf {
    env::var_os("AMCP_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|home| PathBuf::from(home).join(".anywheremcp"))
        })
        .unwrap_or_else(|| PathBuf::from(".anywheremcp"))
}

fn gateway_reachable(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(250),
    )
    .is_ok()
}

fn find_gateway(workspace: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "anywheremcp.exe"
    } else {
        "anywheremcp"
    };
    if let Some(path) = env::var_os("AMCP_DESKTOP_BIN") {
        let path = PathBuf::from(path);
        if trusted_binary(&path, workspace) {
            return Some(path);
        }
        return None;
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(name);
        if trusted_binary(&sibling, workspace) {
            return Some(sibling);
        }
    }
    env::var_os("PATH").and_then(|paths| {
        env::split_paths(&paths)
            .map(|dir| dir.join(name))
            .find(|path| trusted_binary(path, workspace))
    })
}

impl DesktopState {
    fn load() -> Self {
        let home = default_home();
        let mut error = None;
        let mut config = None;
        match read_config(&home) {
            Ok(raw) => {
                config = Some(GatewayConfig {
                    workspace: raw.workspace,
                    admin_port: raw.admin_port,
                    mcp_port: raw.mcp_port,
                });
            }
            Err(message) => error = Some(message),
        }
        let key_path = home.join("admin.key");
        let admin_key = match read_owner_key(&key_path) {
            Ok(raw) => Some(raw),
            Err(message) => {
                if error.is_none() {
                    error = Some(message);
                }
                None
            }
        };
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(130))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            home,
            config,
            admin_key,
            error,
            client,
            gateway: Mutex::new(None),
        }
    }

    fn status(&self) -> Value {
        let running = self
            .config
            .as_ref()
            .is_some_and(|cfg| gateway_reachable(cfg.admin_port));
        json!({
            "ready": self.error.is_none() && self.config.is_some() && self.admin_key.is_some(),
            "error": self.error,
            "home": self.home.to_string_lossy(),
            "admin_port": self.config.as_ref().map(|cfg| cfg.admin_port),
            "mcp_port": self.config.as_ref().map(|cfg| cfg.mcp_port),
            "gateway_running": running,
        })
    }

    fn ensure_gateway(&self) {
        let (Some(cfg), Some(_)) = (&self.config, &self.admin_key) else {
            return;
        };
        if gateway_reachable(cfg.admin_port) {
            return;
        }
        let Some(binary) = find_gateway(&cfg.workspace) else {
            return;
        };
        let mut command = Command::new(binary);
        command
            .arg("--home")
            .arg(&self.home)
            .args(["start", "--no-dashboard"])
            .env_clear()
            .env("AMCP_HOME", &self.home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(path) = env::var_os("PATH") {
            command.env("PATH", path);
        }
        if cfg!(windows) {
            if let Some(root) = env::var_os("SYSTEMROOT") {
                command.env("SYSTEMROOT", root);
            }
            if let Some(profile) = env::var_os("USERPROFILE") {
                command.env("USERPROFILE", profile);
            }
        } else if let Some(home) = env::var_os("HOME") {
            command.env("HOME", home);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        if let Ok(child) = command.spawn() {
            if let Ok(mut slot) = self.gateway.lock() {
                *slot = Some(child);
            }
            for _ in 0..60 {
                if gateway_reachable(cfg.admin_port) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    fn stop_gateway(&self) {
        if let Ok(mut slot) = self.gateway.lock()
            && let Some(mut child) = slot.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    async fn owner_request(&self, op: &str, args: Value) -> Result<Value, String> {
        if !allowed_operation(op) {
            return Err("Unknown operation".into());
        }
        let Some(cfg) = &self.config else {
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "State directory is not initialized".into()));
        };
        let Some(key) = &self.admin_key else {
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "Owner key is missing".into()));
        };
        let response = self
            .client
            .post(format!("http://127.0.0.1:{}/api/{op}", cfg.admin_port))
            .bearer_auth(key)
            .json(&args)
            .send()
            .await
            .map_err(|_| {
                format!(
                    "Cannot reach the gateway on 127.0.0.1:{}. Start it with anywheremcp start.",
                    cfg.admin_port
                )
            })?;
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err("Check your owner key and try again.".into());
        }
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|body| body.get("error").and_then(Value::as_str).map(str::to_owned))
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| {
                    if text.is_empty() {
                        format!("Request failed (HTTP {})", status.as_u16())
                    } else {
                        text
                    }
                });
            return Err(message);
        }
        response
            .json::<Value>()
            .await
            .map_err(|_| "The gateway returned an invalid response.".into())
    }
}

fn show_console(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn spawn_tray_action(app: &tauri::AppHandle, action: TrayAction) {
    let state = app.state::<Arc<DesktopState>>().inner().clone();
    tauri::async_runtime::spawn(async move {
        match action {
            TrayAction::Kill => {
                let _ = state.owner_request("kill_switch", json!({})).await;
            }
            TrayAction::Pause | TrayAction::Resume => {
                let paused = action == TrayAction::Pause;
                if let Ok(mut snapshot) = state.owner_request("state", json!({})).await
                    && let Some(policy) = snapshot.get_mut("policy").and_then(Value::as_object_mut)
                {
                    policy.insert("paused".into(), Value::Bool(paused));
                    let _ = state
                        .owner_request("policy", Value::Object(policy.clone()))
                        .await;
                }
            }
            TrayAction::Open | TrayAction::Quit => {}
        }
    });
}

#[tauri::command]
fn desktop_status(state: State<'_, Arc<DesktopState>>) -> Value {
    state.status()
}

#[tauri::command]
async fn owner_request(
    state: State<'_, Arc<DesktopState>>,
    op: String,
    args: Value,
) -> Result<Value, String> {
    state.owner_request(&op, args).await
}

fn main() {
    if env::args().any(|arg| arg == "--desktop-check") {
        let state = DesktopState::load();
        let status = state.status();
        println!("{status}");
        std::process::exit(if status["ready"] == true { 0 } else { 1 });
    }

    let _instance_lock = match acquire_instance_lock(&default_home()) {
        InstanceLock::AlreadyRunning => {
            eprintln!("AnywhereMCP is already running.");
            return;
        }
        InstanceLock::Unavailable => {
            eprintln!("Cannot open the desktop lock file in the state directory.");
            return;
        }
        lock => lock,
    };

    tauri::Builder::default()
        .setup(|app| {
            let state = Arc::new(DesktopState::load());
            state.ensure_gateway();
            app.manage(state);

            let window_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .cloned()
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "missing main window configuration",
                    )
                })?;
            WebviewWindowBuilder::from_config(app, &window_config)?
                .on_navigation(navigation_allowed)
                .on_new_window(|_, _| -> NewWindowResponse<tauri::Wry> { NewWindowResponse::Deny })
                .build()?;

            let open = MenuItem::with_id(app, "open", "Open console", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pause access", true, None::<&str>)?;
            let resume = MenuItem::with_id(app, "resume", "Resume access", true, None::<&str>)?;
            let kill = MenuItem::with_id(app, "kill", "Kill switch", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let first = PredefinedMenuItem::separator(app)?;
            let second = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[&open, &first, &pause, &resume, &kill, &second, &quit],
            )?;
            let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;
            TrayIconBuilder::new()
                .icon(icon)
                .tooltip("AnywhereMCP")
                .menu(&menu)
                .on_menu_event(|app, event| match tray_action(event.id().as_ref()) {
                    Some(TrayAction::Open) => show_console(app),
                    Some(TrayAction::Pause) => spawn_tray_action(app, TrayAction::Pause),
                    Some(TrayAction::Resume) => spawn_tray_action(app, TrayAction::Resume),
                    Some(TrayAction::Kill) => spawn_tray_action(app, TrayAction::Kill),
                    Some(TrayAction::Quit) => {
                        app.state::<Arc<DesktopState>>().stop_gateway();
                        app.exit(0);
                    }
                    None => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_console(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![desktop_status, owner_request])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running AnywhereMCP desktop");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!(
            "anywheremcp-desktop-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn operation_allowlist_is_frozen() {
        for op in [
            "state",
            "issue",
            "connection_test",
            "workflow_save",
            "job_save",
            "kill_switch",
            "unlock",
            "run_proposal",
        ] {
            assert!(allowed_operation(op), "{op}");
        }
        for op in ["", "State", "../state", "state/../x", "kill", "shell"] {
            assert!(!allowed_operation(op), "{op}");
        }
        assert!(!allowed_operation(&"a".repeat(49)));
    }

    #[test]
    fn tray_menu_is_allowlisted() {
        assert_eq!(tray_action("open"), Some(TrayAction::Open));
        assert_eq!(tray_action("pause"), Some(TrayAction::Pause));
        assert_eq!(tray_action("resume"), Some(TrayAction::Resume));
        assert_eq!(tray_action("kill"), Some(TrayAction::Kill));
        assert_eq!(tray_action("quit"), Some(TrayAction::Quit));
        for id in ["", "shell", "open --flag", "../open", "Pause"] {
            assert_eq!(tray_action(id), None, "{id}");
        }
    }

    #[test]
    fn navigation_stays_inside_the_app() {
        for allowed in ["tauri://localhost/", "tauri://localhost/index.html"] {
            assert!(
                navigation_allowed(&Url::parse(allowed).unwrap()),
                "{allowed}"
            );
        }
        for denied in [
            "https://example.com/",
            "http://127.0.0.1:8932/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "about:blank",
            "https://tauri.localhost.evil.example/",
        ] {
            assert!(
                !navigation_allowed(&Url::parse(denied).unwrap()),
                "{denied}"
            );
        }
        let windows_asset = Url::parse("http://tauri.localhost/index.html").unwrap();
        #[cfg(windows)]
        assert!(navigation_allowed(&windows_asset));
        #[cfg(not(windows))]
        assert!(!navigation_allowed(&windows_asset));
    }

    #[test]
    fn csp_and_manual_window_creation_are_locked() {
        let raw: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = raw["app"]["security"]["csp"].as_str().unwrap();
        assert!(csp.contains("default-src 'self'"), "{csp}");
        assert!(csp.contains("script-src 'self'"), "{csp}");
        assert!(csp.contains("object-src 'none'"), "{csp}");
        assert!(csp.contains("base-uri 'self'"), "{csp}");
        assert!(csp.contains("frame-ancestors 'none'"), "{csp}");
        assert!(!csp.contains("unsafe-eval"), "{csp}");
        assert!(!csp.contains("script-src 'unsafe"), "{csp}");
        assert_eq!(raw["app"]["windows"][0]["create"], Value::Bool(false));
    }

    #[test]
    fn instance_lock_is_exclusive() {
        let root = temp_dir("lock");
        let first = acquire_instance_lock(&root);
        assert!(matches!(&first, InstanceLock::Held(_)));
        assert!(matches!(
            acquire_instance_lock(&root),
            InstanceLock::AlreadyRunning
        ));
        drop(first);
        assert!(matches!(
            acquire_instance_lock(&root),
            InstanceLock::Held(_)
        ));
        assert!(matches!(
            acquire_instance_lock(&root.join("missing")),
            InstanceLock::Skipped
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn gateway_binary_must_be_outside_workspace() {
        let root = temp_dir("binary");
        let workspace = root.join("workspace");
        let outside = root.join("bin");
        fs::create_dir_all(&workspace).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let name = if cfg!(windows) {
            "anywheremcp.exe"
        } else {
            "anywheremcp"
        };
        let inside = workspace.join(name);
        let good = outside.join(name);
        let wrong = outside.join("other");
        fs::write(&inside, b"test").unwrap();
        fs::write(&good, b"test").unwrap();
        fs::write(&wrong, b"test").unwrap();
        assert!(trusted_binary(&good, &workspace));
        assert!(!trusted_binary(&inside, &workspace));
        assert!(!trusted_binary(&wrong, &workspace));
        assert!(!trusted_binary(&outside.join("missing"), &workspace));
        assert!(!trusted_binary(Path::new(name), &workspace));
        assert!(!trusted_binary(&Path::new("nested").join(name), &workspace));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn config_rejects_relative_state_directory() {
        let error = read_config(Path::new("relative-state")).unwrap_err();
        assert!(error.contains("absolute"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn config_requires_private_state_directory_and_file() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = temp_dir("config");
        let home = root.join("state");
        let workspace = root.join("workspace");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&workspace).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let path = home.join("config.toml");
        fs::write(
            &path,
            format!(
                "workspace = \"{}\"\nadmin_port = 18932\nmcp_port = 18931\n",
                workspace.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_config(&home).unwrap().admin_port, 18932);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_config(&home).unwrap_err().contains("permissions"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(read_config(&home).unwrap_err().contains("permissions"));
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let outside = root.join("outside.toml");
        fs::write(&outside, "not used").unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&outside, &path).unwrap();
        assert!(read_config(&home).unwrap_err().contains("regular file"));
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn owner_key_requires_private_regular_file() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = temp_dir("key");
        let key = root.join("admin.key");
        fs::write(&key, "a".repeat(64)).unwrap();
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_owner_key(&key).unwrap(), "a".repeat(64));
        fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
        let loose = read_owner_key(&key).unwrap_err();
        assert!(loose.contains("permissions"), "{loose}");
        assert!(!loose.contains("aaaa"));
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&key, "not-a-key").unwrap();
        assert!(
            read_owner_key(&key)
                .unwrap_err()
                .contains("Invalid owner key")
        );
        fs::remove_file(&key).unwrap();
        let outside = root.join("outside.key");
        fs::write(&outside, "b".repeat(64)).unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&outside, &key).unwrap();
        let link = read_owner_key(&key).unwrap_err();
        assert!(link.contains("regular file"), "{link}");
        assert!(!link.contains("bbbb"));
        let _ = fs::remove_dir_all(&root);
    }
}
