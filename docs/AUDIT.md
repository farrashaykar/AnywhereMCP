# Repository audit

Baseline: `main` @ `2403609` (2026-12-26). Line numbers refer to that revision.
Method: full read of all Rust modules, both SQL schemas, the Svelte console and
the Python suite, plus three independent research passes. **No test was executed
as part of this audit**; test names below are existing coverage, and executed
results live in the linked CI runs. Facts, assumptions and recommendations are
labelled separately.

## 1. Feature inventory

| Component | Status | Evidence | Existing coverage |
| --- | --- | --- | --- |
| MCP Streamable HTTP + stdio bridge | implemented | `src/server.rs`, `src/mcp.rs`, `src/main.rs` (Stdio) | `tests/clients.py`, `tests/integration.py` |
| Agent tokens: leases, scopes, revocation | implemented | `src/store.rs:105-110,228-259`, `src/access.rs`, `src/policy.rs` | `tests/integration.py::test_lease_controls`, `tests/limits.py` |
| Token storage hashed (SHA-256), never plaintext | implemented | `src/store.rs:110,242` | `tests/integration.py` |
| Approval queue: Ask rules, one-shot consume, first decision wins | implemented | `src/store.rs:166-176,308-327`, `src/channels/outbox.rs` | `tests/integration.py::test_one_shot`, `test_cli_and_dashboard_decide_at_once` |
| Approval channels: Telegram, WhatsApp, signed webhook, ntfy | implemented (live Telegram verified 2026-12-26; WhatsApp live unverified) | `src/channels/*` | `src/channels/tests.rs`, `tests/webhook.py`, run 51916222736 |
| Shared memory: keyword/semantic/hybrid, handoffs, retention | implemented | `src/ai/memory.rs`, `src/ai/mod.rs` | `tests/models.py` |
| Jobs: owner-registered argv, timeouts, hardened git | implemented | `src/harness.rs:42-72,96-192` | `tests/integration.py::test_registered_job`, `tests/workflows.py` |
| Docker job isolation | implemented on Unix; **not usable on Windows** (unix socket path only) | `src/container.rs:21-23,49` | `tests/container_job.py` (opt-in) |
| Workflows + interval scheduler | implemented | `src/workflows.rs` | `tests/workflows.py` |
| Virtual desktop (Xvfb) + takeover | implemented, Linux-only | `src/desktop.rs` | `tests/desktop.py`, `tests/tray.py` |
| Emergency kill switch, persistent lock | implemented | `src/emergency.rs` | `tests/emergency.py` |
| OAuth resource server (RFC 9728/7662) | implemented | `src/oauth.rs` | `tests/oauth.py` |
| Connectors: git_log, sqlite view, github + sealed vault | implemented | `src/connectors.rs` | `tests/connectors.py`, `tests/native.py` |
| Console + installable PWA + offline demo | implemented | `web/src/*`, `docs/index.html` | `tests/console.py`, `tests/site.py`, `tests/installable.py` |
| Host-side secret store (`secret set`) | implemented 2026-12-26 | `src/secret.rs`, `src/main.rs` | `tests/native.py::test_secret_file_feeds_startup` |
| Admin ops `logs` / `approvals` over HTTP | **doc-only / dead**: exempted from lock check but no match arm; falls through to "Unknown operation" | `src/server.rs:134-136`, `src/store.rs:284` | none (CLI `Logs` reads `state.events`) |
| SSE transport | missing (by design; Streamable HTTP + stdio only) | `src/server.rs` | n/a |
| Multi-workspace / multi-tenant | missing by design (one owner, one workspace) | `src/config.rs:36-44` | n/a |

## 2. Security gap analysis

Implemented and tested (do not re-litigate): path traversal and symlink/hardlink
rejection (`src/workspace.rs:44-66`, tests `reject_special_and_parent_paths`,
`reject_links`); revision-checked atomic writes (`src/workspace.rs:149-176`);
approval replay and argument integrity (stored args executed, claim-first
consume, `src/store.rs:321-327`); SSRF-shaped endpoint validation with
no-proxy/no-redirect clients (`src/ai/provider.rs:16-39`, `src/oauth.rs:28-40`,
`src/access.rs:166-194`); loopback-only listeners with Host/Origin allowlists
(`src/server.rs:23-34,228-229`); request/body/listing/approval/job caps
(`src/server.rs:336,343`, `src/limits.rs`, `src/store.rs:353-362`).

Gaps, in priority order:

1. **Windows process-tree termination (P0).** Unix kills the whole process group
   (`src/harness.rs:164-165,197-207`); Windows has no Job Object code anywhere
   (`cfg(windows)` exists only in `src/secret.rs`), so `kill_on_drop` terminates
   the direct child and grandchildren survive timeout/kill-switch. The suite's
   Windows branch does not exercise grandchildren (`tests/emergency.py:49-50`).
2. **Lost-update window (P0).** Between the `expected_sha256` check and the
   rename (`src/workspace.rs:162-169`) a job or external editor can write the
   same file; the gateway `files` mutex serializes gateway ops only
   (`src/main.rs:35`, `src/mcp.rs:239-249`). Jobs run with `current_dir(workspace)`
   without taking that lock (`src/harness.rs:151`).
3. **Audit blind spots (P0).** Failed agent auth (`src/server.rs:86-95`), failed
   admin key (`:111-113`), Host/Origin 403 and semaphore 429 (`:72-77`), webhook
   and WhatsApp signature failures (`src/channels/webhook.rs:74-76`,
   `src/channels/whatsapp.rs:187-189`) are not recorded. `activity` has no
   retention prune (contrast `src/history.rs:50-53`); memory notes have no count
   cap (retention is opt-in, `src/ai/mod.rs:93,125-140`).
4. **Schema migration heuristic (P1).** No `user_version`; upgrade detection
   sniffs stored DDL for `'webhook'` (`src/store.rs:41-54`). No `busy_timeout` on
   the main connection; downgrade behaviour unverified.
5. **Conditional panic (P1).** `src/workflows.rs:112` indexes `app.jobs` before
   the graceful `get`/`permitted` check; safe only while the registry is
   immutable after startup.
6. **Operator-trust residue (document, not a bug).** Remote https model
   endpoints are not pinned against private-IP resolution once `allow_remote`
   is set (`src/ai/provider.rs:18-31`); `localhost` classification trusts the
   resolver. Acceptable under the stated trust model; must stay documented.

## 3. Technical debt

- Dead admin ops `logs`/`approvals` (see inventory) — implement or remove.
- Heuristic migration and missing `busy_timeout` (gap 4).
- `src/limits.rs:94-104` issues one SQL query per idle agent under two nested
  mutexes on every reserve (hot path).
- Telegram poll offset is in-memory (`src/channels/telegram.rs:103`); restart
  re-fetches updates and relies on dedup tables (safe, but worth a comment).
- Stale-card window: a card can be sent after its approval was decided between
  `pending_delivery` and the HTTP send; buttons fail closed (cosmetic).
- Orphan checkpoint if a crash lands between checkpoint INSERT and file write
  (`src/history.rs:116-129`); bounded, low impact.

## 4. Performance bottleneck analysis (candidates, substantiated)

1. **One global DB mutex** over a single SQLite connection (`src/main.rs:34`):
   every `tools/call` locks it several times and the dashboard `state` runs ~15
   queries under one lock (`src/server.rs:170-203`) — console polling stalls
   agent dispatch. No read concurrency.
2. **Semantic search is an O(n·d) scan under that lock** (`src/ai/memory.rs:99-131,178-184`),
   up to 10000 notes × 8192 dims per query, on a tokio worker (no `spawn_blocking`).
3. **Serial per-note embedding round trips** (`src/ai/memory.rs:64-80`); the
   provider semaphore is 2 but the loop never overlaps; incremental indexing
   runs inline on first semantic search, bounded only by the 45 s timeout.
4. **Notification delivery ≤1/s/channel** (`src/channels/mod.rs:227`,
   `src/channels/outbox.rs:114-119`); bursty approval queues drain slowly.
5. **Hard ceilings**: global in-flight semaphore 8 and calls ≤8
   (`src/server.rs:75,246`, `src/limits.rs:119`); all file ops queue on one
   `Mutex<Dir>` even for pure reads; workflows ≤2 running with a 2 s lock-taking
   scheduler tick.

These are the measurement targets of the evaluation suite (`docs/EVALUATION.md`
once executed). Ceilings are configured policy, not measured capacity; the
evaluation distinguishes the two.

## 5. Unverified items (explicitly not guessed)

Runtime Docker-job behaviour on Windows; Windows grandchild survival after
kill; `SQLITE_BUSY` behaviour under an external concurrent writer; old-binary
on new-DB downgrade; DNS/hosts-file deviation for `localhost`-classified model
endpoints. Each becomes a test or a documented limitation in the roadmap.
