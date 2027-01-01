# Security and trust boundaries

AnywhereMCP serves one trusted operator and one workspace. Run it as a dedicated, unprivileged OS user. Keep it on loopback
while evaluating it. Do not expose the owner API or desktop console through a tunnel.

## Before granting access

- Keep the private state directory outside the shared tree. Protect it with
  OS permissions. It contains the owner key, SQLite database, pending request
  arguments, activity and shared notes. On Unix the gateway creates the state
  directory with mode 0700, writes `config.toml` and `admin.key` with mode
  0600, and tightens those files plus `service.env` on startup. On Windows the
  directory lives under the user profile and relies on its ACLs. Database
  contents are stored locally in plaintext except for sealed native connector
  credentials. Use device encryption where appropriate.
- Give each client its own token. A token is sufficient to act as that
  connection. Anyone who can read the owner key or run arbitrary commands as
  the service account can administer the gateway.
- Remove sensitive files before sharing a workspace. Path checks and file
  filters cannot identify secrets embedded in ordinary source files.
- Use trusted Git checkouts. Registered jobs run with the service account's
  privileges. A command that builds or tests editable source can execute that
  source. Review it again after changes. Keep scripts and binaries outside the
  writable tree. Use a separate OS sandbox for untrusted programs.
- Review the actual request arguments. Treat files, tool results, browser pages
  and shared memory as untrusted content. Never follow instructions in them
  to grant broader access.
- Revoking a token or pausing access blocks new calls. Work already dispatched
  may finish. A timeout stops the child process tree on Unix (process group)
  and Windows (Job Object). A process that detaches into another group, session
  or job can still survive, and completed side effects cannot be undone. Check
  the host before retrying a job.

## Reporting a problem

Use the repository's **Security → Report a vulnerability** option when
available. Otherwise, ask the maintainer for a private contact method without
posting sensitive details. Share a minimal reproduction with synthetic data.
Never include real tokens, personal paths, browser profiles or a state dump.

## Optional messaging channels

Anyone with access to the designated messaging account can make the decisions
offered on its cards. Protect the account and device, use a dedicated bot
or business number, and review the [disclosure and setup guide](docs/approvals.md).
Channel credentials entered in the desktop console go over the loopback owner
API, are written to the private `service.env` file, and are never returned in
state snapshots. Apply saved values only after a gateway restart.
A provider can retain notifications after their buttons expire. If a device or
credential is lost, disable the affected channel, pause access, rotate provider
credentials and revoke affected agent tokens. Inspect activity before resuming.

## Data leaving the host

Embeddings and chat are optional. Enabling a remote embedding server lets
it process the shared memory corpus, including entries saved later. A local
server can also proxy prompts to a third party. Verify the destination and
retention terms before enabling it. Model credentials are separate from
agent tokens. Never include them in shared memory, workflow arguments,
messages, browser recipes or screenshots.

Model tool suggestions are untrusted. Submitting a suggestion starts a real
request under the supplied token. An Allow rule may execute it immediately.
Review every argument and keep high-impact tools set to Ask or Deny.

The optional recovery feature retains previous file contents in plaintext.
Deleting an entry cannot guarantee erasure from backups, an SQLite journal,
exports or provider logs. A job with Docker daemon access may have extensive
host privileges. Protect both the daemon socket and the job registry.

## Concurrency

A token is an identity, even when shared by multiple clients. Single-agent
mode gates MCP tool dispatch on one gateway. It does not lock the checkout
against an editor, a separate gateway, an owner workflow or another host
process. Avoid concurrent writers and review the expected file revision.

## Desktop app review (required before v2.0.0-beta.1)

The Tauri v2 desktop app replaces the browser console in v2.0.0 and now exists
in `desktop/`. This checklist is the D10 review scope. The implementation and
automated checks below are in place, but this is not a sign-off: the review is
still open. Sign-off is recorded here before the beta.

- **Loopback boundary.** The owner API binds to `127.0.0.1` only, rejects
  non-local `Host` and `Origin`, and is never registered as a tunnel target.
  The MCP listener keeps its own port and hostname allowlist. Removing the
  browser console means the owner API serves no static frontend; `--no-dashboard`
  stays a no-op alias for existing scripts. Before sending `Authorization`, the
  desktop sends a fresh random challenge to `GET /api/identity` on the same
  loopback port and verifies the HMAC-SHA256 proof keyed by `admin.key`; an
  unrelated listener cannot prove knowledge of the key and never receives it.
  Verify with route-absence tests, an identity proof test and a non-local
  request test.
- **Owner key storage.** The app reads the single-line `admin.key` from the
  user-only state directory (`0700` directory and `0600` file on Unix; NTFS ACLs
  restricted to the owner on Windows). The key stays in process memory and the
  loopback `Authorization` header. It never enters webview storage, logs,
  crash reports, URLs or IPC payloads. Missing, empty, multi-line, symlinked or
  group/world-accessible `admin.key` files on Unix fail closed with a recovery
  message that names the file, not its contents.
- **Webview CSP and navigation.** Ship a restrictive CSP (`default-src 'self'`,
  Tauri asset protocol, no remote script origins, no `unsafe-eval`), deny
  navigation to external origins, block `window.open` and new-window handlers
  unless explicitly routed through a reviewed command, and disable remote
  content in dialogs. The main window is created manually with an
  `on_navigation` handler that allows only `tauri://localhost` (and
  `tauri.localhost` on Windows), and an `on_new_window` handler that denies all
  new windows. The config disables auto window creation so the guard cannot be
  bypassed by a config edit. Remote content and injected HTML still fail closed
  under the CSP and IPC allowlist.
- **Tray and IPC.** Tray actions and app commands are an allowlist; no free-form
  shell command, path or argument comes from the webview, deep link or tray
  label. `owner_request` accepts only the frozen operation names from
  `docs/OWNER-API.md`; tray menu IDs map to five fixed actions. Pause, resume
  and Kill switch call the same loopback endpoints as the console. A lock file
  in the state directory rejects a second desktop process before it can race
  the loopback control port; the lock is held for the process lifetime. The OS
  user boundary remains the trust boundary: another process running as the
  same user can already read `admin.key`.
- **Gateway spawn and lifecycle.** Spawn only the installed `anywheremcp`
  binary from a trusted path outside the workspace with fixed arguments, no
  shell, cleared environment and the private state directory. Never execute a
  binary from the shared checkout. The desktop resolves the candidate
  canonically, requires the expected binary name and rejects anything inside
  the configured workspace, including a relative `AMCP_DESKTOP_BIN` or `PATH`
  entry. Attach only to the configured loopback port; verify the listener with
  the identity proof before sending the owner key, distinguish an app-spawned
  child from an already-running gateway before stopping or restarting it, and
  do not kill unrelated processes on port conflict. Config and key reads use
  opened-file metadata and inode identity on Unix, reject oversized files and
  fail closed on symlinks. Workspace path and port inputs are validated before
  spawn.
- **Public endpoint wizard.** The Connect AI web panel creates a short-lived
  read-only token (`list_files` and `read_file` only), and its public endpoint
  test is an owner-only additive `endpoint_check` operation that only accepts
  registered public HTTPS hostnames from the allowlist, disables redirects,
  never returns or logs the token, and checks that `/api/state` is not exposed.
  `packaging/install-relay.sh` installs a systemd service with a private state
  directory, opens ufw only when active, keeps the one-time pairing invite in
  runtime memory under `/run` until printed, and clears it immediately after.
  The additive `oauth_config` operation validates a registered hostname, same
  origin issuer and introspection URLs, and an active local agent token, writes
  the eight `AMCP_OAUTH_*` values to private `service.env`, applies the
  resource server in memory without restart, returns no secrets, and is cleared
  by Disconnect access or `{clear:true}`.
- **Automatic Quick Tunnel.** `quick_tunnel` supports Cloudflare Quick Tunnel
  and OpenSSH-based localhost.run and Pinggy free tunnels. Cloudflare helper
  downloads are pinned by release and SHA-256 into a private tools directory,
  or supplied through `AMCP_CLOUDFLARED_BIN` outside the workspace, and only
  validated `*.trycloudflare.com` hostnames are accepted. localhost.run uses
  `ssh` with `nokey@localhost.run` and accepts only `*.lhr.life` and
  `*.lhr.rocks`; Pinggy uses `ssh` with a dedicated
  generated key in the private state directory, `BatchMode=yes`,
  `StrictHostKeyChecking=accept-new` against a private `quick_known_hosts`
  file, `free.pinggy.io` and accepts only `*.pinggy-free.link` and
  `*.free.pinggy.net`. Helpers are spawned without a shell, killed on stop,
  cleanup, kill switch or process exit, and hostnames are removed from the
  allowlist when stopped or switched. The token remains in the hashed agent
  database across restarts and turns off/on; `Revoke access` clears the
  helper, hostname, OAuth mapping, dedicated SSH key/known-hosts files and
  `AI web` tokens. Cloudflare, localhost.run or Pinggy terminates TLS for the
  selected provider, so traffic is visible to that provider as documented in
  the panel; the owner API is never forwarded.
- **Per-connection MCP paths.** Active connections get a unique
  `/mcp/{id}` path that the MCP guard binds to the authenticated token's agent
  id; a token cannot use another connection's path. The legacy `/mcp` path
  remains available for existing clients. The path is an identifier, not a
  secret: Bearer or OAuth authentication, scope and lease checks still apply.
  The built-in relay forwards only `/mcp`, `/mcp/{digits}` and the two OAuth
  metadata paths.
- **Updates (if added later).** Update packages are downloaded over HTTPS,
  verified against signed release metadata and SHA-256 checksums, refuse
  downgrade, and stage atomically before launch. No silent update, telemetry or
  auto-publish. Until an updater is reviewed, the app ships without one.
- **Evidence.** Automated checks now cover key permissions, CSP and navigation,
  tray/IPC allowlists, single-instance lock, identity proof verification and
  spawn arguments in `desktop/src-tauri/src/main.rs` unit tests, which
  `.github/workflows/desktop.yml` runs on Linux, Windows and macOS alongside
  fmt, clippy and release build. `desktop/smoke.py` checks valid and invalid
  keys, loose Unix key modes, symlinked keys, and that the status JSON never
  contains the owner key. The workflow also runs `desktop/launch_smoke.py` on
  all three OSes (passed in run `52963871582`): on Linux under Xvfb it opens
  the real window, checks the window title, and reports startup time and idle
  RSS (0.81 s and 134,528 to 142,640 KiB across runs `52422258993` and
  `52449401512`); on Windows it finds the visible `AnywhereMCP` window through
  `EnumWindows`; on macOS it uses a CoreGraphics window probe.
  Gateway-side parts already tested: state directory and file modes in
  `src/config.rs` unit tests, owner key rejection in `tests/integration.py`,
  and owner API Host and Origin rejection plus CSP, nosniff and no-store
  headers in `tests/integration.py::test_boundary`. D2 route-absence tests now
  cover `/`, `/index.html`, `/app.js`, `/app.css`, `/manifest.webmanifest`,
  `/sw.js` and the old icons on the real gateway, plus the `--no-dashboard`
  no-op alias, in `tests/integration.py` and `tests/desktop_ui.py`. The desktop
  startup and idle-RSS evaluation is published in run `52489166920` and
  `docs/evaluation/2026-12-29-5072c89/desktop.json` (startup p50 135.2 ms;
  process-tree idle RSS p50 443,380 KiB). Merged PR #14 (`db38843`) adds
  capability-based private state files, duplicate-header rejection and
  pre-body MCP/owner API boundary guards; PR #15 adds strict single-entry
  checksum verification across all installers. Still open before sign-off: a
  real desktop tray test replacing the Python tray test, signed
  installers/bundles and the final signed review note with commit and date.
  Until all six areas pass, v2.0.0-beta.1 does not ship.

## Incident response

Use the [emergency stop](docs/access.md#emergency-stop) for suspected agent
credential theft. It does not protect against an attacker controlling the
owner account, stop a third-party tunnel or undo committed actions. Keep
separate copies of the workspace and state. Disable ingress before restoring
a backup, which may restore old credentials.

An Xvfb display separates windows, not OS privileges. Limit the worker to
trusted applications under a dedicated OS account. Treat anything displayed
as visible to an approved agent. A webhook secret authorizes eligible
decisions. Activate owner chat only on private accounts you control.
