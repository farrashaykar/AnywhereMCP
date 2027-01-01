# Owner API contract (frozen for the v2.0.0 desktop frontend)

The desktop app is a client of this API. The contract is frozen at v2.0.0
scope lock (2026-12-26): additive operations only until the next major version.
The migrated Svelte frontend keeps its existing argument shapes (`web/src`).

## Transport and authentication

- `POST http://127.0.0.1:{admin_port}/api/{op}` — default port 8932, JSON body
  is the `args` object. Loopback-only: a non-local request gets `403`.
- `Authorization: Bearer <owner key>` — the 64-hex key from `admin.key` in the
  state directory, compared in constant time. Missing/wrong key: `401`.
- Success: `200` with a JSON value. Operation error: `400` with
  `{"error": "<message>"}`.
- Emergency lock: mutating operations refuse while locked; `state`, `logs`
  and `approvals` stay readable; `kill_switch` and `unlock` are always allowed.
- Listener identity: `GET /api/identity?challenge=<32 to 128 hex characters>`
  accepts local `Host`/`Origin` only and returns `{"proof": "<64 hex>"}` where
  proof is HMAC-SHA256 of the challenge keyed by the owner key. The desktop
  invokes it before every owner request and verifies the proof before sending
  `Authorization`, so an unrelated listener on the configured port cannot
  harvest the key. Neither the key nor a session token is returned by this
  endpoint, and it is never exposed through a tunnel.
- The desktop reads `admin.key` from the user-only state directory automatically
  (same trust model as the CLI). The key is never sent anywhere except this
  loopback endpoint. The owner API is never exposed through a tunnel.

## Operation inventory

| Group | Operations | Notes |
| --- | --- | --- |
| Snapshot | `state` | Owner snapshot: connections, policy, channels, workspace, endpoints, tunnels, reverse_tunnel, quick_tunnel, oauth, concurrency, history, workflows, vault, desktop, jobs, ai, hardware, locked, version. `quick_tunnel` is `{configured, enabled, provider, providers, state, endpoint, host, error}` for the automatic Quick Tunnel; `providers` lists `{id, available, reason}` for `cloudflare`, `localhostrun` and `pinggy`. `oauth` is `{configured, host?, issuer?, subject?, client_id?}` without secrets; `hardware` is `{total_memory_mb, cpus}`, read locally from the host with null fields when unavailable; `release` is `{version, commit, notes, update_check}` with the compiled Unreleased notes and update-check status (`on_open`); the additive `update_check` operation performs an on-demand GitHub releases check and returns `{current, latest, update_available, release_url, release_name, prerelease, checked_at}` |
| Read-only | `logs`, `approvals` | Readable under emergency lock |
| Access | `issue`, `connection_update`, `connection_test`, `revoke`, `policy`, `forget`, `approve`, `reject`, `note`, `oauth_config` | Each active connection can use the legacy `POST /mcp` endpoint or its unique path `POST /mcp/{id}` which requires that connection's own token; the unique path is shown in the console and accepted by the local listener and both tunnel relays (`/mcp/{id}` keeps the same host allowlist, token scope and lease checks). `issue {name, minutes?, no_lease?, readonly?, scope?}` returns `{token, id, expires}`; `connection_update {id, name?, readonly?, no_lease?, minutes?, scope?}` edits an active connection without changing its token, validates fields and scope like `issue`, updates `name`, `readonly`, `expires` and optional `scope` (null clears the scope), returns `{ok, id, name, readonly, expires}`, expires pending/approved requests when access or scope changes, and audits the owner action; `connection_test {token}` validates a token, pause state, scope and policy without creating an approval and returns `{ok, id, name, message}` plus `{tool, rule}` when a read tool is allowed; `policy` takes a complete Policy JSON (`paused` field implements pause/resume) and expires pending/approved requests; `note` creates a note or handoff; `oauth_config {host, issuer, introspection, user, password, subject, client_id, agent_token}` validates the registered hostname, HTTPS or loopback issuer/introspection same origin, and active local agent token, writes the eight `AMCP_OAUTH_*` entries to private `service.env`, applies them to the loopback OAuth resource server immediately without restart, returns `{saved, cleared, restart_required:false, oauth}` without secrets, and audits the owner action; `{clear:true}` removes the entries and disables OAuth. The state snapshot also exposes `oauth {configured, host?, issuer?, subject?, client_id?}` without secrets |
| Limits | `limits`, `release_slot` | `limits` with all-null fields returns status |
| Tunnels | `tunnel`, `tunnel_connect`, `tunnel_disconnect`, `endpoint_check`, `quick_tunnel` | `tunnel` registers an existing hostname or `off`; `tunnel_connect {server?, host?, code?}` pairs or reconnects the built-in reverse tunnel and also accepts `{invite}` with the strict `anywheremcp://tunnel` payload; `tunnel_disconnect {forget?}` stops it; `endpoint_check {url, token, oauth?}` checks a registered public `https://host/mcp` route from this host: unauthenticated POST must return 401, `/api/state` must return 404, the token must call `tools/list` when `oauth` is false, and with `oauth:true` both discovery paths must return success (the local token check is skipped because OAuth hosts reject local 64-hex credentials by design). Returns `{ok, host, checks}` and audits the outcome without storing the token. `quick_tunnel {action, provider?}` starts, stops, cleans up or reports the automatic Quick Tunnel managed by the gateway; `start` accepts optional `provider` values `cloudflare` (default), `localhostrun` or `pinggy` and persists private `quick.toml`: Cloudflare downloads pinned `cloudflared` under private `tools/` with SHA-256 verification and registers only a validated `*.trycloudflare.com` hostname; localhost.run uses OpenSSH (`ssh`) with `nokey@localhost.run` and registers only validated `*.lhr.life` or `*.lhr.rocks` hostnames; Pinggy uses OpenSSH with a generated private `quick_ssh_key` in the state directory, `free.pinggy.io` and registers only validated `*.pinggy-free.link` or `*.free.pinggy.net` hostnames. `stop` kills the helper and unregisters its hostname while keeping `quick.toml` disabled and tokens unchanged; `cleanup` kills the helper, removes its hostname, deletes `quick.toml` and removes the dedicated SSH key and known-hosts files; `status` reports the current state including provider availability. The provider field is persisted for a future managed relay provider. Added for the automatic Connect AI web flow, additive to the v2.0.0 surface |
| Channels | `channels`, `channel_config`, `channel_test` | `channels` with `{}` returns status; otherwise toggle/configure. `channel_config {channel, values}` stores known channel variables in the private `service.env`; `{channel, clear:true}` removes them and disables the channel. Restart the gateway to apply saved values. `channel_test {channel}` sends a harmless test notification through an enabled, configured channel |
| Workflows | `workflows`, `workflow_save`, `workflow_run`, `workflow_delete`, `workflow_stop` | |
| Jobs | `job_save` | `job_save {id, program, args, tool, seconds, workflow_only}` validates a fixed-command (`run_task`) or browser (`browser_snapshot`) job, including an absolute existing program path outside the workspace, and appends it to private `jobs.toml` without overwriting existing entries; returns `{saved, restart_required, id}`. Restart the gateway to load the job. Additive to the v2.0.0 surface |
| Connectors | `connector` | Vault update |
| File history | `checkpoints`, `preview`, `rollback` | |
| Virtual desktop | `desktop` | Automation session args (Linux/Xvfb feature, unrelated to the desktop app) |
| AI & memory | `chat`, `models`, `test_model`, `ai`, `rebuild`, `clear_index`, `search`, `export_memory`, `run_proposal` | |
| Updates | `update_check` | `update_check` takes no arguments, queries the public GitHub releases list with a short timeout only when the owner asks, compares semantic versions without exposing tokens or local data, and returns `{current, latest, update_available, release_url, release_name, prerelease, checked_at}`. Nothing is downloaded or installed. Additive to the v2.0.0 surface |
| Emergency | `kill_switch`, `unlock` | Bypass the lock check by design |

Source of truth: `src/server.rs` (`admin`, `operation`), `src/store.rs`
(`admin`), plus `src/ai`, `src/workflows`, `src/history`, `src/access`,
`src/harness`, `src/hardware`, `src/quick`, `src/release`, `src/tunnel` and `src/update`.
Argument schemas live with those handlers and the existing `web/src` calls;
this document freezes the surface, not a re-specification of every field.
