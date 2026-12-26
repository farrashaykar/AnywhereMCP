# Changelog

## Unreleased

- Added `anywheremcp secret set NAME`: a hidden prompt stores the value in the
  private `service.env` file (mode 0600 on Unix). The daemon applies that file
  at startup, so foreground and Windows runs read it too.
- The console sign-in and the README explain where the owner key comes from,
  including the `admin.key` file alternative to the CLI command.

## 1.0.0

- Added a persistent emergency lock to the console and CLI. Recovery leaves
  access paused and requires new agent credentials.
- Added a dedicated OAuth resource route, signed approval webhooks, ntfy
  notifications and opt-in private chat commands.
- Added read-only Git history, SQLite view and GitHub metadata connectors.
  Owners can disable each source and replace encrypted GitHub credentials.
- Added a supervised Xvfb application, manual takeover and PNG downloads.
  The local console has an installable manifest and optional tray shortcut.
- Added an offline walkthrough, deployment guides and a Supervisor example.
- Upgrade from a development build with a full state backup. The gateway
  migrates channel storage, disables changed channel bindings and adds a
  denied desktop rule. Existing tokens and notes remain in place.

## 1.0.0-dev.3

- Added semantic and hybrid search, configurable retention, JSON export and
  separate model selection for chat and embeddings.
- Connected multi-turn chat to shared notes and optional tool proposals.
  Every submitted tool call uses an agent token.
- Redesigned the console. Added HTTPS hostname registration, token scopes,
  file comparisons, opt-in recovery and run history.
- Added a single-agent mode, configurable idle holds and parallel tool limits
  shared across local clients, chat and multiple registered tunnel hostnames.
- Added local workflows, scheduled runs, Docker jobs and executable examples
  for MCP, Git worktrees, SQLite views and browser journeys.
- Updated the bundled SQLite dependency to address RUSTSEC-2026-0459.
  Back up the state directory before opening it with this build.

## 1.0.0-dev.2

- Added opt-in Telegram and WhatsApp Business approval buttons for selected
  reads. Writes and jobs that require approval still need local review.
- Added per-channel delivery state to Approvals and channel controls to the CLI.
- Rejected malformed requests before notification and limited outstanding
  approvals to eight per token, 32 across the gateway.

## 1.0.0-dev.1

- Introduced a single-workspace gateway with Streamable HTTP, a local stdio
  bridge, a web console and a CLI.
- Added token lifetimes, tool permissions, one-time approvals, Git summaries,
  text file operations, SQLite notes, handoffs and owner-defined jobs.
