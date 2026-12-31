# Desktop app

Tauri v2 shell in `desktop/src-tauri` wraps the Svelte console built in
`web/dist`. It is a separate Cargo workspace so root builds and the 5-OS Checks
matrix stay unchanged.

Current status: the Daylight console is ported (Night Watch was the previous
theme), the browser console, PWA and Python tray are removed from main (D2),
and the desktop security checks are in place. The desktop workflow builds
unsigned binaries and runs a headless check plus Rust unit tests, not a signed
installer. Release `v1.0.2` still includes the older browser console on the
1.0.x line.

## Behaviour

- Reads `config.toml` (`workspace`, `admin_port`, `mcp_port`) and `admin.key`
  (64 hex) in Rust. The state directory is `AMCP_HOME` or `~/.anywheremcp`.
  The owner key stays in the Rust process and is never sent to the webview or
  IPC payloads. On Unix the key must be a regular, non-symlink file with no
  group or world permission bits.
- Frontend calls `desktop_status` and `owner_request` through Tauri invoke.
  `owner_request` accepts only the frozen operation names from the owner API
  contract and posts to the loopback owner API with the owner key. Before each
  request it verifies `GET /api/identity` with a fresh random challenge and an
  HMAC-SHA256 proof keyed by `admin.key`, so a listener that cannot prove
  knowledge of the key never receives `Authorization`. 401 and error bodies
  map to readable messages. Config and key reads are bounded and re-check the
  opened file handle (inode and permissions on Unix).
- The main window is created with navigation restricted to the app origin and
  all new windows denied. The CSP allows only local assets, fonts, styles and
  Tauri IPC; no remote scripts and no `unsafe-eval`.
- If the owner API is not listening, the app looks for the gateway binary in
  `AMCP_DESKTOP_BIN`, next to the desktop executable, or on `PATH`. The
  candidate must be named `anywheremcp` (`anywheremcp.exe` on Windows) and
  resolve outside the configured workspace. It spawns
  `anywheremcp --home <home> start --no-dashboard` without a shell, with a
  cleared environment plus `AMCP_HOME`, `PATH`, `HOME`/`USERPROFILE` and
  `SYSTEMROOT`. A spawned gateway is stopped on tray Quit; an already running
  gateway is left alone.
- Tray menu: Open console, Pause access, Resume access, Kill switch, Quit.
  Menu IDs map to fixed actions only. Closing the window hides it and keeps
  the app in the tray. A second desktop process exits when the state directory
  lock is already held.
- `--desktop-check` prints JSON status and exits 0 when config and owner key
  are valid, 1 otherwise. It does not open a window or spawn a gateway, and its
  output never includes the key.

## Tests

`desktop.yml` runs `cargo test` on Linux, Windows and macOS. Unit tests cover
the operation allowlist, tray action allowlist, navigation guard, CSP and
window configuration, trusted gateway binary resolution, single-instance lock
and Unix owner key permissions. `desktop/smoke.py` checks valid and invalid
keys, loose key modes and symlinked keys on Unix, and asserts that the status
JSON never contains the key. The workflow runs `desktop/launch_smoke.py` on
all three OSes: on Linux under Xvfb it opens the real window and reports
startup time and idle RSS; on Windows it finds the visible `AnywhereMCP` window
through `EnumWindows`; on macOS it uses a CoreGraphics window probe (passed in
run `52963871582`). The `desktop-evaluation` job in `evaluation.yml` runs
`desktop/evaluate.py` for three trials and publishes raw startup/process-tree
RSS JSON.

## Build

Prerequisites: Node 24, Rust stable, and the Tauri system libraries for your OS
(see `.github/workflows/desktop.yml` for the Ubuntu packages).

```sh
npm ci --prefix web
npm run build --prefix web
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path desktop/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo build --release --manifest-path desktop/src-tauri/Cargo.toml --locked
python desktop/smoke.py desktop/src-tauri/target/release/anywheremcp-desktop
```

The binary is `anywheremcp-desktop.exe` on Windows. `desktop/smoke.py` creates
disposable state, checks valid loading, rejects an invalid key, and rejects a
missing key.

## Still open

- Owner walkthrough of the final Figma Screens page (D8).
- Signed installers and bundles for Windows, macOS and Linux.
- A real tray test and D10 sign-off.
