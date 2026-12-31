<h1 align="center">AnywhereMCP</h1>

<p align="center">
  <img src="docs/logo-400.png" alt="AnywhereMCP logo" width="150" height="150">
</p>

<p align="center">
  <strong>Code from anywhere. Stay in control.</strong>
</p>

<p align="center">
  A self-hosted MCP gateway for remote AI assistants. Each client gets its own scoped token, tool rules decide what runs directly or waits for the owner, and your checkout never leaves the host.
</p>

<p align="center">
  <a href="https://github.com/farrashaykar/AnywhereMCP/actions/workflows/checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/farrashaykar/AnywhereMCP/checks.yml?branch=main&style=flat-square&label=checks&logo=github" alt="Checks status"></a>
  <a href="https://github.com/farrashaykar/AnywhereMCP/releases"><img src="https://img.shields.io/github/v/release/farrashaykar/AnywhereMCP?style=flat-square&label=release&color=4f8cff" alt="Latest release"></a>
  <a href="https://github.com/farrashaykar/AnywhereMCP/stargazers"><img src="https://img.shields.io/github/stars/farrashaykar/AnywhereMCP?style=flat-square&label=stars&color=4f8cff" alt="GitHub stars"></a>
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/v/anywheremcp?style=flat-square&label=npm&color=cb3837&logo=npm" alt="npm package"></a>
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/dm/anywheremcp?style=flat-square&label=downloads&color=cb3837&logo=npm" alt="npm downloads"></a>
  <a href="https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.farrashaykar%2Fanywheremcp"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fregistry.modelcontextprotocol.io%2Fv0.1%2Fservers%2Fio.github.farrashaykar%252Fanywheremcp%2Fversions%2Flatest&query=%24.server.version&label=MCP%20Registry&color=4f8cff&style=flat-square" alt="MCP Registry version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/farrashaykar/AnywhereMCP?style=flat-square&label=license&color=1a7f5a" alt="MIT license"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-stable-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust stable"></a>
</p>

<p align="center">
  <a href="https://mcpservers.org/servers/farrashaykar/anywheremcp"><img src="https://mcpservers.org/badge.svg" alt="Listed on mcpservers.org"></a>
  <a href="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP"><img src="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP/badges/score.svg" alt="AnywhereMCP on Glama"></a>
  <a href="https://toolindex.org/tools/anywheremcp/"><img src="https://toolindex.org/badges/anywheremcp.svg" alt="Listed in ToolIndex" height="20" width="156"></a>
  <a href="https://mcptoplist.com/server/io.github.farrashaykar%2Fanywheremcp"><img src="https://mcptoplist.com/badge/io.github.farrashaykar%2Fanywheremcp.svg" alt="MCP Toplist: Top 5% of MCP servers"></a>
  <a href="https://aihot0818.com/tool/farrashaykar-anywheremcp/?ref=badge"><img src="https://img.shields.io/badge/Featured%20on-AI%20Hot%20List-6366f1?style=flat-square&labelColor=111827" alt="Featured on AI Hot List"></a>
  <a href="https://upstar.dev/r/farrashaykar/AnywhereMCP"><img src="https://upstar.dev/badge/farrashaykar/AnywhereMCP.svg" alt="Upstar: stars gained this week" height="20"></a>
  <a href="https://trendoday.com/github/repo/farrashaykar/anywheremcp"><img src="https://trendoday.com/badge/github/repo/farrashaykar/anywheremcp.svg?size=s&style=flat" alt="Trendoday: best rank #21 on Rising, 26 Dec 2026" height="20"></a>
</p>

<p align="center">
  <strong>English</strong> | <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center">
  <img src="docs/overview.png" alt="AnywhereMCP console overview with a pending write request, diff preview, recent runs, gateway facts and access posture" width="100%">
</p>

> [!IMPORTANT]
> The v2.0.0 branch removes the browser-served console, PWA and Python tray. The gateway serves only `/mcp` and the loopback owner API; the Svelte owner console runs inside the desktop app under `desktop/`. The live `v1.0.2` npm and release packages still include the older browser console until the v2.0.0 beta ships.

## Why AnywhereMCP

Remote assistants are useful until they need your checkout. Giving a hosted agent a shell on your laptop is not a trade most people want to make. AnywhereMCP puts a narrow, auditable gate in front of the workspace instead: a token per client, explicit tool rules, human approval when a rule asks, and a record of what happened.

- [Getting started without a developer background](docs/getting-started.md): plain steps for install, the first connection, client settings, approvals and troubleshooting. Also available in [Bahasa Indonesia](docs/getting-started.id.md).
- [Repository audit](docs/AUDIT.md): feature inventory, gaps and fixes landed since the baseline.
- [Architecture](docs/ARCHITECTURE.md): trust boundaries and data flow.
- [Competitor analysis](docs/COMPETITOR-ANALYSIS.md): official-source comparison with Obot, Docker MCP Gateway, IBM ContextForge, Bifrost and Composio.
- [Evaluation](docs/EVALUATION.md): measured numbers tied to commits and CI runs, with raw JSON under `docs/evaluation/`. Weak numbers stay in the table; the fix goes into the product or the test.

## Tested in the open

| Evidence | What it proves | Raw source |
| --- | --- | --- |
| Live gateway trial, Windows 10 (i3-7020U, 7.9 GB RAM), 2026-12-29 | 25/25 checks passed: token creation, default Allow/Ask/Deny rules, approval and rejection, write preview and restore, policy change, pause and resume, kill switch and unlock, workspace unchanged | [Checklist](docs/evaluation/2026-12-29-live-windows.md) |
| Automated Checks run `52578078454` (Linux verify, `dfc4a89`) | 41 Rust unit tests, 20 integration tests and the new reverse tunnel test passed; the console channel test passed too. The tunnel test covers real TLS relay and gateway as two processes: pairing, public tool call, approval resume, owner API 404, pairing replay refusal, relay restart reconnect, kill switch cut, disconnect and forget | `tests/tunnel.py`, `tests/integration.py`, `tests/clients.py` |
| Console channel setup | Telegram, WhatsApp, webhook and ntfy fields can be filled in **Approvals → Channels**; values go to private `service.env`, are never returned to the console, bad fields are rejected, and clear disables the channel. Covered by `test_channel_config_saved_privately` and the Playwright channel test in run `52578078454` | `tests/integration.py`, `tests/clients.py` |
| Evaluation suite | Startup, tool latency, concurrency and memory tied to commits and CI runs; weak numbers stay in the table | [Evaluation](docs/EVALUATION.md), raw JSON in `docs/evaluation/` |
| Security review checklist | Loopback owner API, private key modes, CSP and navigation, tray and IPC allowlists, spawn rules, tunnel boundaries | [SECURITY.md](SECURITY.md) |

## How a request is decided

<p align="center">
  <img src="docs/decision-flow.svg" alt="Flow diagram: an AI client sends a tool call with a Bearer token, the gateway checks token, scope and policy, then allows the workspace tool, asks the owner for approval, or denies the call, and records the outcome in the audit ledger" width="100%">
</p>

Every call carries an agent token. The gateway checks the token lease, the connection scope and the tool rule before anything runs. `Allow` runs directly, `Ask` waits for one owner decision, and `Deny` stops before a side effect. The same decision is visible in the console, CLI and enabled approval channels.

## What you get

| Area | What it does | Start here |
| --- | --- | --- |
| Scoped access | Per-client Bearer tokens with lifetime, access mode, tool or job scope, shared limits and concurrency caps. Executable jobs start denied until the owner registers a fixed command and changes its rule. | [Access and approvals](docs/access.md) |
| Owner approvals | Requests marked Ask wait in the console or CLI, or arrive through Telegram, WhatsApp Business, a signed webhook or ntfy. The first decision wins. An agent cannot approve its own request. | [Approval channels](docs/approvals.md) |
| Memory across sessions | Notes and handoffs live in a private SQLite database with keyword, semantic or hybrid search and optional local models. Chat stays in the desktop console. | [Models and memory](docs/models.md) |
| Jobs and integrations | Ordered jobs on manual or interval schedules, narrow SQLite or repository connectors, a Rust SDK, fixed HTTP adapters and an optional Linux virtual desktop. | [Jobs and workflows](docs/workflows.md), [Connectors](docs/integrations.md) |

## Install

| Platform | Path | Notes |
| --- | --- | --- |
| Linux x86-64 | One-line installer, release bundle or npm | Live in `v1.0.2`. glibc 2.39 or newer, SHA-256 verified |
| Windows x86-64, macOS (Apple Silicon and Intel), Linux ARM64 | npm, release binary or build from source | Release assets in `v1.0.2`; source builds tested in CI across five targets |

### npm (any supported platform)

```sh
npm i -g anywheremcp
```

The `anywheremcp` wrapper (Node.js 18 or newer) downloads the verified release binary for Windows x86-64, macOS Apple Silicon, macOS Intel, Linux x86-64 or Linux ARM64, checks its SHA-256 against the release manifest and activates it. The gateway itself is a native binary; Node.js is needed only for the installer. `--no-dashboard` is accepted as a no-op alias for existing scripts; the v2.0.0 gateway never serves a browser dashboard.

### Linux x86-64

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

The script downloads the latest release bundle, verifies its SHA-256 against the release manifest and installs `anywheremcp` into `~/.local/bin`. Add that directory to `PATH` if needed. No Node.js process runs at runtime. Release `v1.0.2` still embeds the browser console; v2.0.0 source builds serve only the MCP and owner APIs. Rollback and systemd setup are in [Linux installation](docs/linux.md).

Prefer a manual download? Take the bundle from [Releases](https://github.com/farrashaykar/AnywhereMCP/releases/latest), verify the signed manifest with the steps in [Linux installation](docs/linux.md), then run `./install.sh` from the extracted bundle.

### Build from source

The gateway needs current stable Rust with Cargo and a C compiler for bundled SQLite. Node.js 24 with npm is only needed to build the Svelte desktop console in `web/`.

```sh
cargo build --locked --release
```

The binary is `target/release/anywheremcp` (or `anywheremcp.exe` on Windows). To build the Tauri desktop app too:

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --manifest-path desktop/src-tauri/Cargo.toml --release --locked
```

Desktop build notes are in [desktop/README.md](desktop/README.md). Local checks are in [CONTRIBUTING.md](CONTRIBUTING.md); the CI matrix is in [compatibility](docs/COMPATIBILITY.md).

## Quickstart

> [!TIP]
> Use a fresh directory for the trial, and keep the first run on a disposable checkout.

```sh
mkdir -p "$HOME/anywheremcp-trial"
echo 'Hello from the workspace' > "$HOME/anywheremcp-trial/hello.txt"
anywheremcp init "$HOME/anywheremcp-trial"
anywheremcp start
```

`start` prints the owner API URL (`http://127.0.0.1:8932/api`) and opens no browser. In a second terminal, print the owner key and issue a trial token:

```sh
anywheremcp admin-key
anywheremcp issue trial --read-only --minutes 60
```

1. Copy the token printed by `issue`. It is shown once. The owner key is the single line of `admin.key` in the default state directory `~/.anywheremcp`; keep it out of client settings.
2. In a client that supports Streamable HTTP and Bearer credentials, set the endpoint to `http://127.0.0.1:8931/mcp` and send the agent token in the `Authorization` header.
3. Ask the client to call `read_file` with `{"path":"hello.txt"}`. In the terminal, run `anywheremcp approvals`, then `anywheremcp approve <request-id>`.
4. Have the same agent call `approval_resume` with the returned request ID. The result includes the file text and its SHA-256 revision.
5. Run `anywheremcp revoke <agent-id>` and stop the gateway with Ctrl+C.

The desktop console opens already signed in from `admin.key` once built; see [desktop/README.md](desktop/README.md). The gateway serves no browser console in v2.0.0.

For a local stdio client, run the same binary with the argument `stdio`, the same `AMCP_HOME` and the agent token in `AMCP_TOKEN`. The daemon must already be running. `--no-dashboard` remains accepted as a no-op alias for scripts.

## Use it

### Desktop console

The owner console is the Tauri desktop app under `desktop/`. It covers Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity and Settings. **Pause access** blocks new calls and clears approvals. The **kill switch** revokes every token, cancels managed jobs, stops the virtual desktop and disables schedules, channels and native connectors. The lock persists across restart. Recovery steps are in [Access and approvals](docs/access.md#emergency-stop). Build and launch notes are in [desktop/README.md](desktop/README.md).

<p align="center">
  <img src="docs/approvals.png" alt="Earlier Night Watch capture of the approval queue with a pending write diff and a registered job request" width="100%">
</p>

*Earlier Night Watch console capture; the current Daylight theme keeps the same
approval queue. See the Overview capture above.*

### CLI

Run `anywheremcp --help` for grouped commands: Setup, Daily, Access and Advanced.

```sh
anywheremcp status
anywheremcp approvals
anywheremcp approve <request-id>
anywheremcp issue reviewer --read-only --minutes 15
anywheremcp revoke <agent-id>
```

`issue` creates a token with the requested scope. `--no-lease` removes the expiry; use it only when you manage revocation yourself.

### Connect a client

| Client | Endpoint | Credential |
| --- | --- | --- |
| Local stdio client | `anywheremcp stdio` | `AMCP_TOKEN` |
| Local Streamable HTTP client | `http://127.0.0.1:8931/mcp` | Bearer agent token |
| Remote HTTP client | Your HTTPS hostname plus `/mcp` | Bearer agent token |
| Owner | `http://127.0.0.1:8932/api` or CLI | Owner key |

Both listeners bind to loopback by default. Remote clients reach the MCP listener through a tunnel you control; the owner API stays local. See [Connect a client](docs/access.md) for tunnel registration, OAuth routes and token scopes, and [Deployment options](docs/DEPLOYMENT.md) for VPS setups.

### Approvals away from the desk

Open **Approvals** and its **Channels** tab in the desktop console, or use the CLI, to connect [Telegram or WhatsApp Business](docs/approvals.md). Channels start disabled. A signed webhook and ntfy are also available. The first decision wins across desktop console, CLI and channels; writes and jobs are still reviewed locally.

### More

| Task | Start here |
| --- | --- |
| Review an edit | Choose **Compare versions** on a write request. Enable file recovery in **Activity** before the edit if you need rollback. |
| Connect a hosted AI web app | Open **Connections** and click **Activate AI web access** for a one-click automatic Quick Tunnel, or follow [Connect a hosted AI web app](docs/connect-ai-web.md). |
| Hand work to another agent | Save a handoff in **Memory**. Let the next client call `handoff_read`. |
| Search notes by meaning | [Select an embedding model](docs/models.md) and use semantic or hybrid search. |
| Chat with a local model | Choose a chat model and opt into memory or tool suggestions per conversation. |
| Run a repeatable build | [Register jobs](docs/workflows.md), order them and choose manual runs or an interval. |
| Read a reporting view | [Enable a connector](docs/integrations.md) for a SQLite view or a repository. |
| Drive a test application | Start a [virtual desktop](docs/desktop.md) and take control when needed. |
| Extend the gateway | Use the [Rust SDK](sdk/README.md) or a fixed adapter. |

## FAQ

### Do I have to keep the console open to approve from my phone?

No. Fill the channel credentials directly in the desktop console under **Approvals → Channels**, restart the gateway once, enable the channel and use **Send test notification**. Telegram, WhatsApp Business Platform, a signed webhook or ntfy can then deliver an Ask request while the console is closed. The gateway process must stay running. Approve or reject from the notification for eligible reads; writes, memory edits, jobs and hidden arguments still need local review. The first decision wins across all channels. Channels are optional, start off and are experimental; see [Approval channels](docs/approvals.md) for the two-minute phone setup and the limits for each provider.

### Do I need Tailscale or Cloudflare to reach the gateway remotely?

No. Loopback use needs neither. For remote clients you can run your own HTTPS proxy, Tailscale Serve or Cloudflare Tunnel today, or use the self-hosted built-in reverse tunnel on your VPS ([tunnel guide](docs/tunnel.md)). The project operates no public relay and never tunnels the owner API.

### Do I need a local model or a GPU?

No for normal tool approval. Keyword memory search works without a model. Semantic or hybrid search needs an embedding model, and chat needs a separate chat model; both can stay local through Ollama or a compatible endpoint. Small machines work for small embedding and chat models, and you can skip models entirely. See [Models and memory](docs/models.md#model-choices-and-hardware) for model choices, RAM needs and recommended device specs.

### Is it safe to point an agent at my main checkout?

Start in a disposable VM or a separate OS user with a disposable workspace. Run `anywheremcp doctor`, keep the owner API on loopback, publish only `/mcp`, and use short-lived scoped tokens. Prove revocation first: issue a read-only token, call a tool, run `anywheremcp revoke <id>`, then confirm the next call fails. Leave write, job and desktop rules at Ask or Deny until the drill passes. The [security boundaries](SECURITY.md) and [revocation drill](docs/access.md#preflight-and-revocation-drill) list what the gateway protects and what stays your responsibility.

### Can an agent approve its own request?

No. Only the owner key or an enabled approval channel can decide. An agent can call `approval_resume` only after the owner approves, and a request is consumed once. Changing the policy or revoking the token expires open requests.

### Where are my files and keys stored?

The workspace stays in your checkout. Configuration, the owner key, SQLite notes, ledgers and tunnel credentials live in the private state directory (`~/.anywheremcp` by default) outside the workspace. Never copy `admin.key` or agent tokens into a client, note or prompt. Optional remote model providers receive only what you send them; see [Security](SECURITY.md).

### Which platforms are supported today?

Release `v1.0.2` ships the gateway for Linux x86-64 and ARM64, macOS Apple Silicon and Intel, and Windows x86-64, plus the npm wrapper. The v2.0.0 branch ships the Tauri desktop console source and matches the 5-target CI matrix; signed desktop installers are the remaining release gate. See [Deployment options](docs/DEPLOYMENT.md) and [Compatibility](docs/COMPATIBILITY.md).

### Where can I see real test results?

The [Tested in the open](#tested-in-the-open) table links the raw 25-check Windows trial, the reverse tunnel integration test, the evaluation suite with commit-pinned JSON and the security checklist. Reproduce local checks with the commands in [CONTRIBUTING.md](CONTRIBUTING.md).

## Limits and deployment

This build serves one owner and one trusted checkout. It accepts Streamable HTTP POST requests on loopback and supports a separate, operator-managed HTTPS proxy or the self-hosted built-in reverse tunnel on your own VPS. Keep the owner API on loopback; the desktop app calls it there. The project operates no public relay. See [Built-in reverse tunnel](docs/tunnel.md) and [Deployment options](docs/DEPLOYMENT.md).

| Limit | Default |
| --- | --- |
| Concurrent agents | 8 |
| Concurrent tool calls | 8 |
| HTTP requests in flight | 8 |
| Request body | 256 KiB, larger requests get HTTP 413 |
| Directory listing | 500 entries |
| Text read | 128 KiB |
| Shared memory | 10,000 notes |
| Activity log | 1,000 latest events |

[Reliability](docs/RELIABILITY.md) lists the limits and the tests behind them.

<details>
<summary>Architecture diagram: clients, gateway and host</summary>
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/architecture-dark.svg">
    <img src="docs/architecture-light.svg" alt="Architecture diagram: web-based assistants and local MCP clients connect to the AnywhereMCP gateway, which exposes a trusted workspace, a private state directory and optional services on the host." width="100%">
  </picture>
</p>
</details>

## Docs

| Get started | Go deeper | Trust and evidence |
| --- | --- | --- |
| [Getting started](docs/getting-started.md) ([ID](docs/getting-started.id.md))<br>[Quick card](docs/quick-card.md) ([ID](docs/quick-card.id.md))<br>[Offline demo](docs/index.html) (open from an extracted copy)<br>[Linux installation](docs/linux.md)<br>[Connect a client](docs/access.md)<br>[Connect a hosted AI web app](docs/connect-ai-web.md)<br>[Built-in tunnel](docs/tunnel.md)<br>[Approval channels](docs/approvals.md) | [Desktop app](desktop/README.md)<br>[Architecture](docs/ARCHITECTURE.md)<br>[Models and memory](docs/models.md)<br>[Jobs and workflows](docs/workflows.md)<br>[Connectors and integrations](docs/integrations.md)<br>[Virtual desktop](docs/desktop.md) | [Evaluation](docs/EVALUATION.md)<br>[Reliability](docs/RELIABILITY.md)<br>[Performance methodology](docs/PERFORMANCE.md)<br>[Security](SECURITY.md)<br>[Audit](docs/AUDIT.md) and [competitor analysis](docs/COMPETITOR-ANALYSIS.md)<br>[Usability audit](docs/USABILITY-AUDIT.md) |
| [Deployment options](docs/DEPLOYMENT.md) | [Roadmap](docs/ROADMAP.md) | [Compatibility](docs/COMPATIBILITY.md)<br>[Changelog](CHANGELOG.md) |

## Contribute

[Open an issue or propose a change](CONTRIBUTING.md). The maintainer reviews pull requests before merging.

## License and credit

Copyright (c) 2026 AnywhereMCP contributors. The project's original code and documentation are available under [MIT](LICENSE), including commercial use. Keep the copyright and permission notices in copies or substantial portions of the software. Third-party components retain their own licenses.

We support small and medium-sized enterprises (SMEs) and social initiatives. We invite only large companies to consider voluntary sponsorship.

[Corporate sponsorship](SPONSORS.md) | [Branding guidance](BRANDING.md)

<p align="center">
  <a href="README.md">English</a> | <a href="README.id.md">Bahasa Indonesia</a>
</p>
