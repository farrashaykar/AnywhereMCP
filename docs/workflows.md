# Run a sequence of registered jobs

Each job has a fixed executable, arguments, tool type and timeout. The owner
registers it in `jobs.toml` next to `config.toml`, outside the workspace.
A remote client can request a job by name. It cannot supply extra arguments.
A registered job can execute code in the workspace, including recently edited
build scripts. Use trusted checkouts and a dedicated low-privilege account.

## A first workflow

Try these jobs in a disposable Rust checkout. Substitute absolute executable
paths that work for the gateway user. The checks below are local examples
that need no Cargo cache.

```toml
[compiler]
program = "/usr/bin/rustc"
args = ["--version"]
seconds = 10
tool = "run_task"
workflow_only = true

[git_summary]
program = "/usr/bin/git"
args = ["--no-optional-locks", "-c", "core.fsmonitor=false", "status", "--short"]
seconds = 10
tool = "run_task"
workflow_only = true
```

1. Open **Workflows**, expand **Job setup helper**, fill the job ID, absolute
   program path, one argument per line, job type and timeout, then choose
   **Save job**. The console validates the values and appends one new entry to
   `jobs.toml`; it never overwrites existing entries and never runs the command.
   In the desktop app, Quit from the tray and reopen AnywhereMCP to restart the
   gateway. Confirm the commands in **Jobs**. The `workflow_only` flag keeps
   these jobs out of the agent tool list.
2. Review **every** registered `run_task` job before setting that rule to
   Allow. The rule also affects ordinary task jobs available to write-enabled
   agent tokens. Scope those tokens first.
3. Choose **New workflow**, name it and click the two steps. Reorder with
   the arrow controls. Keep the interval at zero and save.
4. Click **Run now**. Check the last step reached in **Jobs**, then inspect
   per-step timing in **Activity**. The gateway discards stdout after checking
   the exit code for each workflow step. Have a trusted job write any required
   artifacts to a dedicated location.

To use the CLI, place this JSON in a file outside the checkout.

```json
{"name":"Review checks","steps":["compiler","git_summary"],"minutes":0}
```

Run `anywheremcp workflows checks.json`. Use the ID it returns with
`anywheremcp workflow run 1`, `anywheremcp workflow stop 1` or
`anywheremcp workflow delete 1`. Run `anywheremcp workflows` to inspect state.

## Scheduling and interruption

A positive interval schedules the first run that many minutes from now.
Subsequent runs wait for the previous run to succeed, then wait the interval.
The daemon checks every two seconds and runs at most two workflows at once.
Each has up to 12 sequential jobs. The gateway stores up to 32 workflows.

A missed due time runs once after restart. An in-progress run interrupted
by a restart stays interrupted. Failure, denial or a changed job definition
suspends the schedule. Check job output at its destination before trying
again, especially after a deployment. A changed command or argument list
requires recreating the workflow. The gateway cannot detect new program
contents at an unchanged path.

**Stop after step** lets the active job finish, prevents the next one and
clears the repeat interval. Pause also blocks new steps. Normal host jobs
use the gateway account with a reduced environment. They can access host
files. Set a timeout of 1–120 seconds and keep stdout below 96 KiB.

## Docker jobs

Pull a trusted image yourself. Copy its full local image ID from
`docker image inspect --format '{{.Id}}' IMAGE`. Use a dedicated, preferably
rootless Docker daemon. Replace the image placeholder and socket as needed.

```toml
[isolated_check]
program = "/usr/bin/docker"
args = ["/bin/sh", "-c", "id -u && ulimit -v"]
seconds = 10
tool = "run_task"
workflow_only = true

[isolated_check.container]
image = "sha256:REPLACE_WITH_THE_64_HEX_DIGITS"
memory_mib = 128
socket = "/var/run/docker.sock"
```

`socket` defaults to `/var/run/docker.sock` on Unix and to the Docker named
pipe `//./pipe/docker_engine` on Windows. Unix accepts absolute socket paths
and passes `--host=unix://PATH` to Docker. Windows accepts `//./pipe/NAME`,
`\\.\pipe\NAME` and `npipe:////./pipe/NAME`, where NAME is a non-empty pipe
name of at most 256 ASCII letters, digits, `.`, `_` or `-`, and passes
`--host=npipe:////./pipe/NAME`. Other schemes, relative socket paths and
malformed pipe names are rejected. The forward-slash forms need no escaping
in TOML; backslash paths need doubled backslashes in basic strings or single
quotes. On Windows set `program` to `docker.exe`
and use a daemon running Linux containers, such as Docker Desktop in Linux
container mode, because the job flags and `/bin/sh` entrypoint are Linux
features.

This profile uses the image's own files. It mounts neither the workspace
nor the Docker socket. It disables networking, drops capabilities, uses
UID 65534, mounts a small temporary filesystem and makes the root filesystem
read-only. Provide an image with `/bin/sh` and `ulimit -v`. The shell sets a
per-process address-space limit before invoking the configured arguments.

Docker also receives CPU, memory and PID limits. Some rootless hosts lack
cgroup delegation and ignore aggregate limits. Per-process limits do not cap
the total memory of a process tree. Inspect the host before relying on them.
Cancellation requests container removal on a best-effort basis. Following a
daemon crash, check for remaining containers named `amcp-*`.

## Adapters

See [SDK examples](../sdk/README.md) for a Git worktree, a reporting view,
an upstream MCP tool and an isolated Chromium journey.
