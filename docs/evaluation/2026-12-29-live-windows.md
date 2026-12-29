# Live gateway trial on Windows

Date: 2026-12-29
Host: Windows 10 Home Single Language 10.0.19045, Intel Core i3-7020U
(2 cores, 4 threads), 7.9 GB RAM, 78.6 GB free disk.
Binary: unsigned CI artifact `anywheremcp.exe` from Checks run `52560825447`
(commit `7366c64`), installed beside the Tauri desktop console artifact from
Desktop run `52549348983` (`ea97594`).

Workspace: `%USERPROFILE%\AnywhereMCP-trial` with `hello.txt`.
State directory: `%USERPROFILE%\.anywheremcp`.
The desktop console opened the gateway and auto-signed in from `admin.key`.
The trial used a separate owner API session through loopback and a real
agent Bearer token against `http://127.0.0.1:8931/mcp`.

## Result

25 of 25 checks passed. Baseline before the run: `locked=false`,
`paused=false`, `agents=0`, `rules.read_file=ask`, `rules.run_task=deny`.
The trial restored the default policy and left `hello.txt` byte-identical.

```text
OK: created agent connection and token
OK: list_files allowed by default
OK: list_files returned workspace data
OK: read_file Ask queued an approval
OK: approval visible in owner Approvals list
OK: approval_resume succeeded after approve
OK: read_file returned hello.txt after approval
OK: second read_file Ask queued another approval
OK: rejected approval reports status rejected
OK: run_task denied by default policy
OK: write_file Ask queued approval
OK: preview returns proposed file content
OK: write_file applied after approval
OK: original hello.txt restored
OK: read_file is immediate after policy Allow
OK: concurrency limits status readable
OK: tool call refused while access is paused
OK: tool call works after resume
OK: kill switch locks gateway and pauses access
OK: revoked token cannot call tools after kill switch
OK: unlock clears emergency lock
OK: gateway unlocked and resumed
OK: default policy rules restored
OK: workspace file unchanged at end
OK: fresh OpenCode chat token works
```

The last line created a fresh connection named `OpenCode chat`. Its token was
written to the private state directory (`opencode-chat.token`) and the raw
token is not published here.

This was an operator trial of the installed build, not a CI job. The same
paths have automated coverage in `tests/integration.py`, `tests/emergency.py`,
`tests/limits.py` and `tests/models.py`; measured latency and memory data are
in [Evaluation](../EVALUATION.md).
