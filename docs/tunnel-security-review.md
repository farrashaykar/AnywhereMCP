# Built-in reverse tunnel security review

Status: preparation package for a separate security review of T1 (issue #13).
Drafted on 2026-12-31 against the `main` branch after the `connection_test`
change. **This is not a sign-off.** The final review and approval remain open.

## Review goals

1. Confirm the relay can reach only the gateway MCP listener and never the
   loopback owner API.
2. Confirm a public caller still needs a valid agent token and passes the same
   token, scope, policy, Host and Origin checks as a local call.
3. Confirm a pairing code works once, is not stored in plaintext, and a leaked
   saved credential or hostname configuration cannot silently redirect the
   gateway.
4. Review the custom HTTP and WebSocket parsing in `src/tunnel` for smuggling,
   framing, size, timeout and denial-of-service mistakes.
5. Confirm tunnel state files, logs, owner snapshots and console fields do not
   expose the pairing code, client secret or agent tokens.
6. Confirm kill switch, disconnect, forget, reconnect and state cleanup behave
   under failure and restart.
7. Confirm the documented limits are accurate: single host route, user-operated
   relay, TLS termination at the VPS and no public relay run by this project.

## Scope

In scope:

- `src/tunnel/mod.rs`, `src/tunnel/server.rs`, `src/tunnel/client.rs`,
  `src/tunnel/ws.rs`, `src/tunnel/check.rs`, `src/quick.rs`, `src/update.rs`, `src/oauth.rs` (`oauth_config`)
- `packaging/install-relay.sh` and the Connect AI web panel in
  `web/src/ConnectWeb.svelte`
- Tunnel CLI wiring in `src/main.rs` (`tunnel serve`, `tunnel connect`,
  `--invite`) and additive owner operations in `src/server.rs`
  (`tunnel_connect`, `tunnel_disconnect`, `endpoint_check`)
- Tunnel fields in the owner snapshot (`reverse_tunnel`)
- Desktop panel in `web/src/BuiltinTunnel.svelte`
- `docs/tunnel.md`, `docs/tunnel-qr.md`, `tests/tunnel.py`,
  `tests/tunnel_evaluation.py`

Out of scope:

- OS and firewall hardening of the VPS, certificate issuance or renewal
- Third-party proxy, Tailscale Serve and Cloudflare Tunnel routes
- Agent token policy internals outside what a public tunnel request can reach
- Internet or geographic latency in the overhead evaluation

## Actors and privileges

| Actor | Access | Could attempt |
| --- | --- | --- |
| Owner | Local console, CLI, owner key | Configure, connect, disconnect, forget, kill switch |
| Paired gateway | Outbound authenticated WebSocket session to relay | Forward MCP requests to the local gateway |
| Public MCP client | HTTPS endpoint with an agent Bearer token | Call MCP tools permitted by the token and policy |
| Relay operator / VPS compromise | Terminates TLS, runs `tunnel serve` | Observe request metadata and forwarded agent tokens, substitute MCP responses |
| Unpaired internet client | Public HTTPS endpoint and `/tunnel` handshake | Guess pairing code, replay old code, send malformed requests, flood connections |

## Data flow and trust boundaries

1. `tunnel serve` binds the VPS TLS listener and prints a fresh 64-hex one-time
   pairing code and its strict `anywheremcp://tunnel` invite to stdout, then
   drops both plaintext strings. Only the pairing code's SHA-256 digest stays
   in memory. Paired client records in `tunnel-server.json` keep client IDs
   and SHA-256 digests, not plaintext secrets.
2. `tunnel connect` opens an outbound TLS WebSocket to `/tunnel` with the
   pairing code (or the saved client secret), verifies the WebSocket accept
   value and expected hostname, saves `tunnel.toml` privately, registers the
   tunnel hostname and starts the session. `--invite` parses the invite
   locally and feeds the same `server`, `host` and `code` fields to
   `tunnel_connect`.
3. A public request arrives at the relay over HTTPS. The relay checks the Host
   header, Origin when present, method, path, body limits and duplicate framing
   headers, then forwards only allowlisted headers and body over the WebSocket.
4. The gateway re-checks the allowed host and MCP path, sends the request to
   its loopback MCP listener, and returns the response through the relay. Its
   normal agent auth, scope, policy and rate limits still run there.
5. The relay never has a route for `/api/*`; those requests return 404 before
   any tunnel forwarding.

## Assets and storage

| Asset | Storage / exposure | Expected protection |
| --- | --- | --- |
| Pairing code and invite | Printed once by `tunnel serve` (code as text and in the invite); entered in CLI (`--code` or `--invite`) or console password field | Never written to disk, owner snapshot or logs; parser errors and `Debug` do not echo the code |
| Client secret | `tunnel.toml` on gateway; SHA-256 digest in `tunnel-server.json` | Private atomic file, 0600 on Unix; never returned by API/CLI/snapshot |
| Agent tokens | Normal gateway token database | Required on public MCP calls; never stored by the relay |
| Owner key | Local state directory only | Owner API is never tunneled |
| Public endpoint / hostname | `config.toml`, state DB host allowlist | Must match host allowlist at relay and gateway |

## Implemented controls and evidence

| Control | Implementation | Evidence |
| --- | --- | --- |
| Owner API isolation | Relay path allowlist accepts only `POST /mcp` or `/mcp/{id}` and the matching OAuth metadata `GET` paths; `/api/*` returns 404 | `tests/tunnel.py` public `/api/state` check; `docs/tunnel.md` |
| Agent authentication | Relay forwards Authorization to the loopback MCP listener and does not replace token, scope or policy checks | `tests/tunnel.py` unauthenticated 401 and read/write permission calls |
| TLS verification | Gateway requires `wss://`, verifies system roots by default and supports `AMCP_TUNNEL_CA`; it checks the WebSocket accept hash and expected host in the welcome message | `src/tunnel/client.rs`, `tests/tunnel.py` with a test CA |
| One-time pairing | Pairing digest is consumed under a mutex before pairing completes; replay fails with 401 and does not overwrite the active route | `tests/tunnel.py` second gateway replay refusal |
| Pairing invite | Strict `anywheremcp://tunnel?server=&host=&code=` payload with exact query keys and 2048-byte cap; parser validates the server URL, public hostname and 64-hex code with static errors, and `PairingInvite` debug output redacts the code | Rust tests in `src/tunnel/mod.rs` and `src/main.rs`; `tests/tunnel.py` `--invite` pairing |
| Host and origin checks | Relay validates Host equals the configured host (with allowed port) and Origin equals the public HTTPS origin when present; rejects duplicate Host and Origin | `process_http`, `docs/tunnel.md` |
| Request framing limits | Relay rejects transfer-encoding, duplicate Content-Length, non-numeric or oversized bodies (262,144 bytes), unexpected bodies and wrong methods; gateway re-validates through its normal MCP handler | `src/tunnel/server.rs`, `src/tunnel/client.rs` |
| Header sanitization | Only allowlisted request and response headers cross the tunnel; duplicates and control characters are rejected; response body cap is 1 MiB | `allowed_request_header`, `allowed_response_header`, `parse_response` |
| Resource limits | Relay accepts at most 64 concurrent connections, enforces TLS handshake, HTTP head, request wait and response timeouts, and the gateway keeps its normal request limits | `src/tunnel/server.rs` |
| Reconnect | Exponential backoff from 0.5 to 30 seconds; saved credential reconnects after relay restart; kill switch cuts the active session | `tests/tunnel.py` relay restart and kill switch checks |
| State privacy | `tunnel.toml` and `tunnel-server.json` use private regular-file reads and atomic 0600 writes on Unix; client secret is not in owner snapshots | `tests/tunnel.py` mode and snapshot checks; `docs/tunnel.md` |
| Audit trail | Successful pair/connect, session start/end, disconnect/stopped outcomes are recorded; kill switch records its own events | `src/tunnel/client.rs`, `tests/emergency.py`, `tests/tunnel.py` |
| Public endpoint check | `endpoint_check` accepts only registered public HTTPS hostnames from the allowlist, disables redirects, sends no secrets to other hosts, checks unauthenticated 401, token `tools/list` when OAuth is off, `/api/state` 404 and optional OAuth metadata, and audits the outcome | Rust unit tests and HTTP fixture in `src/tunnel/check.rs`; invalid-shape tests in `tests/integration.py` |
| OAuth configuration | `oauth_config` validates registered hostname, same-origin HTTPS or loopback issuer/introspection URLs and an active local agent token, writes eight `AMCP_OAUTH_*` entries to private `service.env`, hot-applies the resource server without returning secrets, and clears on `{clear:true}` or Disconnect access | `test_oauth_config_applies_without_restart` in `tests/integration.py`; OAuth panel checks in `tests/console.py`; existing `tests/oauth.py` |
| Relay installer | `packaging/install-relay.sh` installs a hardened systemd unit, keeps the one-time invite in `/run` memory until printed then truncates the log, and removes the unit and renewal hook cleanly | Shell syntax/help checks in Checks; `.github/workflows/relay-smoke.yml` installs and removes a real service on Ubuntu CI |
| Automatic Quick Tunnel | `quick_tunnel` supports Cloudflare (`cloudflared` pinned with per-platform SHA-256, only `*.trycloudflare.com`), localhost.run (OpenSSH `nokey@localhost.run`, only `*.lhr.life`/`*.lhr.rocks`) and Pinggy (OpenSSH with generated private key, private `quick_known_hosts`, only `*.pinggy-free.link`/`*.free.pinggy.net`). Helpers must resolve outside the workspace, hostnames are allowlisted/unregistered on stop or switch, cleanup removes SSH key/known-hosts files, and the hashed token stays unchanged across restarts and off/on toggles | `src/quick.rs` per-provider parser tests; `tests/quick_tunnel.py` fake-helper lifecycle, SSH provider switching, host replacement and kill switch; Playwright wizard test |

## Assumptions and known limits

- The VPS and its TLS private key are trusted. The relay operator can see
  request paths, headers (including agent Bearer tokens) and bodies, and can
  alter MCP responses. Use a VPS you control and keep credentials out of logs.
- The gateway trusts the system CA store or the explicitly configured
  `AMCP_TUNNEL_CA`; the review should confirm that certificate pinning is not
  claimed or required for this version.
- The relay has one active hostname route and one active gateway session per
  host. It is not a multi-tenant gateway or a public relay managed by this
  project.
- Pairing attempts are rejected but the relay does not expose a persistent
  audit ledger or dedicated pairing rate limiter. Pairing codes are 256-bit
  random values and the connection semaphore bounds concurrent work; reviewers
  should decide whether a VPS-level rate limit is required.
- The tunnel header parser is custom Rust code over TLS (`src/tunnel/ws.rs`,
  `src/tunnel/server.rs`). It should receive focused review for request
  smuggling, HTTP/1.1 edge cases and WebSocket frame handling.
- QR rendering is intentionally not implemented in v2.1.0 because the desktop
  app has no camera scanner or deep-link handler. `tunnel serve` prints a
  strict `anywheremcp://tunnel` pairing invite and `tunnel connect --invite`
  accepts it; see `docs/tunnel-qr.md`. The Connect AI web panel accepts the
  pasted invite through `tunnel_connect`; the advanced desktop panel accepts
  manual server URL, hostname and pairing code fields; the code is cleared
  after a successful
  connect.
- `tunnel_evaluation.py` measures local loopback protocol overhead only. It
  does not model VPS network distance or internet packet loss.

## Open review questions

1. Can a malformed or pipelined HTTP/1.1 request on the public relay bypass the
   path, Host, Origin or body-size checks?
2. Can a paired gateway be confused by a relay sending unexpected frames,
   duplicate request IDs, oversized headers or responses with invalid status or
   body types?
3. Are there races between pairing, reconnect, disconnect, forget, emergency
   lock and relay restart that leave a stale route or an unaudited session?
4. Is the 0600/private-file behavior enforced for every state path on Unix, and
   what is the Windows ACL expectation for `tunnel.toml`?
5. Does any error message or console control expose the pairing code, client
   secret or agent token?
6. Should the relay add a pairing-failure audit counter or per-IP throttling
   before v2.1.0?
7. Does `oauth_config` prevent secret echoes through validation errors, audit
   events, owner snapshots or `service.env` modes on both Unix and Windows?
8. Can the relay installer leave an invite, credential or world-readable state
   behind on a failed Certbot run, failed systemd start or interrupted removal?
9. Can the Quick Tunnel helper download, extraction, process shutdown or
   hostname replacement be abused to execute an unintended binary or leave a
   stale allowlisted hostname? Is the third-party Cloudflare trust disclosure
   clear enough for users?

## Verification available to the reviewer

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python tests/tunnel.py -v
python tests/tunnel_evaluation.py -v
python tests/integration.py -v
```

`tests/tunnel.py` runs the real relay and gateway as two processes with a
generated test CA and covers pairing, public tool calls, approval resume, owner
API 404, pairing replay refusal, relay restart reconnect, kill switch cut,
unlock/reconnect, disconnect and forget. `tests/tunnel_evaluation.py` measures
direct versus tunnel latency for initialize, `list_files` and a 64 KiB
`read_file` over loopback; its raw JSON is published in `docs/EVALUATION.md`.

## Sign-off

This draft is not approved. Before closing T1, record:

- [ ] Reviewer name and independent review date
- [ ] Commit hash reviewed
- [ ] Findings and severity, with accepted risks or fixes
- [ ] Pairing rate-limit decision
- [ ] Final approval on issue #13
