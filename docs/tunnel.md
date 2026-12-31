# Built-in reverse tunnel

The v2.1.0 tunnel lets a gateway behind NAT publish only its MCP listener
through a VPS you control. It replaces a mandatory third-party tunnel with the
same `anywheremcp` binary on both ends: a small WebSocket relay over TLS, an
outbound connection from the gateway, automatic reconnect and the existing
agent token, Host allowlist and policy checks.

The owner API is never forwarded. The public relay accepts only `POST /mcp`
and the two OAuth protected-resource metadata `GET` paths, then passes each
request through the loopback MCP listener where the normal guards run.

## 1. Prepare the VPS

You need a DNS name that points to the VPS, an open port (443 is the default)
and a certificate chain plus private key for that name. The binary does not
issue certificates and does not install a service manager. For example, with
a Let's Encrypt certificate:

```sh
sudo ufw allow 443/tcp
anywheremcp tunnel serve \
  --host mcp.example.org \
  --bind 0.0.0.0:443 \
  --cert /etc/letsencrypt/live/mcp.example.org/fullchain.pem \
  --key /etc/letsencrypt/live/mcp.example.org/privkey.pem
```

Run it in a terminal or under your own systemd unit. It prints the pairing
code and a matching pairing invite once:

```text
Tunnel server listening on wss://mcp.example.org:443/tunnel
Public MCP endpoint: https://mcp.example.org:443/mcp
Pairing code (one-time): <64 hex characters>
Pairing invite (one-time): anywheremcp://tunnel?server=...&host=...&code=<64 hex characters>
```

The relay stores only the SHA-256 digest of each paired gateway credential in
`tunnel-server.json` inside the state directory (0600 on Unix). The pairing
code and invite are printed once to stdout, dropped from memory after printing,
and the code is consumed by the first successful pair. Neither is written to
disk. Restarting the relay prints a fresh pairing code and invite for new
gateways; already paired gateways reconnect with their saved credential.

## 2. Pair the gateway

Keep the gateway running on the machine with the checkout, then run:

```sh
anywheremcp tunnel connect \
  --server wss://mcp.example.org/tunnel \
  --host mcp.example.org \
  --code <pairing-code>
```

You can also pass the one-time invite printed by `tunnel serve` instead of the
three fields; it is validated locally and uses the same operation:

```sh
anywheremcp tunnel connect --invite 'anywheremcp://tunnel?server=...&host=...&code=...'
```

`--invite` conflicts with `--server`, `--host` and `--code`. The invite contains
the same one-time secret as the code and is never written to disk. The
**Connect AI web** panel under **Advanced options** accepts the pasted invite
through `tunnel_connect`, while the advanced **Built-in reverse tunnel** panel
still takes the three fields manually because there is no camera scanner or
deep-link handler yet; see the [tunnel pairing QR design note](tunnel-qr.md).

The gateway opens an outbound TLS connection to the relay, receives a client
id and secret, stores them in `tunnel.toml` in the private state directory
(0600 on Unix), registers `mcp.example.org` as an allowed tunnel hostname and
starts the multiplexed WebSocket session. The pairing code is never written to
disk. A second gateway that tries the same code gets HTTP 401 before it can
replace the active route.

The command returns once the connection is established. On the gateway host:

```sh
anywheremcp tunnel status
```

The status object is also part of the `state` owner API operation under
`reverse_tunnel`. The client secret is never returned by the API or CLI.

If the gateway started from an older state directory, keep the state directory
separate from the workspace as usual. After a gateway restart the saved
`tunnel.toml` reconnects automatically unless the emergency lock is active.

## 3. Reconnect, disconnect and forget

If the TLS connection drops or the relay restarts, the gateway retries with
exponential backoff (0.5 seconds up to 30 seconds) and keeps accepting calls
once the route is back. The relay accepts the saved client credential without
a new pairing code. A new connection replaces the old route for that host.

```sh
anywheremcp tunnel disconnect            # stop the connection, keep the saved pair
anywheremcp tunnel disconnect --forget   # stop, delete tunnel.toml and unregister the hostname
```

`tunnel serve` also supports `--bind 127.0.0.1:9443` for a local trial or for a
reverse proxy that forwards TLS. If the public URL uses a non-443 port, pass
that port in `--server`, for example `wss://mcp.example.org:9443/tunnel`. The
gateway reports `https://mcp.example.org:9443/mcp` in
`reverse_tunnel.endpoint`.

## Security boundaries

The preparation package for the separate T1 security review is
[tunnel security review](tunnel-security-review.md). It lists scope, actors,
implemented controls, assumptions and open questions. It is not a sign-off.

- **Owner API stays loopback.** The relay has no route for `/api/*` and only
  forwards the allowlisted MCP paths. Requests for `/api/state` receive 404
  from the relay.
- **TLS is verified.** The gateway uses the system trust roots by default.
  For a private CA, set `AMCP_TUNNEL_CA` to a PEM certificate bundle in the
  gateway process environment (or store it with
  `anywheremcp secret set AMCP_TUNNEL_CA`). The gateway URL must use `wss://`.
- **Agent authentication remains local.** Public requests still carry an agent
  Bearer token. The relay does not accept the owner key and does not bypass
  the gateway's token, scope, Host/Origin or policy checks.
- **Host and path allowlists.** The relay checks the configured public host and
  Origin and sanitizes headers before forwarding. The gateway rechecks the
  registered hostname and accepts only the MCP handler. Executable jobs stay
  under the owner's policy rules.
- **Kill switch.** `kill-switch`, the desktop tray kill action and the owner
  API kill switch all close the built-in tunnel and revoke every agent token.
  The tunnel stays stopped after unlock until you run `tunnel connect` again or
  restart the gateway.
- **State privacy.** `tunnel.toml`, `tunnel-server.json` and `admin.key` use
  private regular-file checks and atomic 0600 writes on Unix. Pairing codes,
  pairing invites and client secrets are rejected from shared memory and never
  written to state or shown in the owner snapshot or logs; only the one-time
  code and invite are printed once to `tunnel serve` stdout.

## Desktop console

For a guided setup aimed at non-developers, see
[Connect a hosted AI web app](connect-ai-web.md). It adds the one-command relay
installer, the temporary Cloudflare Quick Tunnel option and a public endpoint
test.

Open **Connections → Built-in reverse tunnel** to enter the server URL, public
hostname and one-time pairing code without the CLI. The same panel shows the
current state, public endpoint and server, with **Reconnect**, **Disconnect**
and **Forget** actions. The pairing code field is a password input and is
cleared after a successful connection; the saved client secret is written to
`tunnel.toml` and is never shown in the UI.

## Limits and current scope

The relay is a single-route, single-host endpoint. It does not provide a
managed public relay, certificate issuance, QR rendering or a multi-host
tenant boundary. QR rendering is intentionally deferred until the desktop app
has a scanner or deep-link consumer that can use the invite; `tunnel serve`
prints the strict pairing invite that `tunnel connect --invite` accepts, as
recorded in the [tunnel pairing QR design note](tunnel-qr.md). Third-party
HTTPS proxies, Tailscale Serve and Cloudflare Tunnel stay supported at the same
time; use only one active public hostname per route.

The integration test `tests/tunnel.py` runs the real TLS relay and gateway as
two processes on loopback: pairing, a public `list_files` call, a `read_file`
approval and resume, an owner API 404 check, pairing-code replay refusal,
relay restart and automatic reconnect, kill switch cut, unlock and reconnect,
disconnect and forget. It runs in the Linux Checks job alongside the proxy
test and passed in Checks run `52578078454` (verify ubuntu-latest, commit
`dfc4a89`). The loopback overhead evaluation is in
[`docs/EVALUATION.md`](EVALUATION.md#tunnel-overhead), and the security review
preparation package is in [tunnel security review](tunnel-security-review.md).
