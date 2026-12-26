# Performance methodology

Numbers live in `docs/EVALUATION.md` and in raw `evaluation-results/` files, each
tied to a commit, a host and a CI run. This document defines how they are
produced so any reader can reproduce them. Nothing here is a result.

## Suite

`tests/evaluation.py` (dispatch workflow `.github/workflows/evaluation.yml`) measures,
on disposable state and synthetic data:

- gateway startup (restart of an initialized state directory),
- MCP `initialize` and `tools/list` latency,
- `read_file` at 1 KB, 100 KB, 1 MB, 10 MB — the text tools cap at 128 KiB by
  design, so the two larger sizes measure **limit enforcement**, not
  throughput, and are labelled as such,
- `write_file` at 1 KB and 100 KB (revision-checked atomic writes),
- approval round trip with an automated owner decision,
- SQLite-backed `memory_save` and keyword `memory_search`,
- a concurrency ladder of 1/2/4/8/16/32/64 agents issuing `list_files`.

Each scenario reports count, min, p50, p95, p99, max and throughput. The
ladder records ok / rejected / failed separately: **configured caps**
(agents 8, calls 8, HTTP in-flight 8) are policy, and rejections beyond them
are reported, not hidden or tuned away. Peak RSS and CPU seconds are sampled
from `/proc` on Linux; other platforms report null.

## Competitive comparison

`tests/competitive.py` (job `competitive` in the same workflow) runs Obot,
Docker MCP Gateway and Bifrost on the same runner against the **same upstream
stdio server** (`tests/echo_server.py`), same Streamable HTTP client and
payloads, three trials, pinned tags with recorded image digests. Products that
cannot be started or configured are recorded as `blocked` with the reason and
a reproduction procedure; no number is invented for them.

Fairness rules: Bifrost's published microsecond figures are for mocked LLM
calls, not MCP tool calls; ContextForge's published RPS figures are SLA
targets, not measurements. Neither is compared against MCP gateway numbers
here (see `docs/COMPETITOR-ANALYSIS.md`).

## Retrieval quality (planned, not yet run)

Recall@5 / Precision@5 / MRR / NDCG@5 over a synthetic labelled note set with
a local embedding model, plus persistence-after-restart checks. Will be
published only with the dataset, labels and run link.

## Reproduce

```sh
cargo build --release --locked
export AMCP_BIN="$PWD/target/release/anywheremcp"
python -m pip install httpx
AMCP_EVAL_OUT=evaluation-results/local python tests/evaluation.py -v
```

or dispatch the Evaluations workflow on GitHub; the runner specs (public
ubuntu-latest: 4 vCPU, 16 GB) are recorded in each report.
