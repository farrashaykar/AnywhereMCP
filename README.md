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
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/v/anywheremcp?style=flat-square&label=npm&color=cb3837&logo=npm" alt="npm package"></a>
  <a href="https://mcpservers.org/servers/farrashaykar/anywheremcp"><img src="https://mcpservers.org/badge.svg" alt="Listed on mcpservers.org"></a>
  <a href="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP"><img src="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP/badges/score.svg" alt="AnywhereMCP on Glama"></a>
  <a href="https://toolindex.org/tools/anywheremcp/"><img src="https://toolindex.org/badges/anywheremcp.svg" alt="Listed in ToolIndex"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/farrashaykar/AnywhereMCP?style=flat-square&label=license&color=1a7f5a" alt="MIT license"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-stable-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust stable"></a>
</p>

<p align="center">
  <strong>English</strong> | <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center">
  <img src="docs/overview.png" alt="AnywhereMCP console overview with a pending write request, diff preview, recent runs, gateway facts and access posture" width="100%">
</p>

## Why AnywhereMCP

Remote assistants are useful until they need your checkout. Giving a hosted agent a shell on your laptop is not a trade most people want to make. AnywhereMCP puts a narrow, auditable gate in front of the workspace instead: a token per client, explicit tool rules, human approval when a rule asks, and a record of what happened.

- [Repository audit](docs/AUDIT.md): feature inventory, gaps and fixes landed since the baseline.
- [Architecture](docs/ARCHITECTURE.md): trust boundaries and data flow.
- [Competitor analysis](docs/COMPETITOR-ANALYSIS.md): official-source comparison with Obot, Docker MCP Gateway, IBM ContextForge, Bifrost and Composio.
- [Evaluation](docs/EVALUATION.md): measured numbers tied to commits and CI runs, with raw JSON under `docs/evaluation/`. Weak numbers stay in the table; the fix goes into the product or the test.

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
| Memory across sessions | Notes and handoffs live in a private SQLite database with keyword, semantic or hybrid search and optional local models. Chat stays in your browser tab. | [Models and memory](docs/models.md) |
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

The `anywheremcp` wrapper (Node.js 18 or newer) downloads the verified release binary for Windows x86-64, macOS Apple Silicon, macOS Intel, Linux x86-64 or Linux ARM64, checks its SHA-256 against the release manifest and activates it. The gateway itself is a native binary; Node.js is needed only for the installer. Use `--no-dashboard` on headless servers.

### Linux x86-64

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

The script downloads the latest release bundle, verifies its SHA-256 against the release manifest and installs `anywheremcp` into `~/.local/bin`. Add that directory to `PATH` if needed. The console and its assets are embedded; no Node.js process runs at runtime. Rollback and systemd setup are in [Linux installation](docs/linux.md).

Prefer a manual download? Take the bundle from [Releases](https://github.com/farrashaykar/AnywhereMCP/releases/latest), verify the signed manifest with the steps in [Linux installation](docs/linux.md), then run `./install.sh` from the extracted bundle.

### Build from source

Use current stable Rust with Cargo, a C compiler for bundled SQLite, and Node.js 24 with npm. Build the dashboard first; Cargo embeds those assets in the executable.

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --locked --release
```

The binary is `target/release/anywheremcp` (or `anywheremcp.exe` on Windows). Local checks are in [CONTRIBUTING.md](CONTRIBUTING.md); the CI matrix is in [compatibility](docs/COMPATIBILITY.md).

## Quickstart

> [!TIP]
> Use a fresh directory for the trial, and keep the first run on a disposable checkout.

```sh
mkdir -p "$HOME/anywheremcp-trial"
echo 'Hello from the workspace' > "$HOME/anywheremcp-trial/hello.txt"
anywheremcp init "$HOME/anywheremcp-trial"
anywheremcp start
```

`start` prints the console URL (`http://127.0.0.1:8932/`) and opens it when a terminal is attached. In a second terminal, print the owner key:

```sh
anywheremcp admin-key
```

1. Sign in to the console with that key. The same key is the single line of `admin.key` in the default state directory `~/.anywheremcp`.
2. Open **Connections** and add an agent. Keep the read-only, 60 minute default for this test. Copy the new agent token while it is visible.
3. In a client that supports Streamable HTTP and Bearer credentials, set the endpoint to `http://127.0.0.1:8931/mcp` and send the agent token in the `Authorization` header. Keep the owner key out of client settings.
4. Ask the client to call `read_file` with `{"path":"hello.txt"}`. Review the request in **Approvals** and select **Approve once**.
5. Have the same agent call `approval_resume` with the returned request ID. The result includes the file text and its SHA-256 revision.
6. Revoke the token in **Connections** and stop the gateway with Ctrl+C.

For a local stdio client, run the same binary with the argument `stdio`, the same `AMCP_HOME` and the agent token in `AMCP_TOKEN`. The daemon must already be running. Use `start --no-dashboard` to administer it through the CLI without serving the console.

## Use it

### Console

The local console at `http://127.0.0.1:8932/` covers Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity and Settings. **Pause access** blocks new calls and clears approvals. The **kill switch** revokes every token, cancels managed jobs, stops the virtual desktop and disables schedules, channels and native connectors. The lock persists across restart. Recovery steps are in [Access and approvals](docs/access.md#emergency-stop).

<p align="center">
  <img src="docs/approvals.png" alt="Approval queue in the local console with a pending write diff and a registered job request" width="100%">
</p>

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
| Owner | `http://127.0.0.1:8932/` or CLI | Owner key |

Both listeners bind to loopback by default. Remote clients reach the MCP listener through a tunnel you control; the owner API stays local. See [Connect a client](docs/access.md) for tunnel registration, OAuth routes and token scopes, and [Deployment options](docs/DEPLOYMENT.md) for VPS setups.

### Approvals away from the desk

Open **Approvals** and its **Channels** tab to connect [Telegram or WhatsApp Business](docs/approvals.md). Channels start disabled. A signed webhook and ntfy are also available. The first decision wins across console, CLI and channels; writes and jobs are still reviewed locally.

### More

| Task | Start here |
| --- | --- |
| Review an edit | Choose **Compare versions** on a write request. Enable file recovery in **Activity** before the edit if you need rollback. |
| Hand work to another agent | Save a handoff in **Memory**. Let the next client call `handoff_read`. |
| Search notes by meaning | [Select an embedding model](docs/models.md) and use semantic or hybrid search. |
| Chat with a local model | Choose a chat model and opt into memory or tool suggestions per conversation. |
| Run a repeatable build | [Register jobs](docs/workflows.md), order them and choose manual runs or an interval. |
| Read a reporting view | [Enable a connector](docs/integrations.md) for a SQLite view or a repository. |
| Drive a test application | Start a [virtual desktop](docs/desktop.md) and take control when needed. |
| Extend the gateway | Use the [Rust SDK](sdk/README.md) or a fixed adapter. |

## Limits and deployment

This build serves one owner and one trusted checkout. It accepts Streamable HTTP POST requests on loopback and supports a separate, operator-managed HTTPS proxy. Keep the console on loopback. The project operates no public relay. See [Deployment options](docs/DEPLOYMENT.md).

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
| [Offline demo](docs/index.html) (open from an extracted copy)<br>[Linux installation](docs/linux.md)<br>[Connect a client](docs/access.md)<br>[Approval channels](docs/approvals.md) | [Architecture](docs/ARCHITECTURE.md)<br>[Models and memory](docs/models.md)<br>[Jobs and workflows](docs/workflows.md)<br>[Connectors and integrations](docs/integrations.md)<br>[Virtual desktop](docs/desktop.md) | [Evaluation](docs/EVALUATION.md)<br>[Reliability](docs/RELIABILITY.md)<br>[Performance methodology](docs/PERFORMANCE.md)<br>[Security](SECURITY.md)<br>[Audit](docs/AUDIT.md) and [competitor analysis](docs/COMPETITOR-ANALYSIS.md) |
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
