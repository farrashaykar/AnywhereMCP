# Development roadmap

Derived from `docs/AUDIT.md` (evidence) and `docs/COMPETITOR-ANALYSIS.md`
(positioning). Rule: no feature is built because a competitor has it; each
item must serve the single-owner, loopback-first, human-controlled positioning.
Backlog items live as GitHub issues carrying the 12-point template below;
this file tracks priority and dependencies.

## Feature template (used for every issue)

1 problem solved · 2 user value · 3 technical approach · 4 modules touched ·
5 database changes · 6 API changes · 7 security implications ·
8 backward compatibility · 9 unit tests · 10 integration tests ·
11 evaluations needed · 12 acceptance criteria.

## v2.0.0 — Desktop-first increment (approved 2026-12-26)

User decisions 2026-12-26: Tauri v2 desktop console replaces the browser-served
console (explicit feature-removal approval); the desktop signs in by auto-reading
`admin.key` (owner API auth unchanged); guided CLI + one-liner installers + npm
installer wrapper; README overhaul with truthful npm/downloads/node badges and
EN+ID languages; deployment audit before consolidation; UI/UX design phase
(Figma; private `konten` repo assets pass sanitization review) runs after scope
lock and before desktop UI implementation. Removing the browser console is
breaking, so SemVer mandates 2.0.0; desktop previews ship as v2.0.0-beta.1.
Headless/VPS administration stays on the CLI; phone approvals via channels are
unchanged. Order: M0 scope lock (this file, issues D1–D11, frozen owner API
contract in `docs/OWNER-API.md`) → M1 foundations (no design dependency) →
M2 design approval → M3 desktop implementation + web removal → M4 release.
Terminology (user decision 2026-12-26): the measurement suite is published as
**evaluation**, not "benchmark test"; docs, CI and test names follow (D12).
Evaluation results must be genuinely good: weak numbers trigger product fixes,
never report edits; methodology stays sound (percentiles, repeated trials,
identical hardware, ground-truth labels where relevant).

### D1 Desktop console (Tauri v2)
1 Console needs a browser and a typed owner key. 2 Open-and-use local app,
lightweight, tray. 3 Tauri v2 shell reusing the existing Svelte console as its
frontend over the frozen owner API; system webview; built-in tray replaces the
Python tray; gateway attach/spawn lifecycle; auto-read `admin.key` from the
user-only state dir. 4 new `desktop-app/`, `web/src`, `src/main.rs`, packaging.
5 none. 6 consumes `docs/OWNER-API.md`; no new ops. 7 key never leaves loopback;
webview CSP; no remote content; D10 review gate. 8 breaking pair with D2 →
2.0.0. 9 key-load unit. 10 CI 3-OS build + launch smoke; tray test replaces
`tests/tray.py`. 11 app startup time and idle RAM vs browser console. 12
install → start → desktop signed in without typing a key on Win/mac/Linux.

### D2 Remove browser-served console
1 Two admin surfaces double maintenance; user chose desktop-first. 2 One local
surface, smaller attack surface. 3 Stop serving `web/dist` over HTTP; remove
PWA manifest and Python tray (superseded by D1); owner API stays; `--no-dashboard`
accepted as a no-op alias so scripts do not break. 4 `src/server.rs`, `web/`
(moves to desktop frontend), packaging, docs. 5 none. 6 none. 7 reduces surface;
loopback API auth unchanged. 8 BREAKING: browser console gone → 2.0.0; headless
admin via CLI documented. 9 route-absence unit. 10 CLI parity regression; no
dashboard route served. 11 none. 12 no HTTP dashboard; CLI fully administers;
docs and CHANGELOG state the removal.

### D3 Guided CLI
1 First run needs four manual steps. 2 install → start → in. 3 `start` offers
auto-init on first run (confirmed), auto-opens desktop or prints console URL;
help grouped Setup/Daily/Advanced; every existing command kept. 4 `src/main.rs`.
5 none. 6 none. 7 auto-init confirms before writing state. 8 additive. 9 help
snapshot unit. 10 first-run integration flow. 11 none. 12 fresh machine reaches
a running gateway in two commands.

### D4 One-liner installers
1 Build-from-source blocks lay users. 2 One command per OS. 3 curl|sh
(Linux/macOS) and irm|iex (Windows) download the release binary, verify SHA256
and signature, install user-local reusing `install.sh` logic incl. rollback.
4 `packaging/`, new installer scripts, docs. 5 none. 6 none. 7 checksum +
signature before activation; umask 077 kept. 8 additive. 9 checksum-failure
unit. 10 CI installer smoke on fresh runners, rollback path. 11 install time.
12 fresh runner installs and runs `--version` from one line.

### D5 npm installer wrapper
1 npm badges/downloads must be truthful; npm is the easiest install path.
2 `npm i -g anywheremcp` works; badges become real. 3 Tiny wrapper package;
postinstall downloads the verified release binary per OS/arch (checksum +
signature); name availability checked first, scoped fallback decided in M1.
4 new `npm/` package, CI publish job. 5 none. 6 none. 7 no telemetry; verified
download only; engines field honest. 8 additive. 9 postinstall failure-mode
unit. 10 CI wrapper install smoke on 3 OS. 11 none. 12 npm version/downloads/
node badges reflect the published package.

### D6 README overhaul + EN/ID
1 README lacks Why/Installation/Quickstart and languages. 2 Credible first
impression, lay-user onboarding. 3 Badge row (npm/downloads/node once D5 live,
plus Checks/Release/MIT/Rust), Why AnywhereMCP linked to audit/competitor
evidence, Installation one-liners, 60-second Quickstart, How to use, language
switcher with `README.id.md`. 4 README.md, new README.id.md, docs links. 5 none.
6 none. 7 no claims without executed-test evidence. 8 additive. 9 link-check
unit in CI. 10 docs link check. 11 none. 12 all claims evidence-linked; both
languages render; badges real.

### D7 Deployment audit & consolidation — done (M1)
1 Many deployment paths, unclear which are current. 2 One honest matrix per
OS. 3 Audit `install.sh`, systemd unit, `supervisor.conf`, `linux.py`, PWA,
Python tray against the current binary; publish a deployment matrix; mark
superseded items with a transition period; no removals beyond D2 without
explicit approval. 4 `packaging/`, docs. 5 none. 6 none. 7 none new. 8
additive docs. 9 none. 10 matrix entries verified by CI or local run. 11 none.
12 matrix matches reality; superseded items labelled.

### D8 UI/UX design phase (gate before D1 UI work)
1 Desktop UI must be designed, not improvised. 2 Coherent, lay-friendly
console. 3 Audit `konten` repo assets (private → sanitization review before
anything public), design system + wireframes for every console page
(Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity,
Settings), Figma review with the user. 4 design assets, `desktop-app/`. 5 none.
6 none. 7 private assets never published unsanitized. 8 n/a. 9 n/a. 10 user
approves designs. 11 none. 12 approved designs exist before D1 UI implementation.

### D9 CI desktop builds + installer smoke
1 Desktop and installers need per-OS proof. 2 Verified binaries. 3 Tauri build
job on windows/macos/ubuntu with artifact upload; installer and npm-wrapper
smoke jobs; existing 5-OS Checks unchanged. 4 `.github/workflows/`. 5 none.
6 none. 7 artifacts signed like releases. 8 additive. 9 n/a. 10 jobs green on
all three OS. 11 build time recorded. 12 downloadable desktop artifacts per OS.

### D10 Desktop security review gate
1 New local app surface needs a threat model. 2 No P0 regression at release.
3 Review loopback binding, webview CSP/navigation, key storage/permissions,
tray IPC, gateway spawn, updater (if any); checklist in SECURITY.md; blocks
beta until passed. 4 SECURITY.md, `desktop-app/`. 5 none. 6 none. 7 gate, not a
feature. 8 n/a. 9 n/a. 10 checklist executed and recorded. 11 none. 12 signed
off before v2.0.0-beta.1.

### D11 Competitive evaluation honest resolution
1 Competitive job red with all rivals blocked; a fix attempt is uncommitted.
2 Publish truth, not marketing. 3 One fix iteration (Docker gateway server
loading, Bifrost virtual key, Obot setup); publish measured numbers or blocked
reasons + reproducible procedures; raw JSON/CSV committed. 4 `tests/competitive.py`,
docs, EVALUATION.md. 5 none. 6 none. 7 no fabricated numbers. 8 additive.
9 n/a. 10 CI competitive job reflects reality. 11 the evaluation itself.
12 every claim has data or a stated constraint + procedure.

### D12 Evaluation terminology & methodology — done (M1)
1 "Benchmark test" wording replaced by "evaluation" (user decision). 2
Consistent, credible publication. 3 BENCHMARKS.md published as EVALUATION.md, CI workflow/job display names, `tests/bench*.py` to
`evaluation*.py` with workflow references updated, README/docs wording sweep;
raw data schemas stay stable; publish methodology: p50/p95/p99/min/max and
throughput, repeated trials, runner specs, ground-truth relevance labels for
retrieval metrics. 4 `.github/workflows/`, `tests/`, `docs/`, README. 5 none.
6 none. 7 no fabricated or tuned numbers; product fixes only. 8 CI renames can
break external badge links — document them. 9 n/a. 10 CI green after rename;
links checked. 11 the evaluation suite. 12 repo-wide terminology consistent,
methodology published, numbers reproducible.

## v2.1.0 — self-hosted reverse tunnel (approved 2026-12-26, fast-follow)

### T1 Built-in reverse tunnel, no mandatory third party
1 Remote access today requires Tailscale/Cloudflare/operator proxy. 2 Reach a
NAT-ed gateway through the user's own VPS with one pairing command. 3
`anywheremcp tunnel serve` on the VPS (same binary, public TLS endpoint) +
`anywheremcp tunnel connect` outbound from the gateway (crosses NAT, auto
reconnect, auto route registration); pairing token generated by one command;
minimal WebSocket-over-TLS protocol on the existing tokio stack, no heavy new
dependency. 4 `src/remote.rs` or new tunnel module, `src/main.rs`, config,
docs. 5 none. 6 new CLI subcommands; owner API never tunneled. 7 only the MCP
listener is exposed; agent Bearer auth, hostname allowlist and TLS kept;
pairing-token auth + replay protection; kill switch cuts tunnels; audit
events; separate security review. 8 additive; third-party tunnels stay
optional. 9 pairing/replay units. 10 two-process NAT-simulation integration,
reconnect, kill-switch cut. 11 tunnel overhead latency/throughput vs direct.
12 remote client reaches a laptop gateway via the user's VPS without any
third-party account. Also in v2.1.0: 6 h CI soak + 24 h procedure, P0.1–P0.4,
evaluation publication.

## P0 — security & reliability (current increment unless marked backlog)

### P0.1 Windows process-tree termination
1 Grandchildren survive job timeout/kill-switch on Windows. 2 Reliable
emergency stop and cancellation on Windows. 3 Job Object via kernel32 FFI
(create, assign child, terminate job on Drop), mirroring `harness.rs`
`ProcessGroup`; no new dependency. 4 `src/harness.rs`. 5 none. 6 none.
7 Closes a real escape-from-cancellation gap; contained unsafe with safety
docs. 8 Unix behaviour unchanged. 9 unit: job handle assignment. 10
`tests/emergency.py` Windows branch spawns a grandchild and asserts it dies.
11 cancellation latency in evaluation suite. 12 grandchild gone after timeout and
after kill switch on windows-latest CI.

### P0.2 Lost-update window on writes
1 A job/external editor writing between digest check and rename is silently
overwritten. 2 No silent lost updates. 3 Re-verify digest immediately before
rename under the files lock; document residual concurrent-writer risk;
OS-level workspace locking is a separate design (backlog P1.1). 4
`src/workspace.rs`, `SECURITY.md`. 5 none. 6 none. 7 Narrows, does not
eliminate, the race; honesty required in docs. 8 unchanged. 9 revision tests
extended. 10 concurrent external-write test around the write window. 11 write
latency overhead measured. 12 stale revision still rejected; window documented.

### P0.3 Audit blind spots + unbounded stores
1 Failed auth/signature/403/429 invisible; `activity` and note count unbounded.
2 Incident response and disk safety. 3 `store.audit` at the gates; prune
`activity` to a capped ring; cap notes with a clear save error. 4
`src/server.rs`, `src/channels/webhook.rs`, `src/channels/whatsapp.rs`,
`src/store.rs`, `src/ai/mod.rs`. 5 prune only. 6 none. 7 More evidence, no new
surface; caps are owner-visible behaviour (documented in CHANGELOG). 8 old DBs
pruned on open. 9 prune/cap units. 10 tests asserting failed-auth events and
cap enforcement. 11 audit write overhead. 12 events recorded, stores bounded.

### P0.4 Ordered migrations + busy_timeout
1 Heuristic DDL sniffing and immediate SQLITE_BUSY under external writers.
2 Predictable upgrades and contention behaviour. 3 `PRAGMA user_version` +
ordered migration list (existing sniff becomes migration 0→1);
`busy_timeout=5000`. 4 `src/store.rs`, `src/schema.sql`. 5 versioned. 6 none.
7 none new. 8 old DBs migrate forward; downgrade still unsupported (documented).
9 migration units. 10 `tests/upgrade.py` extended old→new→assert. 11 open latency.
12 fresh, old and interrupted-open paths pass.

### P0.5 Workflow registry index panic — done (88b04f1)
1 `&app.jobs[&name]` panics if the registry ever reloads at runtime. 2
Graceful error instead of task panic. 3 `jobs.get(...).context(...)` before
indexing. 4 `src/workflows.rs`. 5-6 none. 7 none. 8 unchanged. 9 unit unknown
job name. 10 workflow with removed job errors cleanly. 11 none. 12 no panic path.

### P0.6 Dead admin ops `logs`/`approvals` — done (88b04f1)
1 Documented ops return "Unknown operation". 2 Docs match behaviour. 3
Implement read-only arms returning events/approvals (CLI keeps using state).
4 `src/server.rs`, `src/store.rs`. 5-6 read-only ops become real. 7 lock-check
exemption stays read-only. 8 additive. 9 unit. 10 CLI/API parity test. 11 none.
12 ops return data under lock and when locked per exemption rules.

### P0 backlog (issues, not this increment)
Full OS sandbox for non-container jobs; OS-level workspace locking (P1.1);
Windows Docker named-pipe support; Windows NTFS ACL hardening helper.

## P1 — advanced AI workspace (backlog)

Multi-workspace + per-workspace config; memory namespaces and versioning;
agent identity management beyond tokens; task history/tracking expansion;
shared-workspace coordination (advisory locks); SSE transport if clients need
it. Each depends on P0.4 (migrations) and keeps single-owner trust model.

## P2 — connectivity & integration (backlog)

Tailscale and Cloudflare Tunnel helpers (operator-run, no relay); MCP registry
publish/consume; connector ecosystem docs; Windows packaged release;
deployment automation (install/rollback already exist for Linux).

## P3 — agent platform (backlog, positioning-gated)

Visual workflow builder; event-driven jobs and dependencies; retry policies;
execution tracing and resource/model-usage metrics (OTel/Prometheus optional);
notification center. Multi-agent orchestration stays out of scope unless it
preserves human approval per action.

## Dependencies

P0.4 → P1 (schema changes); P0.1/P0.2 → reliability report claims; evaluation
suite measures P0 fixes; UX batch 1 is independent; competitive evaluation
depends on the evaluation suite client being reusable. v2.0.0: D8 gates D1 UI
work; D2 lands with D1 (frontend migration); D5 gates the D6 npm badge row;
D12 precedes any published evaluation numbers; D10 sign-off precedes beta;
D9 proves D1/D4/D5 per OS. T1 (v2.1.0) gets its own security review.

## Verification gates

Every increment: fmt/clippy/tests green on the 5-OS matrix, new regression
tests for each fix, docs updated, raw evaluation data committed only from real
runs. v2.0.0 adds: desktop 3-OS build + launch smoke, installer and npm-wrapper
smoke, and D10 security sign-off before v2.0.0-beta.1. Release readiness is
assessed in `docs/EVALUATION.md` + `RELIABILITY.md` after the 6 h CI soak; the
24 h soak remains a documented self-host procedure.
