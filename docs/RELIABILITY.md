# Reliability

## What is asserted today

- **Crash recovery**: on open, pending/approved requests expire with arguments
  wiped, running runs and workflows are marked interrupted, and the desktop
  rule is backfilled to deny (`src/store.rs`). Claim-first approval consume
  means a crash after commit never replays a side effect.
- **Restart semantics**: restart expires open approvals; the emergency lock
  survives restart and unlock leaves access paused (`src/emergency.rs`).
- **Caps hold under pressure**: 32 global / 8 per-agent approvals, 256 KiB
  bodies (413), in-flight semaphore 8 (429), listing 500 entries, job timeouts
  1–120 s with Unix process-group kill.
- Existing coverage: `tests/emergency.py`, `tests/workflows.py`
  (`test_crash_never_replays_active_steps`), `tests/upgrade.py`,
  `tests/limits.py`, `tests/load.py`.

## Soak testing

`tests/soak.py` runs mixed MCP workload cycles with a restart every 5 cycles
and a hard SIGKILL every 17 cycles, asserting the approval/run caps and a
512 MiB RSS ceiling, and reporting an RSS trend slope for leak review (the
slope is reported, not asserted).

- **CI soak**: `.github/workflows/soak.yml`, manual dispatch, default 360
  minutes — the GitHub Actions job ceiling. Results are uploaded as the
  `soak-report` artifact and, once reviewed, summarised in
  `docs/EVALUATION.md` with the run link.
- **24 h soak**: the same script on a self-hosted machine; GitHub-hosted jobs
  cannot run 24 h. Procedure:

```sh
cargo build --release --locked
export AMCP_BIN="$PWD/target/release/anywheremcp"
export AMCP_SOAK_MINUTES=1440
export AMCP_EVAL_SOAK_OUT="$PWD/evaluation-results/soak-24h"
python tests/soak.py -v
```

Reports from the two durations are never conflated: each published soak
result states its duration, host and commit.

## Known reliability limits

- Windows terminates only the direct child of a job today (roadmap P0.1);
  Unix kills the process group.
- Docker jobs require a unix socket; Windows named pipes are unsupported.
- A stale approval card can be delivered after its decision; buttons fail
  closed (cosmetic, not a bypass).
- An emergency stop cannot undo completed writes, recall sent messages or
  stop unrelated tunnels (`SECURITY.md`).
