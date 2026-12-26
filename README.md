# AnywhereMCP

[![Checks](https://github.com/farrashaykar/AnywhereMCP/actions/workflows/checks.yml/badge.svg)](https://github.com/farrashaykar/AnywhereMCP/actions/workflows/checks.yml)
[![Release](https://img.shields.io/github/v/release/farrashaykar/AnywhereMCP)](https://github.com/farrashaykar/AnywhereMCP/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange?logo=rust)](https://www.rust-lang.org/)

**Code from anywhere. Stay in control.**

Run a Rust gateway on the desktop, development server or VPS that holds your
checkout. Connect a web-based assistant that supports custom MCP servers and
Bearer tokens, or use a local stdio client. The assistant needs no companion
desktop app. The gateway runs on the host and you control it from a local
browser or the CLI.

Give a reviewer access to Git summaries, let a coding agent request edits,
and leave a handoff for tomorrow's session. Each client gets its own token.

**Version 1.0.0** · [Offline demo](docs/index.html) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

Start on a disposable checkout. The Linux bundle targets x86-64. See
[compatibility](docs/development.md#compatibility) for other platforms and
optional integrations. Open the demo from an extracted copy of the project.

![Reviewing an agent request in the local console](docs/overview.png)

[Remote access](docs/access.md) · [Memory and chat](docs/models.md) ·
[Jobs and workflows](docs/workflows.md) · [Linux installation](docs/linux.md)

## What's inside

- **Scoped access.** Every client gets its own Bearer token, lifetime, and
  access scope. Concurrency limits and tool rules are enforced by the gateway.
  Executable jobs start denied; the owner must register a fixed command and
  change its rule before use.
- **Approvals from console or phone.** Requests marked Ask wait for a human
  decision in the local console or CLI, or through Telegram, WhatsApp Business,
  a signed webhook, or ntfy. An agent cannot approve its own request.
- **Memory across sessions.** Notes and handoffs live in the workspace's
  private SQLite database, with keyword, semantic, or hybrid search and
  optional local models. Chat stays in your browser tab.
- **Jobs and connectors.** Schedule fixed-argument jobs, expose narrow
  SQLite or repository views through native connectors, add adapters with the
  Rust SDK, or enable an optional Linux virtual desktop.

## Architecture

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/architecture-dark.svg" />
  <img src="docs/architecture-light.svg" width="100%" alt="Architecture diagram: web-based assistants and local MCP clients connect to the AnywhereMCP gateway, which exposes a trusted workspace, a private state directory, and optional services on the host." />
</picture>

The gateway binds its MCP listener (`:8931`) and owner API (`:8932`) to
loopback by default. Remote clients reach the MCP listener through a tunnel you
control; keep the console local. [Connect a client](docs/access.md) covers
routes, tokens, and the emergency stop, and [Security](SECURITY.md) describes
the trust boundaries.

## Build from source

Use current stable Rust with Cargo, a C compiler for bundled SQLite and
Node.js 24 with npm. Build the dashboard first. Cargo embeds those assets
in the executable, so running the gateway requires no Node.js process.

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --locked --release
```

## Try a read request

These commands assume a POSIX shell at the repository root. Use a fresh
directory for each trial. On Windows the executable ends in `.exe`.

```sh
export AMCP_HOME="$PWD/.state"
mkdir -p sample-app
echo 'Hello from the workspace' > sample-app/hello.txt
./target/release/anywheremcp init sample-app
./target/release/anywheremcp start
```

1. In another terminal at the repository root, set the same `AMCP_HOME` and
   run `./target/release/anywheremcp admin-key`. Sign in to
   [the local console](http://127.0.0.1:8932) with that key.
2. Under **Connections**, add an agent. Keep the read-only, 60-minute default
   for this test. Copy the new agent token while it is visible.
3. In a client that supports Streamable HTTP and Bearer credentials, set the
   endpoint to `http://127.0.0.1:8931/mcp`. Use the agent token in the
   Authorization header. Keep the owner key out of client settings.
4. Ask the client to call `read_file` with `{"path":"hello.txt"}`. Review the
   request in **Approvals** and select **Approve once**.
5. Have the same agent call `approval_resume` with the returned request ID.
   The result includes the file text and its SHA-256 revision.
6. Revoke the token under **Connections**. Use Ctrl+C to stop the gateway.

For a local stdio client, run the same binary with the argument `stdio`,
the same `AMCP_HOME` and the agent token in `AMCP_TOKEN`. The daemon must
already be running. Use `start --no-dashboard` to administer it via the CLI.

## Access and approvals

| Setting | Default | What changes |
| --- | --- | --- |
| Token lifetime | 60 minutes | Choose 1–1440 minutes or **No lease** until revoked. |
| Concurrent access | 8 agents, 8 calls | [Reserve access for one agent](docs/access.md#share-a-gateway-or-reserve-it-for-one-agent) or set shared limits. |
| Tunnel hostnames | 1 allowed, none registered | Add up to 8 routes to the same workspace. |
| Access | Read only | **Follow tool rules** also permits authorized writes and jobs. |
| Approval window | 5 minutes | Choose 1–60 minutes. Token expiry can shorten the window. |
| Directory listing | Allow | Return up to 500 entries in one directory. |
| Text files, Git summaries, notes and handoffs | Ask | Review the arguments before the client resumes. |
| Executable jobs | Deny | Register a job and change its rule before use. |

The **Policies** page sets defaults for new tokens. Override them when creating a
connection. Existing token lifetimes stay unchanged. Tool rules apply to all
connections. Saving policy or restarting clears pending and approved requests.
A token with no lease still requires authentication and follows tool rules.

### Stop access quickly

**Pause access** blocks new calls and clears approvals. Running jobs can finish.
**Kill switch** revokes every token, cancels managed jobs, stops the virtual
desktop and disables schedules, channels and native connectors. The emergency
lock survives restart. See [recovery steps](docs/access.md#emergency-stop).

### Review requests from your phone

Open **Approvals** to choose [Telegram or WhatsApp Business](docs/approvals.md).
Channels start disabled. A signed webhook and ntfy are also available. You can approve Git summaries and root
listings from chat. Review writes and jobs locally. The first decision wins
across the dashboard, CLI and approval channels.

![Approval settings in the local console](docs/approval-channels.png)

Run `anywheremcp --help` for CLI commands. For example, `issue reviewer
--read-only --minutes 15` creates a short-lived token. Use `issue lab
--no-lease` only when you can manage revocation yourself.

## A few ways to use the gateway

| Goal | Where to start |
| --- | --- |
| Connect a browser-based client | [Register a tunnel](docs/access.md) and give the client a scoped token. |
| Review an edit | Choose **Compare versions** on a write request. Enable file recovery in **Activity** before the edit if you need rollback. |
| Hand work to a second agent | Save a handoff in **Memory**. Let the next client call `handoff_read`. |
| Find a decision by meaning | [Select an embedding model](docs/models.md) and use semantic or hybrid search. |
| Chat with a local model | Choose a chat model and opt into memory or tool suggestions per conversation. |
| Run a repeatable build | [Register jobs](docs/workflows.md), put them in order and choose manual runs or an interval. |
| Read a reporting view | [Enable a connector](docs/integrations.md) for a SQLite view or a repository. |
| Drive a test application | Start a [virtual desktop](docs/desktop.md) and take control when needed. |
| Extend the gateway | Use the [Rust SDK](sdk/README.md) or a fixed adapter for another MCP server, a reporting view or Chromium. |

## Deployment limits

This build serves one owner and one trusted checkout. It accepts Streamable
HTTP POST requests on loopback and supports a separate, operator-managed
HTTPS proxy. For a registered OAuth client, configure a dedicated
[OAuth route](docs/access.md#use-an-oauth-authorization-server).
Keep the console on loopback. This project operates no public relay.

A remote assistant cannot reach localhost on your laptop through its own
localhost. Set up a route it can actually reach. Understand which service
will receive each file, note or tool result before granting access.

## Contribute

[Open an issue or propose a change](CONTRIBUTING.md). The maintainer reviews
pull requests before merging.

## License and credit

Copyright (c) 2026 AnywhereMCP contributors. The project's original code
and documentation are available under [MIT](LICENSE), including commercial
use. Keep the copyright and permission notices in copies or substantial
portions of the software. Third-party components retain their own licenses.

We support small and medium-sized enterprises (SMEs) and social initiatives.
We invite only large companies to consider voluntary sponsorship.

[Corporate sponsorship](SPONSORS.md) · [Branding guidance](BRANDING.md)
