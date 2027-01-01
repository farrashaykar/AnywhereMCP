# Connect a client

Use a separate state directory for each checkout. The owner key controls the
whole gateway. Each agent token belongs to one connection. Give a client
only an agent token, even when both programs run on the same machine.

## Pick a route

| Client | Endpoint | Credential |
| --- | --- | --- |
| Local assistant with stdio | `anywheremcp stdio` | `AMCP_TOKEN` in that process |
| Local assistant with Streamable HTTP | `http://127.0.0.1:8931/mcp` | Bearer token |
| Remote assistant with custom HTTP MCP support | Your own HTTPS hostname and `/mcp` | Bearer token |
| Owner | `http://127.0.0.1:8932` or CLI | Local owner key |

Ports above are the defaults. The console and MCP server have separate
listeners. For a VPS, use a private port forward for the owner console. For
example, run `ssh -N -L 8932:127.0.0.1:8932 user@your-host` on your laptop
and visit the local console. Obtain the key from a separate SSH session.
Do not publish the owner port.

A web chat service often makes the MCP request from its own servers. Those
servers need a network route to the endpoint. For OAuth, see the dedicated route below. Direct cross-origin JavaScript
requests from arbitrary websites are blocked.

## Share a gateway or reserve it for one agent

Open **Policies → Concurrent access**. These limits cover tool calls through
all registered hostnames, loopback HTTP, the stdio bridge and chat proposals.
They apply to a single gateway process. They cannot coordinate separate
machines or independent installations.

| Setting | Initial value | Effect |
| --- | --- | --- |
| Active agents | 8 | Maximum number of different agent tokens holding a slot |
| Parallel tool calls | 8 | Maximum number of in-flight tool calls across all agents |
| Idle hold | 0 seconds | How long a token keeps its slot after its last call |
| Tunnel hostnames | 1 | How many HTTPS hostnames you can register under Connections |

**One agent** presets one token, one call and a 60-second idle hold. This
gives a client time to make a follow-up request without losing its turn.
Set the hold to zero for immediate handoff. If the same agent needs several
parallel calls, increase the call limit while keeping one active agent.
**Multiple agents** restores the shared defaults for agents, calls and hold.
Save the limits to apply them. Each numeric limit accepts 1–8, except the
idle hold which accepts 0–3,600 seconds.

A slot is acquired by a tool request, including one that queues an approval.
Connection setup, ping and discovery do not reserve a slot. A request over
the limit gets a busy tool error and should retry later. Slot checks happen
before an approved request can be consumed. Pending approvals stay bound
to the original token. Owner controls and independent background workflows
remain available.

Each token counts once even if several clients share it. Issue separate
tokens to enforce isolation. The slot can be released when idle, on token
expiry or revocation, on a limits change or on restart. A running call keeps
its slot until it finishes. Releasing a slot does not revoke a token. A
token with **No lease** still follows the concurrency settings.

```sh
anywheremcp limits --agents 1 --calls 1 --idle-seconds 60 --tunnels 2
anywheremcp tunnel --add https://work.example.org/mcp
anywheremcp tunnel --add https://lab.example.org/mcp
anywheremcp limits
anywheremcp release-slot 3
anywheremcp tunnel --remove https://lab.example.org/mcp
```

Replace 3 with the idle agent ID in the limits response. All registered
hostnames lead to the same workspace and share token policy. The first
one is displayed as the primary URL. Remove extra URLs before reducing the
hostname limit. Never use different hostnames as a tenant boundary.

## Bring a tunnel

For a self-hosted reverse tunnel using your own VPS, see
[Built-in reverse tunnel](tunnel.md). The relay accepts only the MCP paths and
never forwards the owner API; the manual and third-party routes below remain
supported.

![Earlier v1.0.0 console capture showing two registered routes to the same workspace](tunnels.png)

*Earlier v1.0.0 console capture; the current console manages the same tunnel
hostnames under **Connections**.*

1. Use a dedicated hostname. Point your proxy at the loopback MCP listener
   on the host. Route POST requests to `/mcp` and preserve the original Host,
   Authorization and Content-Type headers. Disable body and credential logs.
2. Open **Connections → Connect through a tunnel**. Choose a setup guide and
   enter the public URL, for example `https://dev.example.org/mcp`.
   The initial limit is one hostname on standard HTTPS. Saving registers
   that hostname locally. You must operate the proxy separately.
3. Issue a short-lived token with only `list_files` selected. Test a listing
   from the actual client and confirm that a request without a token gets
   HTTP 401. Confirm the public route cannot reach the owner console.
4. To disconnect, stop the tunnel, revoke its tokens and choose **Forget URL**.
   A proxy that rewrites Host to a loopback address could still reach the
   loopback route while running. Forgetting the URL alone cannot close it.

The CLI command `anywheremcp tunnel https://dev.example.org/mcp` replaces
the whole hostname list. Use `--add` to append or `anywheremcp tunnel off`
to clear the list. This setting overrides the initial
`public_host` in the host configuration.

### Tailscale Serve

Connect the gateway host and client to the same tailnet. Restrict access to
those devices in the tailnet policy. On a dedicated node, run
`tailscale serve --bg http://127.0.0.1:8931`. Append `/mcp` to the HTTPS
address it prints. Confirm the route with `tailscale serve status`.
A hosted assistant outside the tailnet cannot use that private route.

### Cloudflare Tunnel

In Zero Trust, create a tunnel and run its connector on the gateway host.
For the public hostname, select HTTP and enter `127.0.0.1:8931` as the
service. Leave the HTTP Host override empty and restrict the path to
`/mcp`. Use Access controls compatible with your MCP client. A client that
cannot supply additional Access headers may be unable to pass that layer.
The proxy operator can see requests after TLS termination.

## Scope and lifetime

```sh
anywheremcp issue reviewer --read-only --minutes 15 --tool list_files --tool git_status
anywheremcp issue builder --write --job lint --minutes 10
anywheremcp issue notes --read-only --no-lease --tool memory_search
```

Unscoped tokens follow global tool rules. A scope narrows the advertised
tools and enforces the same restriction on calls. Use individual job names
for executable grants. A previously issued grant follows the job name across
restarts, so revoke affected tokens before repurposing a name. Read-only
restrictions and Deny rules always apply. No lease removes the expiry time.
It does not remove authentication, revocation or per-call review.

## Preflight and revocation drill

Before exposing a gateway or pointing an agent at a real checkout, run this
drill on a disposable workspace or VM:

1. Run `anywheremcp doctor`. Both listeners are hard-coded to loopback; keep the
   owner API private and publish only `/mcp` through an approved HTTPS route.
2. Issue a short, read-only, single-tool token:
   ```sh
   anywheremcp issue drill --read-only --minutes 5 --tool list_files
   ```
3. Call `list_files` and confirm it works. Then revoke the token:
   ```sh
   anywheremcp revoke <agent-id>
   ```
4. Call the same tool again. It must fail with an unauthorized error. Check
   `anywheremcp logs` for the refusal.
5. Confirm the emergency stop: `anywheremcp kill-switch` revokes every token,
   pauses access, clears pending approvals and cuts the built-in tunnel.
   `anywheremcp unlock` leaves access paused until `anywheremcp resume`.

Do not enable write, job or desktop rules on a production checkout until this
drill passes. Rotate any token or channel credential that may have been
exposed, and review the [security boundaries](../SECURITY.md).

## Review writes and recover a file

Select **Activity → Enable recovery** before the write. This stores the
previous text of up to 20 successful gateway writes in the private database.
For a new file, the checkpoint records that the path did not previously exist.

In **Approvals**, compare the current and proposed versions, or inspect the
raw request including the expected revision. The write checks the revision
again when resumed. To undo it, select **Roll back** under **Activity**.
The gateway refuses to overwrite a different revision. Reverting a creation
removes that file. Recovery covers gateway writes only. It cannot undo Git,
a workflow or an external editor. Stop concurrent editors during recovery.

**Export activity** downloads recent run timings and audit events, optionally
filtered by the connection label and ID. The export contains no file contents
or tool arguments. Check labels before sharing it.

## Emergency stop

Choose **Kill switch** in the console header and confirm, or run
`anywheremcp kill-switch` on the host. The CLI applies the lock immediately.
The gateway records the lock in SQLite, revokes all agent tokens (including
no-lease tokens), expires open approvals, disables channels and native
connectors, and clears workflow schedules. It cancels running MCP handlers
and managed workflows and closes the virtual desktop. The owner key still
works locally. An ordinary restart does not remove the lock.

On Unix, cancellation targets the launched job's process group. On Windows
it targets the Job Object holding the launched job and its descendants. Docker
cleanup is best effort. A process that deliberately detached into another
group or job, a write already in progress, a provider request already sent or
an external deployment can still complete. Verify those systems directly.

1. Check **Activity**, inspect the host and stop the external tunnel as needed.
   Rotate any compromised provider secrets. If the owner key was exposed,
   stop the daemon and replace that key before continuing.
2. Select **Unlock gateway** or run `anywheremcp unlock`. Access stays paused.
3. Review policy, issue fresh credentials and update mapped OAuth and chat
   tokens. Choose **Resume** or run `anywheremcp resume` when ready.
4. Re-enable only the channels and native connectors you still need, and
   recreate the schedules you still want.

## Use an OAuth authorization server

AnywhereMCP can act as an OAuth resource server for one dedicated hostname,
one subject and one registered client. Your authorization server handles
authorization code flow, PKCE S256, exact redirect matching and revocation.
Configure a public client with those requirements, a resource audience of
`https://gateway.example.org/mcp` (or `https://gateway.example.org/mcp/{id}`
for a unique endpoint) and a scope named `mcp`. Give the gateway a separate
confidential client for token introspection. Dynamic client registration and
issuing tokens are outside the gateway.

Register the dedicated HTTPS route in **Connections**. In addition to
`POST /mcp`, forward `GET /.well-known/oauth-protected-resource/mcp` and
`GET /.well-known/oauth-protected-resource` to the MCP listener. If you use a
unique `/mcp/{id}` endpoint, forward `POST /mcp/{id}` and
`GET /.well-known/oauth-protected-resource/mcp/{id}` plus the root metadata
path instead. Preserve Host. Keep both the proxy and the issuer free of
Authorization header logs.

Set these variables in the protected environment of the gateway process.

| Variable | Example or source |
| --- | --- |
| `AMCP_OAUTH_HOST` | `gateway.example.org` |
| `AMCP_OAUTH_ISSUER` | `https://id.example.org/realms/team` |
| `AMCP_OAUTH_INTROSPECTION` | An RFC 7662 endpoint on the same origin as the issuer |
| `AMCP_OAUTH_USER` and `AMCP_OAUTH_PASSWORD` | Credentials for HTTP Basic introspection |
| `AMCP_OAUTH_SUBJECT` and `AMCP_OAUTH_CLIENT_ID` | Exact allowed `sub` and `client_id` |
| `AMCP_OAUTH_AGENT_TOKEN` | A dedicated local agent token with the smallest necessary grant |

After restart, an unauthenticated request to the dedicated host gets HTTP 401
with a metadata URL. The gateway checks each external token with the issuer.
It requires `active=true`, the exact issuer, subject, client ID, resource
audience, `mcp` scope, Bearer type, valid expiry and any supplied `nbf`.
A 64-character hex value is reserved for local keys and never forwarded.
Tokens from an issuer using that format are incompatible. Use HTTPS outside
loopback and give the issuer access tokens of a different format.

The mapped local agent controls tool scope, review, expiry, revocation and
concurrency. Multiple external sessions for that identity share one agent
slot. Never share the local mapping credential. It can still authenticate
directly on loopback and ordinary Bearer routes. Check discovery and
introspection with the actual issuer before granting workspace access.
