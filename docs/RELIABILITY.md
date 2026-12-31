# Reliability

## What is asserted today

- **Crash recovery**: on open, pending/approved requests expire with arguments
  wiped, running runs and workflows are marked interrupted, and the desktop
  rule is backfilled to deny (`src/store.rs`). Claim-first approval consume
  means a crash after commit never replays a side effect.
- **Schema upgrades**: ordered migrations keyed by `PRAGMA user_version`
  replace DDL sniffing, the connection waits up to 5 s on a busy database, and
  a newer schema is refused with a clear unsupported-downgrade error
  (`src/store.rs` unit tests).
- **Restart semantics**: restart expires open approvals; the emergency lock
  survives restart and unlock leaves access paused (`src/emergency.rs`).
- **Caps hold under pressure**: 32 global / 8 per-agent approvals, 256 KiB
  bodies (413), in-flight semaphore 8 (429), listing 500 entries, job timeouts
  1–120 s with Unix process-group kill or Windows Job Object tree kill,
  `activity` capped at 1000 events and shared memory capped at 10000 notes
  with a clear save error. Failed auth, forbidden hosts, rate-limit refusals
  and bad signatures are audited.
- **Windows process trees**: job runs spawn the child suspended, attach it to
  a Job Object, then resume it, and terminate the job on timeout or emergency
  stop so grandchildren do not survive (`tests/emergency.py`). A process that
  deliberately detaches into another job can still escape.
- Existing coverage: `tests/emergency.py`, `tests/workflows.py`
  (`test_crash_never_replays_active_steps`), `tests/upgrade.py`,
  `tests/limits.py`, `tests/load.py`.

## Soak testing

`tests/soak.py` runs mixed MCP workload cycles with a restart every 5 cycles
and a hard SIGKILL every 17 cycles, asserting the approval/run caps and a
512 MiB RSS ceiling, and reporting an RSS trend slope for leak review (the
slope is reported, not asserted).

- **CI soak**: `.github/workflows/soak.yml`, manual dispatch, default 350
  minutes inside the 360 minute GitHub Actions job ceiling. The job starts
  before the script, so the remaining minutes cover checkout, build and
  artifact upload; inputs above 350 are rejected before the run starts.
  Results are uploaded as the `soak-report` artifact and, once reviewed,
  summarised in `docs/EVALUATION.md` with the run link.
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

- `write_file` re-checks the expected revision immediately before rename, but
  an external writer that bypasses the gateway can still race that final check.
  OS-level workspace locking is a separate backlog item.
- Docker jobs use a unix socket on Unix and a Docker named pipe on Windows;
  other Docker host schemes such as TCP and SSH are rejected. Runtime Windows
  Docker execution is not yet covered by the opt-in smoke test in CI.
- A stale approval card can be delivered after its decision; buttons fail
  closed (cosmetic, not a bypass).
- An emergency stop cannot undo completed writes, recall sent messages or
  stop unrelated tunnels (`SECURITY.md`).
