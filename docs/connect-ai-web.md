# Connect a hosted AI web app

This guide is for someone who wants a hosted AI assistant on the web to use a
workspace on their own computer without an IDE agent or a terminal on the AI
side. The gateway and workspace stay on the personal computer. A public HTTPS
door is needed because a home computer behind NAT cannot accept incoming
connections directly.

Open **Connections** in the desktop console and use the **Connect AI web**
panel. The default path is one click: it creates a persistent read-only token
and starts a temporary public Quick Tunnel automatically. Choose a provider in
**Tunnel provider**: Cloudflare Quick Tunnel (default), localhost.run over
OpenSSH, Pinggy over OpenSSH, or your **Built-in reverse tunnel (own relay)**
once it is configured below. No account and no domain are required for the
three Quick Tunnel providers.

## Default: automatic Quick Tunnel

1. Pick a **Tunnel provider** if you do not want Cloudflare.
2. Click **Activate AI web access**.
3. The panel creates a read-only token named `AI web` with access to
   `list_files` and `read_file` only. The token has no expiry and stays the same
   across restarts until you revoke or rotate it.
4. The gateway starts the selected provider helper and exposes
   `127.0.0.1:8931`: Cloudflare downloads a pinned, checksum-verified
   `cloudflared` helper into its private state directory, while localhost.run
   and Pinggy use the computer's OpenSSH client (`ssh`). Pinggy generates a
   dedicated private key under the state directory and adds it to a private
   `quick_known_hosts` file; localhost.run connects with `nokey@localhost.run`.
5. The panel shows the public URL with a path unique to that connection, for
   example `https://random-words.trycloudflare.com/mcp/13`, and the
   `Authorization: Bearer <token>` header. The legacy `/mcp` path still accepts
   any valid token, while `/mcp/{id}` requires that connection's own token.
   OAuth clients can use `/mcp` or the same unique `/mcp/{id}` path; a reverse
   proxy must also forward the matching
   `/.well-known/oauth-protected-resource/mcp/{id}` metadata path. For the
   built-in reverse tunnel, update the relay binary to this version so it
   forwards `/mcp/{id}`; older relays still work with `/mcp`. Copy both into
   the AI web app and optionally choose **Test public endpoint**.
6. Use **Turn public access off** to stop the tunnel without revoking the token.
   Use **Revoke access** to stop the tunnel, remove its hostname, clear OAuth and
   revoke the `AI web` token.

Quick Tunnel properties:

- All three providers use a third-party network. No account or user domain is
  needed, but the public URL is temporary and changes when the tunnel is turned
  back on or the gateway restarts. The token stays the same until revoked.
- **Cloudflare Quick Tunnel** uses Cloudflare's network and downloads its own
  helper. **localhost.run** uses OpenSSH and free addresses rotate and share
  bandwidth. **Pinggy** uses OpenSSH with an automatically generated local key;
  free Pinggy tunnels expire after 60 minutes. The panel disables a provider
  when OpenSSH (`ssh`, and `ssh-keygen` for Pinggy) is missing on the computer.
  Turn public access off before changing provider.
- After a restart the panel shows the active token status but does not reveal
  the token again for security. If you need a fresh copy, choose **Rotate
  token**; the public URL stays the same during rotation.
- **Only one active AI connection at a time** switches concurrency limits
  between one active agent and one call (60 second idle hold) and the default
  8 agents and 8 calls. The token is unchanged.
- **Test public endpoint** checks a Quick Tunnel hostname through Cloudflare DNS
  over HTTPS, so a local router or ISP resolver that blocks or lags behind
  `trycloudflare.com` does not hide a working tunnel. If a browser on the same
  computer still cannot open the URL, use a different DNS resolver on that
  computer; a hosted AI web service on another network can still reach it.
- The owner API stays on loopback and is never tunneled. Only the MCP listener
  is published.

The gateway also accepts a provider field in private `quick.toml` for a future
managed AnywhereMCP relay provider. The Cloudflare provider is the automatic
provider shipped now.

## Advanced options

Open **Advanced options** in the panel for manual paths.

### Built-in reverse tunnel (own relay)

This is the self-hosted path: the built-in AnywhereMCP relay, not OpenSSH,
Tailscale or Cloudflare. Run the relay on a VPS or any computer with a public
IP, a DNS name and an open port 443. The personal computer runs the gateway and
connects outbound to the relay. No OpenSSH client is needed on the personal
computer.

1. Point a DNS name such as `mcp.example.org` at the relay server and allow TCP
   80 and 443.
2. Copy the installer command shown in the panel to the relay server:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host mcp.example.org --email you@example.org
   ```

   The installer installs or downloads the `anywheremcp` binary, requests a
   Let's Encrypt certificate with Certbot, opens ufw ports when ufw is active,
   writes a hardened systemd unit, starts the relay, and prints one pairing
   invite. It requires a binary with `tunnel serve` (v2.1.0 or newer, or a
   `main` build). Use `--binary /path/to/anywheremcp` to install a local build.
   The invite is kept in runtime memory under `/run/anywheremcp-tunnel/` only
   until the installer reads it, then the log is cleared.
3. Paste the one-time `anywheremcp://tunnel?...` invite into the advanced field
   and choose **Connect this computer**. The gateway stores the saved credential
   in private `tunnel.toml` and reconnects automatically after a restart.
4. Run **Test public endpoint** and use the same token and header in the AI web
   app. OAuth settings in the advanced panel work with this stable hostname.

The CLI equivalent is in [Built-in reverse tunnel](tunnel.md). The relay
installer does not run on non-systemd systems; use `anywheremcp tunnel serve`
under your own service manager there. Certificate renewal restarts the relay
through the installed Certbot deploy hook. Remove the service with
`sudo sh install-relay.sh --remove`.

### Existing HTTPS URL

Use a reverse proxy, Tailscale Serve, or a named Cloudflare Tunnel that already
forwards `POST /mcp` to `http://127.0.0.1:8931`. Preserve the original `Host`
and `Authorization` headers, never forward the owner port, and register the URL
under **Connections** using the tunnel controls below the panel. Add the OAuth
metadata paths for the endpoint you use when the AI web client uses OAuth.
Setup commands for
Tailscale Serve and named Cloudflare Tunnel are in
[Connect a client](access.md).

Tailscale Serve is private to devices in your tailnet. A hosted AI web server
outside your tailnet cannot reach a Serve-only address. Use the automatic Quick
Tunnel, a named Cloudflare Tunnel, or your own relay for hosted AI web
services.

### OAuth settings

Many hosted AI web services require OAuth instead of a static Authorization
header. AnywhereMCP can act as an OAuth resource server for one hostname. In
the advanced OAuth section enter the issuer URL, introspection URL, client ID,
client secret, introspection user and allowed subject, then choose **Save OAuth
settings**. The wizard uses the active `AI web` token as the mapped local
agent, writes the eight `AMCP_OAUTH_*` entries to private `service.env` through
the additive `oauth_config` operation, and applies the resource server
immediately without a restart.

OAuth needs a stable hostname. Cloudflare Quick Tunnel URLs change on restart,
so use OAuth with your own relay or a named tunnel, or re-save OAuth after the
Quick Tunnel hostname changes. Forward the metadata paths for the endpoint you
use: `/.well-known/oauth-protected-resource/mcp` and
`/.well-known/oauth-protected-resource` for `/mcp`, or
`/.well-known/oauth-protected-resource/mcp/{id}` plus the root metadata path
for `/mcp/{id}`. Then run **Test public endpoint** to check the metadata
routes. Manual `AMCP_OAUTH_*`
configuration is documented in [Connect a client](access.md).

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Quick Tunnel does not start | Check internet access; the first start downloads the pinned `cloudflared` helper. Check the error shown in the panel |
| The public URL does not connect | Wait a few seconds after the URL appears, confirm the URL ends in `/mcp`, and retry **Test public endpoint** |
| The test cannot reach the endpoint | Quick Tunnel may not be reachable yet, or the helper failed; wait a few seconds, retry **Test public endpoint**, or turn public access off and on again. The test already falls back to Cloudflare DNS for `trycloudflare.com` hostnames |
| The test says the endpoint accepted a request without a token | The public URL is not pointing at the AnywhereMCP MCP listener; stop the tunnel and start it again |
| The test says `/api/state` is not 404 | The public route points at the owner port 8932 instead of the MCP port 8931; fix the route immediately |
| The AI web app rejected the token after restart | The token stays valid after restart; confirm the URL was updated to the new Quick Tunnel URL |
| I lost the token after restart | Choose **Rotate token** to issue a new copy; the public URL stays the same |
| OAuth metadata fails | OAuth needs a stable hostname; use the own relay path or update the OAuth hostname after a Quick Tunnel restart |
| The public URL changed | Quick Tunnel is temporary by design; turn it off and on, then update the URL in the AI web app |
| A provider is disabled in the list | Install OpenSSH so `ssh` (and `ssh-keygen` for Pinggy) is in PATH, then refresh the panel |
| Pinggy stopped after an hour | Free Pinggy tunnels expire after 60 minutes; activate again or choose another provider |

Choose **Revoke access** when finished. It stops the tunnel, removes public
URLs, clears OAuth for the managed access, removes the dedicated SSH key and
known-hosts files, and revokes the `AI web` token. The saved Built-in reverse
tunnel pairing is kept so you can reconnect without reinstalling the relay. The
red **Kill switch** also cuts the Quick Tunnel and revokes every token.
