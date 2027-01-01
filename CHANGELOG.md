# Changelog

## Unreleased

- Cache Quick Tunnel provider availability for 30 seconds instead of scanning
  `PATH` on every state poll.
- Make OAuth metadata and challenges path-aware for unique `/mcp/{id}`
  endpoints: expose `/.well-known/oauth-protected-resource/mcp/{id}`, accept
  the matching resource audience, and allow the metadata path through Quick
  Tunnel, reverse relay, and endpoint checks.
- Clean stale Quick Tunnel hostnames and persisted host state when the helper
  exits with an error, and pass the already verified MCP agent through the
  request extension so tools/list and tools/call avoid hashing and querying the
  token again at dispatch.
- Add the additive **Check for updates** owner operation and Settings button
  that compares semantic versions against public GitHub releases, shows whether
  a newer release exists with a copyable release link, and displays a small
  update banner on other console pages when one is found. The console also
  checks silently on open at most once per day and caches the result locally;
  nothing is downloaded or installed automatically.
- Simplify Connections with two tabs: **Connect AI web** for the main setup and
  active connections, and **Advanced network** for the local endpoint,
  Built-in reverse tunnel and manual tunnel setup. Shorten provider copy, add
  provider-specific badges, and state clearly that Cloudflare Quick Tunnel uses
  no account while Tailscale requires one.
- Make the disabled own-relay provider selectable so the console explains the
  setup requirement and opens the Built-in reverse tunnel installer section, and
  keep the saved relay pairing when Revoke access disconnects it instead of
  deleting the credentials.
- Add unique per-connection MCP paths `/mcp/{id}` for active connections while
  keeping legacy `/mcp` compatible. The MCP guard binds a connection path to its
  own token, active connection cards show and copy the unique endpoint, the
  Quick Tunnel panel and endpoint check use it, and the built-in reverse tunnel
  forwards it.
- Add the **Built-in reverse tunnel (own relay)** option to the Connect AI web
  Tunnel provider selector once configured, so activating AI web access can use
  the stable own-relay endpoint instead of only third-party Quick Tunnels.
- Add the additive `connection_update` owner operation and an **Edit** button
  on active connections to change name, access mode, lease and tool/job scope
  without changing the token; pending approvals expire when access or scope
  changes and every edit is audited.
- Add **Version and updates** in Settings with the current version, build
  commit, compiled Unreleased release notes and an honest update-check status.
  Snapshot `release` exposes `{version, commit, notes, update_check}`.
- Clarify the **Built-in reverse tunnel** as the AnywhereMCP-owned relay on your
  own VPS or public computer, with no OpenSSH, Tailscale or Cloudflare needed,
  and keep it under Advanced options alongside the Quick Tunnel provider
  choices.
- Add **Tunnel provider** choices for the automatic Quick Tunnel: Cloudflare
  Quick Tunnel (default), localhost.run over OpenSSH (`nokey@localhost.run`), and
  Pinggy over OpenSSH (`free.pinggy.io`, 60 minute free limit) with an
  automatically generated dedicated SSH key. Snapshot `quick_tunnel.providers`
  reports availability (`ssh` and `ssh-keygen`); `quick_tunnel {action, provider}`
  accepts the selected provider, validates provider-specific hostname suffixes,
  replaces the old hostname when switching, and revoke cleanup removes the
  dedicated SSH key and known-hosts files.
- Resolve Cloudflare Quick Tunnel hostnames through Cloudflare DNS over HTTPS
  during **Test public endpoint** so local resolvers that block or lag behind
  `trycloudflare.com` no longer cause false failures, and include the root error
  cause in failed endpoint check messages.
- Simplify **Connect AI web** to one-click automatic Quick Tunnel: the panel
  creates a persistent read-only `AI web` token (no lease until revoked),
  downloads a pinned checksum-verified `cloudflared` helper on first use,
  starts the tunnel, registers only validated `*.trycloudflare.com` hosts and
  shows the URL plus Authorization header. Add **Turn public access off** to
  stop the helper while keeping the token, **Rotate token** to issue a fresh
  copy without changing the URL, **Revoke access** to clean the helper, host,
  OAuth and token, and an **Only one active AI connection at a time** switch
  backed by the existing concurrency limits. Add the additive `quick_tunnel`
  owner operation and snapshot state with a persisted provider field for a
  future managed AnywhereMCP relay. Manual VPS relay and OAuth stay under
  Advanced options. Tests cover parser safety, fake-helper lifecycle,
  restart auto-start, hostname replacement, kill switch and Playwright wizard.
- Align the root crate version with the desktop preview at `2.0.0-beta.1`.
  The release tag stays gated on signed desktop artifacts, D10 sign-off and
  the T1 independent review; `v1.0.2` remains the live maintenance release.
- Add guided OAuth setup to **Connect AI web**: the panel now collects issuer,
  introspection, client and subject fields and saves the eight `AMCP_OAUTH_*`
  settings to private `service.env` through the additive `oauth_config` owner
  operation. The validated OAuth resource server is applied to the running
  gateway immediately without a restart, the state snapshot exposes only
  non-secret OAuth status, and **Disconnect access** clears the mapping for the
  active hostname. Integration and Playwright tests cover private storage,
  metadata discovery, invalid fields and cleanup.
- Add the guided **Connect AI web** panel at the top of Connections: it creates
  a 60-minute read-only connection for `list_files` and `read_file`, offers a
  one-command relay installer for a VPS or public computer, a clearly labelled
  temporary Cloudflare Quick Tunnel path, and an existing HTTPS URL path. It
  shows the public MCP URL and `Authorization` header with copy buttons, and
  its **Test public endpoint** action calls the additive `endpoint_check`
  owner operation to verify unauthenticated 401, the token's `tools/list`
  call, the `/api/state` 404 boundary and optional OAuth discovery paths.
  `tunnel_connect` now also accepts the strict `{invite}` payload for this
  panel. Add `packaging/install-relay.sh` to install or download the binary,
  request a Let's Encrypt certificate with Certbot, write a hardened systemd
  unit, keep the one-time invite in runtime memory until printed, and remove
  the service cleanly. Add `docs/connect-ai-web.md` and the Indonesian guide,
  README and Help guide links. Add the public endpoint check, panel tests and
  shell syntax checks to CI.
- Harden console job saving and desktop credential handling: `job_save` stores
  the canonical program path outside the workspace and refuses to append when
  an existing `jobs.toml` entry is invalid; the desktop verifies a fresh
  HMAC-SHA256 listener proof through the additive local
  `GET /api/identity?challenge=...` endpoint before sending the owner key and
  reads `config.toml` and `admin.key` with bounded I/O and opened-handle
  metadata checks. The macOS hardware snapshot calls `/usr/sbin/sysctl`
  directly instead of resolving `sysctl` through `PATH`.
- Replace the unpinned `curl https://ollama.com/install.sh | sh` step in the
  opt-in Live channels workflow with a pinned `ollama/ollama:0.40.26` service
  container digest and `docker exec ... ollama pull`, so no remote installer
  runs in the secret-bearing job.
- Support Docker jobs on Windows through Docker's named pipe: `socket` now
  defaults to `//./pipe/docker_engine` on Windows, accepts named-pipe paths
  and `npipe://` hosts, and passes `--host=npipe:////./pipe/NAME` to the Docker
  CLI. Unix keeps `/var/run/docker.sock` and absolute `unix://` paths;
  relative Unix paths and malformed or non-pipe Windows values are rejected.
- Add the strict `anywheremcp://tunnel?server=...&host=...&code=...` pairing
  invite for the built-in reverse tunnel: `tunnel serve` prints a one-time
  invite beside the pairing code and `tunnel connect --invite <uri>` validates
  it locally and uses the existing `tunnel_connect` operation. The invite is
  never written to state, snapshots or logs and its `Debug` output redacts the
  code. QR rendering is intentionally not shipped because the desktop app has
  no camera scanner or deep-link consumer; see `docs/tunnel-qr.md`.
- Save jobs from the console: **Job setup helper** under Workflows now validates
  the job ID, absolute program path outside the workspace, arguments, job type
  and timeout, then appends one new entry to `jobs.toml` with a private atomic
  write and an owner audit event through the additive `job_save` owner
  operation. The panel shows the restart step, including Quit from the tray and
  reopen on desktop, and never overwrites existing jobs. Existing entries and
  comments stay intact.
- Redesign the desktop console in the **Daylight** direction chosen by the
  owner: navy rail, pale canvas, white sheets, one cobalt primary action and a
  matching navy dark theme. Overview now leads with a four-part facts strip for
  the MCP endpoint, gateway status, connections and new-token access, followed
  by one review sheet with evidence, actions and a context column, then
  hairline rows for other requests and recent runs. Typography, controls,
  ledgers and settings inherit the same tokens across English and Indonesian.
- Surface a detected-device summary in the Models guide using the local
  hardware snapshot: RAM, CPU threads, GPU check and a suggested model tier,
  with the matching tier highlighted. The hardware summary stays on the host.
- Document the additive `hardware {total_memory_mb, cpus}` snapshot field and
  `job_save` owner operation in `docs/OWNER-API.md`; refresh the agent install
  guide for the v2 gateway and label earlier Night Watch/v1.0.0 console
  captures in the docs.
- Add a collapsible **Job setup helper** under Workflows that builds and copies
  a `jobs.toml` snippet for a fixed command with validation and a preview. The
  later save flow above adds the validated append through `job_save`; neither
  path runs anything. Add `docs/usability-test-kit.md`
  with a 30 minute moderation plan, tasks, observation sheet and analysis notes.
- Add `friendlyError` mappings so common gateway, token, policy, pairing and
  model-server failures reach the console as plain sentences with a next action
  in English and Indonesian; unknown errors keep the raw message. Add printable
  `docs/quick-card.md` and `docs/quick-card.id.md` and link them from both
  READMEs.
- Add a saved language preference under Settings and complete the Indonesian
  console pass across navigation, header status, Overview, Connections,
  Approvals, Policies, Settings, Models, Chat, Memory, Workflows, Activity,
  approval channels, tunnel panels, connectors, virtual desktop, concurrency
  and the Help guide. English remains the fallback when the browser language
  is not Indonesian.
- Enable TCP_NODELAY on accepted tunnel relay sockets and the gateway's
  loopback HTTP client used to forward tunnel requests. The first loopback
  tunnel evaluation measured 43 to 83 ms p50 overhead, consistent with Nagle
  and delayed-ACK stalls; after the fix the rerun measured 0.18 to 0.98 ms.
  Both raw runs are published under `docs/evaluation/` and compared in
  `docs/EVALUATION.md#tunnel-overhead`.
- Add tunnel evaluation and review preparation for T1: `tests/tunnel_evaluation.py`
  measures direct loopback MCP calls against the public HTTPS route through the
  local TLS WebSocket relay; `.github/workflows/tunnel-evaluation.yml` publishes
  raw JSON. Add `docs/tunnel-security-review.md` as a preparation package for
  the separate security review, explicitly not a sign-off.
- Add **Test connection** to the one-time token panel and the additive
  `connection_test` owner operation. It validates the token, pause state, scope
  and tool rules without returning the token or creating an approval request,
  and is included in the desktop owner-operation allowlist.
- Lead approval, policy and activity rows with plain task labels such as
  **Read a file**, **Change a file** and **Run a job**, while keeping the raw
  MCP tool name beside them in monospace.
- Keep npm wrapper smoke aligned with the source version: the `npm-smoke` job
  syncs `npm/package.json` to `Cargo.toml` before installing, matching the
  publish workflow. This fixes the v1.0.2 wrapper mismatch on main where the
  staged release still builds v1.0.1 assets.
- Add a model guide for different devices: `docs/models.md` and the Models
  console now compare embedding and chat models with dimensions, parameter
  counts, working RAM, VRAM guidance, use cases and suggested tiers from 8 GB
  laptops to 64 GB or 24 GB VRAM machines. The measured i3-7020U / 7.9 GB
  laptop gets a concrete starting choice.
- Add a non-developer usability pass: a sidebar **Help & guide** with a
  three-step walkthrough, glossary and common questions; a first-run **Start
  here** panel on Overview; the MCP address next to the one-time connection
  token; plain-language hints for Policies, Memory search modes and Workflows;
  and updated sign-in copy. Add `docs/getting-started.md` and
  `docs/getting-started.id.md`, the source and copy review in
  `docs/USABILITY-AUDIT.md`, links from both READMEs, and fix the stale
  `v1.0.0` browser-console copy in `docs/index.html` and `desktop/README.md`.
- Maintenance release v1.0.2 published on 2026-12-30 from the 1.0.x line with
  #14, #15 and #16 backported and all five platform assets plus npm
  `anywheremcp@1.0.2`. The browser console stays in 1.0.2; the breaking desktop
  work below remains on main.
- Add the built-in self-hosted reverse tunnel foundation for v2.1.0 (#13):
  `anywheremcp tunnel serve` runs a TLS WebSocket relay on your VPS and
  `anywheremcp tunnel connect` pairs the gateway with a one-time code, stores
  the credential privately, reconnects automatically and forwards only MCP
  paths. Add `reverse_tunnel` to the owner snapshot and `tunnel_connect` and
  `tunnel_disconnect` owner operations. See `docs/tunnel.md` and
  `tests/tunnel.py`.
- Add built-in tunnel pairing to the desktop console: Connections shows the
  reverse tunnel state and endpoint, accepts server URL, hostname and one-time
  code, and offers Reconnect, Disconnect and Forget.
- Add console channel setup: `channel_config` writes known Telegram, WhatsApp,
  webhook or ntfy variables to the private `service.env` without returning
  secrets to the console, and the Approvals Channels tab now has inline forms
  plus a clear action instead of requiring the CLI. Restart the gateway to
  apply saved credentials. Add `channel_test` and a **Send test notification**
  button for enabled channels. Add the phone approval quickstart, FAQ and the
  raw 25-check Windows live trial in
  `docs/evaluation/2026-12-29-live-windows.md`.
- Harden gateway state I/O and HTTP boundaries (#14): `config.toml`,
  `admin.key`, `service.env`, `jobs.toml` and `desktop.toml` now use pinned
  capability-based reads and atomic 0600 writes that reject symlinks, inode
  swaps and loose credential modes; secrets reject newlines and NUL bytes;
  duplicate `Host`, `Origin`, `Authorization` and signature headers fail
  closed; MCP and owner API auth/host/origin/rate guards run before JSON body
  parsing.
- Enforce single-entry checksum verification in all three online installers
  (#15): shell, PowerShell and npm refuse missing, malformed or duplicate
  manifest entries, and `install-smoke` now runs on macOS too.
- Unify console domain types and approval helpers (#16): approval cards show
  the real job name and UTF-8 byte count, channel delivery labels no longer
  mislabel webhook/ntfy, interrupted runs show correctly, and memory search
  falls back when `mode` is explicitly null.
- Add the `desktop-evaluation` job and `desktop/evaluate.py`: three Xvfb trials
  of Tauri window startup and process-tree idle RSS, with raw JSON published in
  `docs/evaluation/2026-12-29-5072c89/desktop.json` and summarized in
  `docs/EVALUATION.md`.
- Breaking: the gateway no longer serves the browser console or PWA assets.
  The owner listener keeps only `/api/*`; `/`, `/index.html`, `/app.js`,
  `/app.css`, `/manifest.webmanifest`, `/sw.js` and old icons return 404.
  The PWA manifest, service worker and Python XEmbed tray are removed. The
  Svelte console ships in the Tauri desktop app, `--no-dashboard` remains a
  no-op alias, and browser UI tests now use the test-only `tests/ui_host.py`
  static host plus `/api` proxy.
- Refresh the AnywhereMCP mark to Blue Current Portal Depth: a deep navy tile,
  cobalt outer gate, ice inner gate and neon lime token. The new mark replaces
  the web console brand, favicons, app icons, desktop icons and README logo.
- Port the Night Watch page layouts into the Svelte console: Connections with a
  right-hand Add connection sheet and one-time token reveal, Approvals with
  separate Queue and Channels tabs, Policies with Rules and Concurrency tabs
  and three-way tool rules, Settings with desktop truth, saved Light/Dark/System
  theme, connectors and virtual desktop, Workflows with workflow and
  registered job ledgers, and Memory and Activity ledger rows for notes, runs,
  checkpoints and events.
- Move approval channel setup under the Approvals Channels tab and move
  connectors and the virtual desktop under Settings.
- Align the npm wrapper version with the 1.0.1 binary so the wrapper smoke job
  finds the staged release checksum manifest, and read the expected version in
  the upgrade test from `Cargo.toml`.
- Harden the Tauri desktop shell for the security review: explicit owner
  operation and tray action allowlists, app-origin navigation guard with all new
  windows denied, stricter CSP, Unix checks for private regular-file
  `admin.key` ownership, a single-instance lock in the state directory, and
  gateway spawn restrictions that reject binaries inside the workspace. The
  desktop workflow runs Rust tests for the operation and tray allowlists,
  navigation guard and single-instance lock on all three OSes. The smoke script
  checks loose and symlinked keys plus key-free status JSON, and the Linux and
  Windows jobs open the real window, with Xvfb startup time and idle RSS
  reporting on Linux.

## 1.0.1 - 2026-12-28

- Console refreshed with the approved Night Watch look: dark pine surfaces with
  a light theme, orange primary actions, mint approved/live status, amber
  pending status, Geist Mono for data, and an Overview built around the
  decision queue. The theme follows the system setting by default.
- README and README.id.md now use the Night Watch logo, rounded badge row,
  feature and limits tables, a decision-flow SVG, and captures of the refreshed
  console.
- Windows jobs now run inside a Job Object, so their grandchildren are killed
  on timeout and emergency stop just like the Unix process group.
- `write_file` re-checks the expected revision from a fresh handle immediately
  before rename. Concurrent writers outside the gateway remain a documented
  race until OS-level workspace locking lands.
- Failed authentication, forbidden hosts, rate-limit refusals and rejected
  webhook signatures now appear in the activity log. Activity keeps the latest
  1000 events and shared memory stops at 10000 notes instead of growing without
  bound.
- Schema upgrades now use ordered migrations tracked by `PRAGMA
  user_version`, and the gateway waits up to 5 seconds when another process
  holds the database. Databases from newer builds are refused instead of being
  modified; downgrade is unsupported.
- Added `anywheremcp secret set NAME`: a hidden prompt stores the value in the
  private `service.env` file (mode 0600 on Unix). The daemon applies that file
  at startup, so foreground and Windows runs read it too.
- The console sign-in and the README explain where the owner key comes from,
  including the `admin.key` file alternative to the CLI command.
- Rewrote `README.md` for the current release and added an Indonesian
  translation in `README.id.md`. Both link to the audit, competitor analysis,
  evaluation and deployment docs, and document only install paths that work
  today: the Linux x86-64 release installer and source builds.
- On Unix, `init` writes the state directory as 0700 and `config.toml` and
  `admin.key` as 0600. Startup tightens those modes and `service.env` on
  existing state directories created by older builds.
- The one-line installers resolve the latest release from the GitHub release
  redirect instead of the rate-limited API and fall back to the API only if
  that fails. The install smoke job sets `AMCP_VERSION` so it does not depend
  on GitHub availability.

## 1.0.0

- Added a persistent emergency lock to the console and CLI. Recovery leaves
  access paused and requires new agent credentials.
- Added a dedicated OAuth resource route, signed approval webhooks, ntfy
  notifications and opt-in private chat commands.
- Added read-only Git history, SQLite view and GitHub metadata connectors.
  Owners can disable each source and replace encrypted GitHub credentials.
- Added a supervised Xvfb application, manual takeover and PNG downloads.
  The local console has an installable manifest and optional tray shortcut.
- Added an offline walkthrough, deployment guides and a Supervisor example.
- Upgrade from a development build with a full state backup. The gateway
  migrates channel storage, disables changed channel bindings and adds a
  denied desktop rule. Existing tokens and notes remain in place.

## 1.0.0-dev.3

- Added semantic and hybrid search, configurable retention, JSON export and
  separate model selection for chat and embeddings.
- Connected multi-turn chat to shared notes and optional tool proposals.
  Every submitted tool call uses an agent token.
- Redesigned the console. Added HTTPS hostname registration, token scopes,
  file comparisons, opt-in recovery and run history.
- Added a single-agent mode, configurable idle holds and parallel tool limits
  shared across local clients, chat and multiple registered tunnel hostnames.
- Added local workflows, scheduled runs, Docker jobs and executable examples
  for MCP, Git worktrees, SQLite views and browser journeys.
- Updated the bundled SQLite dependency to address RUSTSEC-2026-0459.
  Back up the state directory before opening it with this build.

## 1.0.0-dev.2

- Added opt-in Telegram and WhatsApp Business approval buttons for selected
  reads. Writes and jobs that require approval still need local review.
- Added per-channel delivery state to Approvals and channel controls to the CLI.
- Rejected malformed requests before notification and limited outstanding
  approvals to eight per token, 32 across the gateway.

## 1.0.0-dev.1

- Introduced a single-workspace gateway with Streamable HTTP, a local stdio
  bridge, a web console and a CLI.
- Added token lifetimes, tool permissions, one-time approvals, Git summaries,
  text file operations, SQLite notes, handoffs and owner-defined jobs.
