# AnywhereMCP install guide for AI agents

This file is a step-by-step setup guide for coding agents such as Cline. Follow the steps in order. Stop and ask the user before changing anything outside the trial directory, before exposing a real checkout, or before approving any write or executable tool.

## What you are installing

AnywhereMCP is a self-hosted MCP gateway written in Rust. It runs on the machine that holds the checkout (desktop, dev server or VPS) and exposes MCP over Streamable HTTP at `http://127.0.0.1:8931/mcp`, plus a local stdio bridge. The owner controls it from the Svelte console inside the Tauri desktop app under `desktop/` (source preview on main) or the CLI. The released `v1.0.2` gateway still serves its browser console at `http://127.0.0.1:8932/`; the v2 gateway on main serves only `/mcp` and the loopback owner API.

Both listeners bind to loopback by default. Remote clients need an HTTPS tunnel or reverse proxy that the user operates. The project runs no public relay.

## Requirements

- Node.js 18 or newer on Windows x86-64, macOS Apple Silicon or Intel, or Linux x86-64 or ARM64 for the npm wrapper, or
- Linux x86-64 with glibc 2.39 or newer for the one-line installer or release bundle, or
- Windows x86-64, macOS Apple Silicon or Intel, or Linux ARM64 using the release binary from GitHub Releases `v1.0.2` or newer, or
- Any platform with current stable Rust and a C compiler for bundled SQLite to build the gateway from source (Node.js 24 with npm is only needed to build the desktop console in `web/`).
- The user must be able to run `anywheremcp admin-key` or open the local console. Never ask the user to paste the owner key into chat or into an MCP client configuration.

## 1. Install the binary

Any supported platform with Node.js 18 or newer (npm wrapper; downloads the release binary for your OS and CPU and verifies its SHA-256):

```sh
npm i -g anywheremcp
```

Linux x86-64 without Node.js:

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

The script downloads the release bundle, verifies its SHA-256 against the release manifest and installs `anywheremcp` into `~/.local/bin`. Make sure `~/.local/bin` is on `PATH`.

Windows x86-64, macOS Apple Silicon or Intel, and Linux ARM64 without Node.js: download the matching `AnywhereMCP-1.0.2-<platform>` file from GitHub Releases (`v1.0.2` or newer) and verify its SHA-256 against `AnywhereMCP-1.0.2-SHA256SUMS.txt`.

Other platforms, build the gateway from source:

```sh
cargo build --locked --release
```

The binary is `target/release/anywheremcp` (`anywheremcp.exe` on Windows). The v2 gateway serves no web assets and needs no Node.js process. To build the desktop console too, run `npm ci --prefix web`, `npm run build --prefix web`, then `cargo build --manifest-path desktop/src-tauri/Cargo.toml --release --locked`.

Confirm the install:

```sh
anywheremcp --version
```

## 2. Initialize a workspace and start the gateway

Use a fresh directory for the first trial. Ask the user which directory they want to expose; the trial below uses `$HOME/anywheremcp-trial`.

```sh
mkdir -p "$HOME/anywheremcp-trial"
echo 'Hello from the workspace' > "$HOME/anywheremcp-trial/hello.txt"
anywheremcp init "$HOME/anywheremcp-trial"
```

Start the gateway so it keeps running in the background (a separate terminal or the user's service manager):

```sh
anywheremcp start
```

On `v1.0.2`, `start` prints the console URL `http://127.0.0.1:8932/` and opens it when a terminal is attached. On the v2 gateway from main, `start` prints the owner API URL `http://127.0.0.1:8932/api` and opens no browser; the desktop app is the console. State lives in `~/.anywheremcp` unless `AMCP_HOME` is set. `--no-dashboard` stays accepted as a no-op alias for existing scripts; headless machines are administered through the CLI or the loopback owner API.

## 3. Issue an agent token with the smallest scope

Preferred for the trial: issue a short-lived read-only token for one or two tools.

```sh
anywheremcp issue reviewer --read-only --minutes 15 --tool list_files --tool read_file
```

The command prints a JSON object with `token`, `id` and `expires`. Copy only the `token` value into the client configuration in the next step. Do not echo it into logs, chat or commits.

Alternative: in the `v1.0.2` browser console the owner signs in with the owner key from `anywheremcp admin-key`; the desktop preview opens already signed in. The owner opens Connections, adds an agent with read-only access and copies the token while it is visible.

The owner key is only for the local console and CLI. Never put it in MCP client settings.

## 4. Connect the MCP client

### Cline (remote Streamable HTTP)

Add this server to `cline_mcp_settings.json` (in the Cline panel: MCP Servers -> Configure -> Configure MCP Servers), replacing `<AGENT_TOKEN>` with the token from step 3:

```json
{
  "mcpServers": {
    "anywheremcp": {
      "type": "streamableHttp",
      "url": "http://127.0.0.1:8931/mcp",
      "headers": {
        "Authorization": "Bearer <AGENT_TOKEN>"
      },
      "disabled": false,
      "autoApprove": []
    }
  }
}
```

Set `"type": "streamableHttp"` explicitly; without it Cline falls back to legacy SSE. Keep `autoApprove` empty so the user reviews sensitive calls. Cline 3.x also accepts the nested shape that `cline mcp add` writes, with the transport details under `"transport": { "type": "streamableHttp", "url": "...", "headers": { ... } }`. Either shape works.

Equivalent command when the Cline CLI is installed:

```sh
cline mcp add anywheremcp http://127.0.0.1:8931/mcp --transport http --header "Authorization: Bearer <AGENT_TOKEN>" --yes
```

### Local stdio client

Run the bridge with the same `AMCP_HOME` as the daemon and the agent token in `AMCP_TOKEN`:

```json
{
  "mcpServers": {
    "anywheremcp": {
      "command": "anywheremcp",
      "args": ["stdio"],
      "env": {
        "AMCP_HOME": "/home/<user>/.anywheremcp",
        "AMCP_TOKEN": "<AGENT_TOKEN>"
      }
    }
  }
}
```

## 5. Test the connection and approve a request

1. Ask the agent to call `read_file` with `{"path":"hello.txt"}`.
2. The request waits for a human decision. Ask the user to approve it in the console (Approvals -> Approve once), or list pending requests with `anywheremcp approvals` and approve with `anywheremcp approve <request-id>`.
3. Have the agent call `approval_resume` with the returned request ID. The result includes the file text and its SHA-256 revision.
4. When finished, have the owner revoke the token with `anywheremcp revoke <agent-id>` or in the console, then stop the gateway with Ctrl+C.

## Verify

```sh
anywheremcp status
anywheremcp approvals
```

## Stop and clean up

- Stop the gateway with Ctrl+C or the service manager.
- Revoke test tokens with `anywheremcp revoke <agent-id>`.
- Remove the trial directory and, if the trial is no longer needed, the state directory `~/.anywheremcp`.

## Remote access (optional)

Remote web assistants need an HTTPS endpoint the user controls in front of the loopback listener on port 8931. Use the user's own tunnel or reverse proxy, or the built-in reverse tunnel (`anywheremcp tunnel serve` on a VPS and `anywheremcp tunnel connect` from the gateway), register the public hostname with `anywheremcp tunnel https://dev.example.org/mcp`, and keep the owner console on loopback. See [docs/access.md](docs/access.md), [docs/tunnel.md](docs/tunnel.md) and [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## Safety rules for the installing agent

- Never enable auto-approval for write, job or shell tools. Executable jobs start denied until the owner registers a fixed command.
- Never request, echo or store the owner key. It stays with the user.
- Do not expose the console or MCP port to the public internet.
- Keep the trial workspace separate from real checkouts until the user explicitly approves a real workspace.
- Report exact errors to the user instead of guessing.

Docs: https://farrashaykar.github.io/AnywhereMCP/ and https://github.com/farrashaykar/AnywhereMCP/blob/main/README.md
