# Rust job SDK

Build a local executable that returns one JSON document on stdout. A job runs
in the workspace with the service account's OS permissions. Only register
programs you trust. Keep executables and scripts outside the editable tree.

From the repository root, run

```sh
cargo build -p anywheremcp-job --example inventory
```

Copy the example executable out of the build directory into an owner-controlled
location. Add an entry like this to the private state directory's `jobs.toml`.

```toml
[inventory]
program = "/opt/local/bin/inventory"
args = []
tool = "connector_call"
seconds = 5
```

Restart the gateway. Set **connector_call** to **Ask** under Policies.
Use a token with **Follow tool rules**, then call `connector_call` with
`{"name":"inventory"}`. Approve once and resume the request. The result includes
the process exit status and its JSON output as a string in `stdout`.

The SDK and the examples in this directory use the [MIT license](LICENSE).

## Fixed adapters

The Python examples take **operator-defined** arguments. Use an absolute
Python executable and run each script with `-I`. Store the scripts, secrets,
recipes and artifact directories outside the shared tree. Every value in
`jobs.toml` can be seen in the owner console. Use paths for keys, never
inline secrets.

| Script | Arguments after the script path | Behavior |
| --- | --- | --- |
| `git_worktree.py` | `/srv/reviews draft` | Creates branch `review/draft` from HEAD and a separate checkout. Refuses an existing destination. |
| `sqlite_report.py` | `/srv/reports/status.db public_summary` | Returns up to 100 rows from an existing view in a trusted, read-only database. |
| `mcp_bridge.py` | `http://127.0.0.1:9050/mcp --token-file /srv/keys/reader --tool list_files` | Invokes a named upstream MCP tool. Use `--list` instead of `--tool` to see the first discovery page. |
| `browser_snapshot.py` | `http://127.0.0.1:3000 --chromium /usr/bin/chromium --width 390` | Captures a local preview's accessibility tree, status and overflow. |

Use `connector_call` for the first three and `browser_snapshot` for the last.
The MCP example needs the official Python SDK (mcp 1.30.0) and httpx. Use an upstream
token limited to the intended tool. A fixed JSON object can be supplied
with `--arguments /srv/recipes/args.json`. Avoid circular gateway routes.
The upstream keeps its own approval and authentication rules.

The browser adapter needs Playwright and an installed Chromium executable.
It accepts HTTP previews on the IPv4 loopback address, limits requests to
GET and HEAD on that origin and disables service workers and WebSockets.
Only use trusted disposable previews. To run a short interaction sequence,
add `--recipe /srv/recipes/preview.json` with a file such as

```json
[
  {"fill": "Alias", "value": "Sam"},
  {"click": "Preview"},
  {"expect": "Sam"}
]
```

For a screenshot, add `--artifacts /srv/previews` with an existing private
directory. The caller receives the filename only. Remove old artifacts
manually. Use `--headed` inside an isolated virtual display for applications
that behave differently in headless mode. The Linux test shows how to run
the recipe under Xvfb. It does not control an existing desktop session.
