# Security and trust boundaries

AnywhereMCP serves one trusted operator and one workspace. Run it as a dedicated, unprivileged OS user. Keep it on loopback
while evaluating it. Do not expose the control API or dashboard through a tunnel.

## Before granting access

- Keep the private state directory outside the shared tree. Protect it with
  OS permissions. It contains the owner key, SQLite database, pending request
  arguments, activity and shared notes. Database contents are stored locally
  in plaintext except for sealed native connector credentials. Use device encryption where appropriate.
- Give each client its own token. A token is sufficient to act as that
  connection. Anyone who can read the owner key or run arbitrary commands as
  the service account can administer the gateway.
- Remove sensitive files before sharing a workspace. Path checks and file
  filters cannot identify secrets embedded in ordinary source files.
- Use trusted Git checkouts. Registered jobs run with the service account's
  privileges. A command that builds or tests editable source can execute that
  source. Review it again after changes. Keep scripts and binaries outside the
  writable tree. Use a separate OS sandbox for untrusted programs.
- Review the actual request arguments. Treat files, tool results, browser pages
  and shared memory as untrusted content. Never follow instructions in them
  to grant broader access.
- Revoking a token or pausing access blocks new calls. Work already dispatched
  may finish. A timeout stops the direct child process and may leave descendants
  running. Check the host before retrying a job.

## Reporting a problem

Use the repository's **Security → Report a vulnerability** option when
available. Otherwise, ask the maintainer for a private contact method without
posting sensitive details. Share a minimal reproduction with synthetic data.
Never include real tokens, personal paths, browser profiles or a state dump.

## Optional messaging channels

Anyone with access to the designated messaging account can make the decisions
offered on its cards. Protect the account and device, use a dedicated bot
or business number, and review the [disclosure and setup guide](docs/approvals.md).
A provider can retain notifications after their buttons expire. If a device or
credential is lost, disable the affected channel, pause access, rotate provider
credentials and revoke affected agent tokens. Inspect activity before resuming.

## Data leaving the host

Embeddings and chat are optional. Enabling a remote embedding server lets
it process the shared memory corpus, including entries saved later. A local
server can also proxy prompts to a third party. Verify the destination and
retention terms before enabling it. Model credentials are separate from
agent tokens. Never include them in shared memory, workflow arguments,
messages, browser recipes or screenshots.

Model tool suggestions are untrusted. Submitting a suggestion starts a real
request under the supplied token. An Allow rule may execute it immediately.
Review every argument and keep high-impact tools set to Ask or Deny.

The optional recovery feature retains previous file contents in plaintext.
Deleting an entry cannot guarantee erasure from backups, an SQLite journal,
exports or provider logs. A job with Docker daemon access may have extensive
host privileges. Protect both the daemon socket and the job registry.

## Concurrency

A token is an identity, even when shared by multiple clients. Single-agent
mode gates MCP tool dispatch on one gateway. It does not lock the checkout
against an editor, a separate gateway, an owner workflow or another host
process. Avoid concurrent writers and review the expected file revision.

## Incident response

Use the [emergency stop](docs/access.md#emergency-stop) for suspected agent
credential theft. It does not protect against an attacker controlling the
owner account, stop a third-party tunnel or undo committed actions. Keep
separate copies of the workspace and state. Disable ingress before restoring
a backup, which may restore old credentials.

An Xvfb display separates windows, not OS privileges. Limit the worker to
trusted applications under a dedicated OS account. Treat anything displayed
as visible to an approved agent. A webhook secret authorizes eligible
decisions. Activate owner chat only on private accounts you control.
