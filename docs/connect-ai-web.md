# Connect a hosted AI web app

This guide is for someone who wants a hosted AI assistant on the web to use a
workspace on their own computer without an IDE agent or a terminal on the AI
side. The gateway and workspace stay on the personal computer. A public HTTPS
door is needed because a home computer behind NAT cannot accept incoming
connections directly.

Use the **Connect AI web** panel at the top of **Connections** in the desktop
console. It walks through three steps and can test the public endpoint before
you paste anything into the AI web app.

## What the wizard creates

1. **Safe access**: a read-only connection named `AI web` for 60 minutes. It
   can call `list_files` and `read_file` only. Write tools, jobs, virtual
   desktop and owner controls stay blocked. Revoke it from the same panel or
   under **Connections -> Active connections**.
2. **A public HTTPS door**: your own relay, a temporary Cloudflare Quick
   Tunnel, or an existing HTTPS URL that you already operate.
3. **A public endpoint test**: checks that the public `/mcp` route rejects a
   request without a token, accepts the connection token for `tools/list`, does
   not expose `/api/state`, and serves OAuth metadata when selected.

The owner API stays on loopback. Never publish port 8932 or `/api/*`.

## Option 1: your own relay (VPS or public computer)

This is the self-hosted path with no Tailscale or Cloudflare dependency. Run
the relay on a VPS or on any computer with a public IP, a DNS name and an open
port 443. The personal computer runs the gateway and connects outbound to the
relay.

1. Point a DNS name such as `mcp.example.org` at the relay server and allow TCP
   80 and 443.
2. In **Connections -> Connect AI web**, choose **My own relay**, enter the
   hostname and an email for the TLS certificate, then copy the displayed
   command to the relay server:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host mcp.example.org --email you@example.org
   ```

   The installer installs or downloads the `anywheremcp` binary, requests a
   Let's Encrypt certificate with Certbot, opens ufw ports when ufw is active,
   writes a hardened systemd unit, starts the relay, and prints one pairing
   invite. It requires a binary with `tunnel serve` (v2.1.0 or newer, or a
   `main` build). Use `--binary /path/to/anywheremcp` to install a local build
   on a machine that already has one. The invite is kept in memory under
   `/run/anywheremcp-tunnel/relay.log` only until the installer reads it, then
   the log is cleared.
3. Paste the one-time `anywheremcp://tunnel?...` invite into the wizard and
   choose **Connect this computer**. The gateway stores the saved credential in
   private `tunnel.toml` and reconnects automatically after a restart.
4. The wizard shows the public endpoint, for example
   `https://mcp.example.org/mcp`. Copy the URL and the `Authorization` header
   into the AI web app, then choose **Test public endpoint**.

The CLI equivalent is in [Built-in reverse tunnel](tunnel.md). The relay
installer does not run on non-systemd systems; use `anywheremcp tunnel serve`
under your own service manager there. Certificate renewal restarts the relay
through the installed Certbot deploy hook. Remove the service with
`sudo sh install-relay.sh --remove`.

## Option 2: Cloudflare Quick Tunnel (temporary)

Choose **Cloudflare Quick Tunnel** in the wizard when you want a short trial
without a VPS. This path sends traffic through Cloudflare and the URL changes
when the command restarts.

1. Install `cloudflared` from Cloudflare on the computer that runs the gateway.
2. Run the command shown by the wizard:

   ```sh
   cloudflared tunnel --url http://127.0.0.1:8931
   ```

3. Copy the printed `https://....trycloudflare.com` address, append `/mcp`,
   paste it into the **Public MCP URL** field and choose **Save public URL**.
4. Continue with the same AI web settings and **Test public endpoint**.

Cloudflare Quick Tunnel is labelled temporary on purpose. For an always-on
hostname, use a named Cloudflare Tunnel with your own domain, or use Option 1.
If Cloudflare Access is enabled, confirm that the AI web client can send the
required Access headers or service token; otherwise Access will block it even
when the AnywhereMCP token is valid.

## Option 3: existing HTTPS URL

Choose **Existing HTTPS URL** when you already have a reverse proxy, Tailscale
Serve, or a named Cloudflare Tunnel. Forward `POST /mcp` to
`http://127.0.0.1:8931`, preserve the original `Host` and `Authorization`
headers, and never forward the owner port. Add the two OAuth metadata paths
when the AI web client uses OAuth. Then register the URL in the wizard and run
the public endpoint test. Setup commands for Tailscale Serve and named
Cloudflare Tunnel are in [Connect a client](access.md).

Tailscale Serve is private to devices in your tailnet. A hosted AI web server
outside your tailnet cannot reach a Serve-only address. Use Option 1, Option 2,
or a named Cloudflare Tunnel for hosted AI web services.

## Add the endpoint to the AI web app

In the hosted assistant, look for **MCP**, **Custom connector**, **Remote MCP
server** or **Streamable HTTP** and enter:

```text
Transport: Streamable HTTP
URL: https://mcp.example.org/mcp
Header: Authorization: Bearer <connection token>
```

Use the connection token from the wizard, never the owner key. The token is
shown only in that session; create a new connection if you close the panel
before copying it. For an always-on setup, create a longer lease under
**Connections -> Add connection** after the trial works.

Many hosted AI web services require OAuth instead of a static Authorization
header. AnywhereMCP can act as an OAuth resource server for one hostname. Tick
**This AI web app uses OAuth** in the wizard, enter the issuer URL,
introspection URL, client ID, client secret, introspection user and allowed
subject, then choose **Save OAuth settings**. The wizard uses the safe access
token as the mapped local agent, writes the eight `AMCP_OAUTH_*` entries to
private `service.env` through the additive `oauth_config` operation, and
applies the resource server immediately without a restart. Forward both
`/.well-known/oauth-protected-resource/mcp` and
`/.well-known/oauth-protected-resource` to the MCP listener; the built-in
relay already forwards those paths. Then run **Test public endpoint** to check
the metadata routes. The CLI and manual `AMCP_OAUTH_*` configuration remain
documented in [Connect a client](access.md).

## Troubleshooting

| Symptom | Check |
| --- | --- |
| The public URL does not connect | DNS must point to the relay, TCP 443 must be open, and the relay service must be active (`systemctl status anywheremcp-tunnel`) |
| The public test cannot reach the endpoint | Confirm the relay or tunnel is running and the URL ends in `/mcp` |
| The test says the endpoint accepted a request without a token | The proxy or service is not the AnywhereMCP MCP listener; check where port 443 or the tunnel points |
| The test says `/api/state` is not 404 | The public route may be pointing at the owner port 8932 instead of the MCP port 8931; stop the route and fix it before continuing |
| The token check fails | Use the connection token from the wizard, not the owner key; create fresh access if it expired or was revoked |
| The AI web app cannot send the Authorization header | Use the OAuth setup, or choose an AI client that supports custom headers |
| OAuth metadata check fails | Forward `/.well-known/oauth-protected-resource/mcp` and `/.well-known/oauth-protected-resource` to the MCP listener |
| Tunnel disconnects after a gateway restart | Turn off the emergency lock, then choose **Reconnect** or run `anywheremcp tunnel connect` |

Choose **Disconnect access** in the wizard when finished. It stops the built-in
tunnel, removes a saved public URL, and revokes the AI web token. The red
**Kill switch** also cuts the built-in tunnel and revokes every token.
