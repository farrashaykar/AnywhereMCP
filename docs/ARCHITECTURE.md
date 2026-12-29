# Architecture

AnywhereMCP is one Rust binary serving one owner and one trusted workspace.
It exposes the MCP listener, decision webhooks and the loopback owner API.
The Svelte owner console ships inside the Tauri desktop app; the gateway no
longer serves `web/dist`, a PWA or a browser dashboard. State lives in a
private directory outside the shared checkout.

![Architecture diagram](architecture-light.svg)

## Processes and listeners

- **MCP listener** (`127.0.0.1:8931/mcp`): Streamable HTTP POST for agents,
  Bearer agent tokens. Host/Origin allowlists; body cap 256 KiB; global
  in-flight semaphore 8 (`src/server.rs`).
- **Owner listener** (`127.0.0.1:8932`): `/api/*` admin ops only,
  authenticated by the 64-hex owner key from `admin.key`. Loopback only. Every
  other path returns 404; the desktop app calls this API from Rust and never
  exposes the key to the webview. Host, Origin and bearer checks run before
  the JSON body is parsed, and duplicate security headers are rejected.
- **stdio bridge** (`anywheremcp stdio`): line-delimited JSON-RPC forwarded to
  the MCP listener with `AMCP_TOKEN`; the daemon must already run.
- **Optional channel listeners**: decision webhook (`8934`) and WhatsApp
  webhook (`8933`), both loopback; operator proxies only those paths.
- **Telegram**: outbound long polling; no inbound port.

## Request path

1. `server.rs` checks Host/Origin and credentials.
2. `mcp.rs` validates the tool schema, then `access.rs` (grants),
   `limits.rs` (agent/call slots) and `policy.rs` (Allow/Ask/Deny + readonly).
3. Ask tools create an approval row with the **stored arguments**; resume
   executes those stored args after a claim-first atomic consume
   (`store.rs`). Decisions can arrive from console, CLI or channels; the first
   valid decision wins and closes every channel's buttons.
4. `workspace.rs` performs file ops through a cap-std directory capability with
   a private-path filter, symlink/hardlink rejection and revision-checked
   atomic writes. `harness.rs` runs owner-registered jobs (env cleared, argv
   pinned, timeouts, Unix process-group kill, Windows Job Object tree kill);
   `container.rs` runs pinned-image Docker jobs with no network/mounts/caps.
   `history.rs` records runs and optional checkpoints for rollback.
5. `emergency.rs` persists a lock, revokes every token, expires approvals,
   stops workflows and disables channels/connectors; every dispatch path
   subscribes to the stop watch **before** authorizing work.

## Storage

Single SQLite connection behind a tokio mutex, `busy_timeout=5000`, WAL +
`secure_delete`. Schema changes run through ordered migrations keyed by
`PRAGMA user_version` (`src/store.rs`; baseline in `src/schema.sql`). Opening a
database written by a newer schema fails with an explicit downgrade message.
Tables: settings, agents (token digests), approvals, activity, memory (FTS5) +
embeddings, scopes, checkpoints, runs, workflows, connectors (sealed
credentials), channels/deliveries/received_commands
(`src/channels/schema.sql`). Crash recovery on open expires pending/approved
requests and marks interrupted runs/workflows. Retention: runs ~500,
checkpoints 20, deliveries deleted by trigger, chat commands 600 s, `activity`
keeps a 1000-event ring and shared memory is capped at 10000 notes. Failed
auth, forbidden hosts, rate-limit refusals and bad webhook signatures are
written to `activity`.

## AI and memory

`ai/provider.rs` talks to Ollama or OpenAI-compatible servers: https anywhere,
http only on loopback, no credentials in URLs, redirects and proxies disabled,
response caps. `ai/memory.rs` provides FTS5 keyword search, cosine nearest over
stored embeddings and RRF hybrid; indexing is incremental and bounded.
`ai/chat.rs` keeps owner chat injection-resistant: tool proposals are validated
but never auto-executed; submitted calls use a scoped agent token.

## Trust boundaries

- The owner key and the state directory are the root of trust; OS permissions
  protect them (state directory 0700 and `config.toml`, `admin.key`,
  `service.env` 0600 on Unix at init and startup; NTFS ACLs on Windows are
  the operator's job). State files are read and written through a pinned
  capability directory with regular-file checks, inode identity checks and
  atomic 0600 writes; secret values reject newlines and NUL bytes.
- Agents never receive the owner key; tokens are scoped, leased and revocable.
- Provider credentials live in the host environment or `service.env`
  (`secret set`), never in the console, the database or the workspace. The
  GitHub connector token is the one console-entered secret and is sealed with
  ChaCha20-Poly1305 under `AMCP_VAULT_KEY`.
- Remote access is operator-managed HTTPS proxying of `/mcp` only; the project
  operates no public relay. Xvfb separates displays, not OS privileges.

See `docs/AUDIT.md` for the evidence-based gap and bottleneck inventory, and
`SECURITY.md` for the operator-facing trust model.
