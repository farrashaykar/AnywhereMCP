# Architecture

AnywhereMCP is one Rust binary serving one owner and one trusted workspace.
The dashboard is embedded at build time; runtime needs no Node.js process.
State lives in a private directory outside the shared checkout.

![Architecture diagram](architecture-light.svg)

## Processes and listeners

- **MCP listener** (`127.0.0.1:8931/mcp`): Streamable HTTP POST for agents,
  Bearer agent tokens. Host/Origin allowlists; body cap 256 KiB; global
  in-flight semaphore 8 (`src/server.rs`).
- **Owner listener** (`127.0.0.1:8932`): console assets + `/api/*` admin ops,
  authenticated by the 64-hex owner key from `admin.key`. Loopback only.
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
   pinned, timeouts, Unix process-group kill); `container.rs` runs pinned-image
   Docker jobs with no network/mounts/caps. `history.rs` records runs and
   optional checkpoints for rollback.
5. `emergency.rs` persists a lock, revokes every token, expires approvals,
   stops workflows and disables channels/connectors; every dispatch path
   subscribes to the stop watch **before** authorizing work.

## Storage

Single SQLite connection behind a tokio mutex, WAL + `secure_delete`
(`src/schema.sql`). Tables: settings, agents (token digests), approvals,
activity, memory (FTS5) + embeddings, scopes, checkpoints, runs, workflows,
connectors (sealed credentials), channels/deliveries/received_commands
(`src/channels/schema.sql`). Crash recovery on open expires pending/approved
requests and marks interrupted runs/workflows. Retention: runs ~500,
checkpoints 20, deliveries deleted by trigger, chat commands 600 s; `activity`
and note count are currently unbounded (see `docs/AUDIT.md`).

## AI and memory

`ai/provider.rs` talks to Ollama or OpenAI-compatible servers: https anywhere,
http only on loopback, no credentials in URLs, redirects and proxies disabled,
response caps. `ai/memory.rs` provides FTS5 keyword search, cosine nearest over
stored embeddings and RRF hybrid; indexing is incremental and bounded.
`ai/chat.rs` keeps owner chat injection-resistant: tool proposals are validated
but never auto-executed; submitted calls use a scoped agent token.

## Trust boundaries

- The owner key and the state directory are the root of trust; OS permissions
  protect them (0700 on Unix; NTFS ACLs on Windows are the operator's job).
- Agents never receive the owner key; tokens are scoped, leased and revocable.
- Provider credentials live in the host environment or `service.env`
  (`secret set`), never in the console, the database or the workspace. The
  GitHub connector token is the one console-entered secret and is sealed with
  ChaCha20-Poly1305 under `AMCP_VAULT_KEY`.
- Remote access is operator-managed HTTPS proxying of `/mcp` only; the project
  operates no public relay. Xvfb separates displays, not OS privileges.

See `docs/AUDIT.md` for the evidence-based gap and bottleneck inventory, and
`SECURITY.md` for the operator-facing trust model.
