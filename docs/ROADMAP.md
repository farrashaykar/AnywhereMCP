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
11 benchmarks needed · 12 acceptance criteria.

## P0 — security & reliability (current increment unless marked backlog)

### P0.1 Windows process-tree termination
1 Grandchildren survive job timeout/kill-switch on Windows. 2 Reliable
emergency stop and cancellation on Windows. 3 Job Object via kernel32 FFI
(create, assign child, terminate job on Drop), mirroring `harness.rs`
`ProcessGroup`; no new dependency. 4 `src/harness.rs`. 5 none. 6 none.
7 Closes a real escape-from-cancellation gap; contained unsafe with safety
docs. 8 Unix behaviour unchanged. 9 unit: job handle assignment. 10
`tests/emergency.py` Windows branch spawns a grandchild and asserts it dies.
11 cancellation latency in bench suite. 12 grandchild gone after timeout and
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

### P0.5 Workflow registry index panic
1 `&app.jobs[&name]` panics if the registry ever reloads at runtime. 2
Graceful error instead of task panic. 3 `jobs.get(...).context(...)` before
indexing. 4 `src/workflows.rs`. 5-6 none. 7 none. 8 unchanged. 9 unit unknown
job name. 10 workflow with removed job errors cleanly. 11 none. 12 no panic path.

### P0.6 Dead admin ops `logs`/`approvals`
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

P0.4 → P1 (schema changes); P0.1/P0.2 → reliability report claims; benchmark
suite (Step 2) measures P0 fixes; UX batch 1 is independent; competitive
benchmark depends on bench suite client being reusable.

## Verification gates

Every increment: fmt/clippy/tests green on the 5-OS matrix, new regression
tests for each fix, docs updated, raw benchmark data committed only from real
runs. Release readiness is assessed in `docs/BENCHMARKS.md` + `RELIABILITY.md`
after the 6 h CI soak; the 24 h soak remains a documented self-host procedure.
