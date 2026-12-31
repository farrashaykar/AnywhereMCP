# Deployment matrix

One place to see every supported path, its status, and what changes in
v2.0.0. Rule: nothing is removed without explicit approval; superseded paths
keep working until their replacement ships and are labelled here.
Source-build compatibility vs binary packaging are kept separate
(`COMPATIBILITY.md`).

## Current paths (v1.x)

| Path | Platform | Status | Where |
| --- | --- | --- | --- |
| One-line Linux installer (SHA256 verified, rollback) | Linux x86-64, glibc ≥ 2.39 | current, recommended Linux install; covered by the Checks install smoke job | `packaging/install-web.sh`, `README.md` |
| Offline bundle + `install.sh` (install/rollback, SHA256) | Linux x86-64, glibc ≥ 2.39 | current; offline install and rollback | `packaging/install.sh`, `docs/linux.md` |
| systemd user service (NoNewPrivileges, UMask 0077, control-group kill) | Linux | current, always-on option | `packaging/anywheremcp.service` |
| supervisor program (stopasgroup/killasgroup) | Linux/POSIX | current alternative to systemd | `packaging/supervisor.conf` |
| Bundle builder | Linux x86-64 only | maintainer tool, not a user path | `packaging/linux.py` |
| Release binaries | Windows x86-64, macOS Apple Silicon and Intel, Linux ARM64 | current; live in `v1.0.2` and listed in `AnywhereMCP-1.0.2-SHA256SUMS.txt` | GitHub Releases |
| CI artifact exe (per commit) | Windows x86-64 | current; per-commit artifact in addition to the release exe | Checks workflow artifact `anywheremcp-windows-x86_64` |
| Build from source | any platform | fallback; CI verifies five targets | `README.md`, `COMPATIBILITY.md` |
| Installable web console (PWA manifest + service worker) | any browser | removed in v2.0.0 (D2); last shipped in v1.0.2. Gateway routes return 404 | `tests/desktop_ui.py` |
| Python tray shortcut | Linux with XEmbed tray | removed in v2.0.0 (D2); replaced by the desktop tray | `desktop/src-tauri/src/main.rs` |
| Operator-managed HTTPS proxy / third-party tunnel | any | current remote-access path; stays optional | `docs/access.md` |

## Not a deployment path

- **Docker**: there is no deployment image. Docker is used only for optional
  job isolation (`src/container.rs`, unix socket on Unix and Docker named pipe
  on Windows, targeting Linux containers). Do not advertise a Docker
  deployment.

## Release assets and npm (v1.0.2+)

| Path | Platform | Status | Where |
| --- | --- | --- | --- |
| npm installer wrapper (`npm i -g anywheremcp`) | Windows x86-64, macOS Apple Silicon/Intel, Linux x86-64/ARM64 with Node.js 18+ | live on npm as `anywheremcp@1.0.2`; downloads and SHA-256 verifies the matching release asset (#5, D5) | `npm/`, `.github/workflows/publish-npm.yml` |
| One-line installer scripts for Windows, macOS and Linux ARM64 | Windows, macOS, Linux ARM64 | scripts resolve the latest release and verify SHA256; release assets exist from `v1.0.2` | `packaging/install-web.sh`, `packaging/install-web.ps1` |

## Arriving in v2.0.0 (approved 2026-12-26)

| Path | Platform | Issue |
| --- | --- | --- |
| Desktop console (Tauri v2, tray, auto-key), primary local console | Windows, macOS, Linux | #1 (D1), #9 (D9) |
| Browser-served console, PWA and Python tray removed from main | - | #2 (D2), breaking; landed in main, last shipped in v1.0.2 |

## Arriving in v2.1.0

- Built-in self-hosted reverse tunnel (`tunnel serve` on your VPS +
  `tunnel connect` from the gateway), no mandatory third party. Issue #13 (T1).
  Implementation and usage are in [Built-in reverse tunnel](tunnel.md); the
  Linux Checks job runs `tests/tunnel.py` against real TLS processes. The
  one-command relay installer is `packaging/install-relay.sh`, and the
  non-developer walkthrough is in [Connect a hosted AI web app](connect-ai-web.md).

## Platform notes

- Current release: v1.0.2 publishes binaries for Linux x86-64 (offline
  bundle), Linux ARM64, macOS Apple Silicon, macOS Intel and Windows x86-64,
  with `AnywhereMCP-1.0.2-SHA256SUMS.txt`, plus the npm wrapper
  `anywheremcp@1.0.2`. Build from source when you need a custom build.
- State directory: on Unix, `init` creates it as 0700 and writes
  `config.toml` and `admin.key` as 0600; startup tightens the directory and
  those files plus `service.env`. On Windows protect
  `%USERPROFILE%\.anywheremcp` with NTFS ACLs (hardening helper is P0 backlog).
- Headless/VPS administration after v2.0.0: use the CLI where it covers the
  task or call the loopback owner API directly; phone approvals via
  Telegram/WhatsApp/webhook/ntfy unchanged. The gateway serves no browser
  console, PWA or tray; the owner console is the desktop app.
- Current paths are verified by the Checks matrix, the install smoke job,
  the dedicated tests (`tests/service.py`, `tests/console.py`,
  `tests/desktop_ui.py`) or a linked run; prepared and planned rows are
  labelled and prove themselves through their linked gates (D5, D9).
