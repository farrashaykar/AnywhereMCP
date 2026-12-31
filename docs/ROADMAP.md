# Roadmap

AnywhereMCP ships v2.0.0 as a desktop-first release, followed by v2.1.0 with a built-in reverse tunnel. This page tracks the order, the current state of each item, and what gates the next step. GitHub issues hold the details (#1 to #13). The short codes D1 to D12 and T1 stay in headings because other docs link to them.

The plan comes from `docs/AUDIT.md` and `docs/COMPETITOR-ANALYSIS.md`. A feature is not added just because a competitor has it. Each item has to fit a single-owner gateway that binds to loopback first and keeps a human in control of risky actions.

Release decision on 2027-01-01: main now carries crate version `2.0.0-beta.1`, matching the desktop app version, as the target preview release. The tag is intentionally not created until D10 sign-off, signed desktop artifacts and the T1 review gate are satisfied; the live maintenance line remains `v1.0.2` / `anywheremcp@1.0.2` on the release branch.

Update 2027-01-01: **Connect AI web** now defaults to one-click automatic Quick Tunnel with a persistent read-only token, on/off toggle, one-active-connection limit toggle, rotate and revoke cleanup; manual VPS relay and OAuth stay under Advanced options. The provider selector offers Cloudflare Quick Tunnel, localhost.run over OpenSSH, and Pinggy over OpenSSH (free 60 minute limit), and the `quick_tunnel` owner operation and snapshot state persist the provider field so a managed AnywhereMCP relay can be added later without changing the schema.

Status on 2026-12-31: D2, D3, D4, D5, D7, D11 and D12 are done. P0.1 to P0.6 are done. A non-developer usability pass added the in-app Help guide, the first-run Overview panel, bilingual getting-started guides, the printable quick cards and `docs/USABILITY-AUDIT.md` with the remaining suggestions. The console now uses the Daylight direction, the Models guide shows the host's detected hardware and suggested tier, the Connections page has a one-click **Connect AI web** panel with automatic Quick Tunnel, on/off and revoke cleanup, a public endpoint check and a manual relay installer under Advanced options (`docs/connect-ai-web.md`), and the Workflows helper can validate and save a job through the additive `job_save` owner operation. Maintenance release `v1.0.2` is live with all five platform assets and backports #14, #15 and #16 to the 1.0.x browser-console line; `anywheremcp@1.0.2` is live on npm and published to the MCP Registry. The v2.0 desktop work remains on main. D6 has the EN and ID rewrite, live npm badge and release paths; its final desktop path and pass wait for D1. D1, D6, D8, D9 and D10 remain open.

## v2.0.0: Desktop-first

Decisions taken on 2026-12-26:

- A Tauri v2 desktop app replaces the browser-served console. Removing the browser console is deliberate and breaking, so the release is 2.0.0. Previews ship as v2.0.0-beta.1.
- The desktop app reads `admin.key` from the user-only state dir and opens already signed in. Owner API auth does not change, and the owner API never leaves loopback.
- The CLI gets a guided first run, one-line installers and an npm installer wrapper. Existing commands stay.
- The README is rewritten in English and Indonesian. Badges only point to services that are actually live.
- The measurement suite is called an evaluation, not a benchmark. Weak numbers lead to product fixes, never report edits. The methodology uses percentiles, repeated trials, identical hardware and ground-truth labels where they apply.
- UI and UX are designed in Figma before desktop UI work starts. Assets from the private `konten` repo go through sanitization before anything becomes public.
- Deployment options are audited before anything else is removed. Headless and VPS users keep administering through the CLI, and phone approvals via Telegram or WhatsApp stay the same.

### Milestones

| Step | What lands | Gate |
| --- | --- | --- |
| M0 | Scope lock: this file, `docs/OWNER-API.md`, milestones and issues | approved 2026-12-26 |
| M1 | Deployment matrix, evaluation rename, guided CLI, installers, npm wrapper, competitive evaluation | CI green |
| M2 | Design system, wireframes and Figma review for every console page | designs approved |
| M3 | Tauri app, removal of browser console and Python tray, CI desktop builds, security review | review signed off |
| M4 | README rewrite, CHANGELOG, v2.0.0-beta.1, then v2.0.0 | every claim has test evidence |

### D1: Desktop app (Tauri v2), issue #1

The console runs in a browser and asks for the owner key. The desktop app wraps the existing Svelte console in Tauri v2 with the system webview. It reads `admin.key` from the user-only state dir, adds a tray icon, and attaches to or spawns the gateway, replacing the Python tray. It consumes the frozen owner API contract in `docs/OWNER-API.md` and adds no new operations.

Tests: a unit test for key loading, a 3-OS CI build with launch smoke, and a desktop tray test. Evaluation: app startup time and idle RAM (published in `docs/EVALUATION.md`; the browser console was removed in D2). Done when install, start and sign-in work without typing a key on Windows, macOS and Linux.

Foundation landed on 2026-12-28 in `1df93fd`: `desktop/src-tauri` has the Tauri v2 shell, Rust owner-key loader, `owner_request` bridge, tray menu, gateway attach/spawn and `--desktop-check`; `desktop/README.md` records the boundaries. Desktop run `52305365133` passed fmt, clippy, build and smoke on Linux and Windows; macOS was cancelled while queued and is retrying. The Night Watch console now includes the ported UI. Desktop security hardening adds the frozen owner-operation allowlist, tray action allowlist, app-origin navigation guard with new windows denied, stricter CSP, Unix private regular-file owner-key checks, trusted gateway binary resolution outside the workspace, a single-instance lock in the state directory, and Rust unit tests run on all three OSes. The Linux desktop workflow opens the real window under Xvfb and reports startup time and idle RSS (0.81 s and 134,528 to 142,640 KiB in runs `52422258993` and `52449401512`), and Windows finds the visible `AnywhereMCP` window through `EnumWindows`. Desktop run `52480204836` on `139738b` passed Linux, Windows and macOS with artifacts uploaded, and the desktop evaluation in run `52489166920` published startup and idle-RSS data in `docs/evaluation/2026-12-29-5072c89/desktop.json` (startup p50 135.2 ms, max 525.5 ms; process-tree idle RSS p50 443,380 KiB). Open-window launch smoke now runs on all three OSes (Linux under Xvfb, Windows through `EnumWindows`, macOS through a CoreGraphics window probe) and passed in desktop run `52963871582`. A real desktop tray test and signed bundles remain open.

### D2: Remove the browser console, PWA and Python tray, issue #2

Approved on 2026-12-26. Stop serving `web/dist` over HTTP, remove the PWA manifest and the Python tray, and keep the owner API on loopback for the CLI and the desktop app. `--no-dashboard` stays as a no-op alias so existing scripts keep working. The Svelte UI moves into the desktop frontend rather than being rewritten.

Status on 2026-12-29: landed in main. `src/server.rs` serves only `/api/{op}` on the owner listener; `/`, `/index.html`, `/app.js`, `/app.css`, `/manifest.webmanifest`, `/sw.js` and the old icons return 404. The PWA manifest, service worker and `sdk/examples/tray.py` are removed. Browser UI tests use the test-only `tests/ui_host.py` host and `/api` proxy; `tests/integration.py` covers route absence and the `--no-dashboard` no-op alias, and `tests/desktop_ui.py` covers route absence plus virtual desktop takeover. The gateway binary no longer embeds `web/dist`. CHANGELOG and docs state the removal. This is the breaking half of the 2.0.0 pair with D1.

### D3: Guided CLI, issue #3

`start --init` initializes the current directory on first run. In a terminal it asks for confirmation first; non-interactive runs need the flag. `start` prints the console URL and opens it when a terminal is attached. `--help` groups commands under Setup, Daily, Access and Advanced, and every existing command stays. Tests: help regression and first-run integration test in `tests/integration.py`.

### D4: One-line installers, issue #4

`curl | sh` for Linux and macOS, `irm | iex` for Windows. Both download the release asset, verify SHA256, and install under the user's home. The POSIX script reuses the `install.sh` bundle and its rollback path. Tests: CI smoke on fresh Ubuntu and Windows runners, plus a tampered checksum that must be refused. Release assets come from `.github/workflows/release.yml`.

### D5: npm installer wrapper, issue #5

A small package in `npm/` so `npm i -g anywheremcp` works and the npm badges are real. `postinstall.js` downloads the release asset for the current OS and arch and verifies it against `SHA256SUMS.txt`; `bin.js` runs the binary. Node 18 or newer. Leave out telemetry and runtime dependencies. The publish job runs on tags and needs the `NPM_TOKEN` secret. Tests: CI smoke on Ubuntu, macOS and Windows.

Status on 2026-12-28: published. `anywheremcp@1.0.1` is live on npm (staged publishing briefly created the `0.0.0-stage` placeholder before the version was released) and the npm badges point at it. The `NPM_TOKEN` repository secret is configured with a granular token that has 2FA bypass and read/write access; rotate it before it expires. Manual republishing uses `.github/workflows/publish-npm.yml`; the tag job in `release.yml` publishes on future tags. Release `v1.0.1` carries the matching assets for all five platforms.

### D6: README rewrite in English and Indonesian, issue #6

New structure: badges, what AnywhereMCP is and why (linked to audit, competitor analysis and evaluation evidence), installation one-liners, a 60-second quickstart, how to use the console and CLI, docs links, license, contributing. `README.id.md` carries the Indonesian version and both files get a language switcher. No performance or compatibility claim without a test or doc behind it. Tests: docs link check in CI.

Status on 2026-12-29: `README.md` and `README.id.md` carry the new structure with a language switcher and links checked by `tests/links.mjs`. Installation documents the live `v1.0.1` assets for all five platforms, the `npm i -g anywheremcp` wrapper, the Linux x86-64 one-line installer, and source builds. The READMEs use the Night Watch logo, a flat-square badge row with the live npm badge, feature and limits tables, a decision-flow SVG and fresh Night Watch console captures. The final pass adds the desktop app install path and badge once D1 is live.

### D7: Deployment audit, issue #7 (done in `608574c`)

`docs/DEPLOYMENT.md` lists every deployment path per OS, records the D2 removal of the browser console, PWA and Python tray, and what arrives in v2.0.0 and v2.1.0. Docker is called out as job isolation, not a deployment path.

### D8: UI/UX design pass, issue #8

Runs after the feature scope is locked and before D1 UI work. Audit assets from the private `farrashaykar/konten` repo, sanitize anything that will be public, then produce the design system and wireframes for Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity and Settings. Review in Figma and get approval before implementation.

Direction approved on 2026-12-28: Night Watch (dark pine surfaces, ivory text, orange primary actions, mint approved/live, amber pending, brick danger) with Geist and Geist Mono. `docs/DESIGN.md`, `docs/design/console.html` and `docs/design/shots/` now carry the Night Watch system and 14 screens. The editable Figma file [AnywhereMCP Desktop Console](https://www.figma.com/design/uOsgTxoDulRnYte71utC2k) holds the Direction v2 approval card, `00 Foundations · Night Watch`, and 14 frames on the Screens page. No private asset was copied. The Svelte console carries the Night Watch tokens, font, brand, saved Light/Dark/System theme, and ported layouts for Overview, Connections (including the Add connection sheet), Approvals tabs, Policies tabs, Settings, Workflows, Memory and Activity ledgers. Models and Chat keep their data-driven structure on the same tokens. D8 closes after the owner walkthrough of the final Screens page.

On 2026-12-31 the owner selected the Daylight direction from four redesigned Overview options. `web/` now implements the Daylight light and dark tokens, the four-part gateway facts strip and the split review sheet with evidence, context and actions; `docs/overview.png` shows the updated console. Night Watch remains the earlier design record in `docs/DESIGN.md` and Figma; D8 stays open until the owner walks through the final Screens page.

### D9: CI desktop builds and smoke jobs, issue #9

A Tauri build job on windows, macos and ubuntu with artifact upload; signed installers remain a release gate. Installer and npm wrapper smoke jobs already run in Checks. The existing 5-OS Checks matrix stays as it is. Done when desktop artifacts are downloadable for all three OSes and every smoke job is green.

Initial `.github/workflows/desktop.yml` landed in `1df93fd`: fmt, clippy, release build, headless `--desktop-check` smoke and artifact upload for Linux, Windows and macOS. Status on 2026-12-31: run `52963871582` on `2c4c650` passed fmt, clippy, unit tests, release build, headless smoke, open-window launch smoke on Linux, Windows and macOS, and artifact upload on all three OSes; the five-target Checks matrix and its installer/npm smoke jobs also passed in run `52963871642`. Downloadable artifacts and smoke checks are met; signed artifact upload and the separate release signing gate named in issue #9 remain open.

### D10: Desktop security review, issue #10

Threat model and checklist in `SECURITY.md`: loopback binding, webview CSP and navigation, key storage and permissions, tray IPC, gateway spawn, and an updater if one is added. Must be signed off before v2.0.0-beta.1.

A draft checklist was added to `SECURITY.md` on 2026-12-28. It is explicitly not a sign-off; the desktop app now exists and each item still needs a final review before sign-off. Gateway-side checks landed ahead of the app: on Unix the state directory is 0700 and `config.toml`, `admin.key` and `service.env` are 0600 at init and on startup (`5a331a8`), malformed or missing owner keys fail closed, the owner API rejects non-local Host and Origin with a forbidden audit event, and responses carry CSP, nosniff and no-store headers.

Desktop-side checks now exist in `desktop/src-tauri`: owner API operations are an explicit allowlist, tray menu IDs map to five fixed actions, the main window allows only the app origin and denies all new windows, CSP blocks remote scripts and `unsafe-eval`, Unix rejects symlinked or loose `admin.key` files, and gateway spawn requires `anywheremcp` outside the workspace. `cargo test` runs these unit tests in the 3-OS desktop workflow, `desktop/smoke.py` checks key permissions and key-free status output, and the workflow runs `desktop/launch_smoke.py` on Linux under Xvfb, on Windows through `EnumWindows` and on macOS through a CoreGraphics window probe (passed in run `52963871582`). D2 route-absence tests are done, the desktop startup/idle-RAM evaluation is published in run `52489166920`, and merged PR #14 (`db38843`) adds capability-based private state I/O, duplicate-header rejection and pre-body MCP/owner API guards. Open before sign-off: a real desktop tray test and signed bundles. On 2026-12-31 the desktop added an HMAC-SHA256 listener proof on the additive loopback `GET /api/identity` route before it sends the owner key, bounded state and key reads with opened-handle inode checks on Unix, canonical `job_save` paths with full existing-job validation, a direct `/usr/sbin/sysctl` hardware call on macOS, and a pinned Ollama container digest in the opt-in Live channels workflow instead of an unpinned remote installer. Independent sign-off is still open.

### D11: Competitive evaluation, issue #11 (done in `6030d1c`)

The competitive job runs Docker MCP Gateway, Bifrost and Obot against one HTTP upstream container. Bifrost is pinned to `maximhq/bifrost:v2.9.2`, finished three trials and is measured; `docs/EVALUATION.md` records the latest numbers and how far Bifrost results vary between runner dispatches. Docker MCP Gateway connects and answers tool calls but the concurrent tools/list step times out, and Obot needs IdP setup plus vMCP and server registration. `docs/EVALUATION.md` lists the numbers, the blocked reasons and the procedures, and the raw JSON sits in `docs/evaluation/`.

### D12: Evaluation terminology and methodology, issue #12 (done in `0928b9c`)

`tests/bench.py` became `tests/evaluation.py`, the workflow and job names follow, and `docs/EVALUATION.md` publishes the methodology. Raw output schemas stay stable and old artifact names are documented in the naming history of that file.

## v2.1.0: Self-hosted reverse tunnel

### T1: Built-in reverse tunnel, issue #13

Today remote access needs Tailscale, Cloudflare Tunnel or an operator proxy. v2.1.0 adds `anywheremcp tunnel serve` on the user's own VPS and `anywheremcp tunnel connect` from the gateway. The gateway makes an outbound connection, crosses NAT, reconnects automatically and registers the route. One command generates a one-time pairing token and a strict `anywheremcp://tunnel` invite; the operator enters the fields in the desktop app or uses `tunnel connect --invite`. QR rendering was deferred by design because the desktop app has no scanner or deep-link consumer ([tunnel pairing QR design note](tunnel-qr.md)). The protocol is minimal WebSocket over TLS on the existing tokio stack, with no heavy new dependency.

Only the MCP listener is tunneled. The owner API stays on loopback. Agent Bearer auth, the hostname allowlist and TLS stay in place; pairing token replay protection, audit events and a kill switch cut are added. Third-party tunnels remain optional. The item gets its own security review, a two-process NAT simulation test, reconnect and kill-switch tests, and a tunnel overhead evaluation against a direct connection.

Status on 2026-12-31: the tunnel foundation landed in `src/tunnel/`, `docs/tunnel.md` and `tests/tunnel.py`: `anywheremcp tunnel serve` runs the TLS WebSocket relay, `tunnel connect` pairs with a one-time code and stores `tunnel.toml` privately, reconnects with backoff, registers the hostname and forwards only MCP paths; the owner snapshot exposes `reverse_tunnel`, `tunnel_connect` and `tunnel_disconnect` are additive owner operations, pairing replay is refused, and kill switch cuts the connection. `tests/tunnel.py` passes in Checks run `52578078454` (Linux verify on `dfc4a89`) alongside 41 Rust unit tests. The desktop console can now enter the server URL, hostname and pairing code under Connections, show tunnel state and reconnect, disconnect or forget from the same panel. `tests/tunnel_evaluation.py` and `.github/workflows/tunnel-evaluation.yml` now publish loopback overhead against a direct connection in `docs/EVALUATION.md#tunnel-overhead`; the first run found 43 to 83 ms of Nagle/delayed-ACK overhead, `4b2de30` enabled `TCP_NODELAY` on the relay accepted socket and gateway loopback HTTP client, and the rerun measured 0.18 to 0.98 ms overhead. `docs/tunnel-security-review.md` is the preparation package for the separate review, explicitly not a sign-off. QR rendering was closed by design instead of shipped: `tunnel serve` prints a strict `anywheremcp://tunnel` pairing invite and `tunnel connect --invite` validates and uses it through the existing owner operation, with Rust tests for the payload and CLI path; the rationale and future scanner/deep-link requirements are in `docs/tunnel-qr.md`. Still open for T1: the independent security review and final sign-off in issue #13.

The non-developer **Connect AI web** path now defaults to a one-click automatic Cloudflare Quick Tunnel (`quick_tunnel` owner operation, persistent read-only `AI web` token, on/off toggle, single-connection limit switch, token rotation and revoke cleanup). The manual VPS relay installer, `{invite}` support in `tunnel_connect`, `endpoint_check` public route test and OAuth stay under Advanced options; the Cloudflare Quick Tunnel is clearly marked temporary and third-party. The persisted provider field leaves room for a managed AnywhereMCP relay once relay infrastructure exists. See [Connect a hosted AI web app](connect-ai-web.md). The independent security review and final sign-off in issue #13 stay open.

Also planned for v2.1.0: the 24 hour self-host soak procedure and evaluation publication. The 350 minute CI soak completed on 2026-12-28 in run `52243092379` (see `docs/EVALUATION.md`).

## P0: Security and reliability

P0.1 to P0.6 are done. P0.5 (workflow registry index panic) and P0.6 (dead admin ops `logs` and `approvals`) landed in `88b04f1`; P0.1 to P0.4 landed in `364a98a` to `8a9a396`.

- **P0.1, Windows process-tree termination (done in `8a9a396`).** `src/harness.rs` creates a Job Object through kernel32 FFI, assigns the child and terminates the job on timeout or emergency stop. No new dependency. `tests/emergency.py` now wraps the script child in a grandchild on Windows too and adds a timeout tree-kill test.
- **P0.2, Lost-update window on writes (done in `7c9193a`, clippy fix in `8a9a396`).** `write_file` re-verifies the expected revision from a fresh handle immediately before rename, with a test for an external write between checks. The remaining external-writer race is documented in `docs/RELIABILITY.md`; OS-level workspace locking stays in the backlog.
- **P0.3, Audit blind spots and unbounded stores (done in `baa1061`).** Failed auth, forbidden hosts, rate-limit refusals and bad webhook signatures are recorded. `activity` keeps a 1000-event ring and shared memory stops at 10000 notes with a clear save error.
- **P0.4, Ordered migrations and busy_timeout (done in `364a98a`, format in `fdd010e`).** `PRAGMA user_version` drives ordered migrations; the old channel DDL check is migration 0 to 1, the connection waits 5 seconds on a busy database, and a newer schema fails with an explicit unsupported-downgrade error.

Windows Docker named-pipe support landed in `src/container.rs`: `socket` defaults to `//./pipe/docker_engine` on Windows and accepts validated named-pipe paths, passed to Docker as `--host=npipe:////./pipe/NAME`; Unix keeps `/var/run/docker.sock` and absolute `unix://` paths. Cross-platform Rust unit tests cover default, valid and invalid socket formatting. Runtime Windows container execution is not yet exercised by CI; the opt-in `tests/container_job.py` smoke test now uses the platform default socket.

Backlog under P0: full OS sandbox for non-container jobs, OS-level workspace locking, Windows NTFS ACL hardening helper.

## Backlog

P1, advanced AI workspace: multi-workspace and per-workspace config, memory namespaces and versioning, agent identity management beyond tokens, task history, shared-workspace advisory locks, SSE transport if clients need it. Depends on P0.4 migrations and keeps the single-owner trust model.

P2, connectivity and integration: Tailscale and Cloudflare Tunnel helpers (operator-run, no relay), MCP registry publish and consume, connector ecosystem docs, Windows packaged release, deployment automation.

P3, agent platform (positioning-gated): visual workflow builder, event-driven jobs and dependencies, retry policies, execution tracing and resource metrics (OTel or Prometheus optional), notification center. Multi-agent orchestration stays out of scope unless it preserves human approval per action.

## Order and gates

P0.4 comes before P1 because of schema changes. P0.1 and P0.2 back the reliability report claims. The evaluation suite measures the P0 fixes. In v2.0.0, D8 gates D1 UI work, D2 lands with D1, D5 gates the npm badge row in D6, D12 precedes published evaluation numbers, D10 sign-off precedes the beta, and D9 proves D1, D4 and D5 on each OS.

Every increment needs fmt, clippy and tests green on the 5-OS matrix, a regression test for each fix, updated docs, and raw evaluation data only from real runs. v2.0.0 adds the desktop 3-OS build and launch smoke, installer and npm smoke, and the D10 sign-off before v2.0.0-beta.1. Release readiness is assessed in `docs/EVALUATION.md` and `docs/RELIABILITY.md` after the CI soak; the 24 hour soak stays a documented self-host procedure.
