# Evaluation

The measurement suite of AnywhereMCP is published as **evaluation** (user
decision 2026-12-26; previously named "benchmark"). Rule: every performance,
security or compatibility claim links to an executed run here or to a stated
constraint plus a reproducible procedure. Weak numbers trigger product fixes,
never report edits. No illustration is presented as a result.

## Suite composition

| File | Measures | Venue |
| --- | --- | --- |
| `tests/evaluation.py` | Startup, MCP initialize/tools list, file read/write, approval round-trip, memory save/search latency, concurrency ladder | Local or the **Evaluations** workflow (`.github/workflows/evaluation.yml`) |
| `tests/competitive.py` + `tests/echo_server.py` | Like-for-like comparison against Obot, Docker MCP Gateway and Bifrost with an identical upstream MCP server (eval-upstream container, Streamable HTTP) | Evaluations workflow, `competitive-evaluation` job |
| `tests/soak.py` | Reliability over time | **Soak** workflow (6 h CI) and the 24 h self-host procedure in `RELIABILITY.md` |
| `tests/load.py` | Repeatable smoke load | Every Checks matrix run |

## Methodology

- Latency per scenario: p50, p95, p99 from the recorded sample distribution.
  Tool errors are detected at the JSON-RPC result level (`isError`) as well as
  in `structuredContent`; an error reply is never counted as a successful op.
- File reads/writes are measured within the product's 128 KiB text cap
  (1 KB, 100 KB). Oversized reads (1 MB, 10 MB) are recorded as
  `read_file_*_over_cap`: the cap rejects them by design, so those latencies
  measure the enforcement round-trip, not a file transfer. Large-file
  throughput is not a product feature and is not claimed.
- Concurrency ladder 1, 2, 4, 8, 16, 32, 64 agents; 200 requests per rung;
  ok / rejected / failed counted separately; requests per second recorded.
  Configured caps (8 agents, 8 calls, 8 in-flight) are reported next to
  measured behaviour so limit and capacity are never conflated.
- Resource cost: peak RSS and CPU seconds of the gateway process, sampled
  during the ladder.
- Every report carries commit, platform, machine, CPU count and Python
  version; CI runs additionally document the runner (stock GitHub Actions
  ubuntu-latest). Repeated trials = re-dispatching the workflow; each run's
  raw artifact is the evidence.
- Raw output: `evaluation.json` + `evaluation.csv` per run (schema stable
  across the rename), uploaded as artifacts `evaluation-results` and
  `competitive-evaluation-results`.
- Retrieval-quality metrics (Recall@5, Precision@5, MRR, NDCG@5 against
  ground-truth relevance labels) are planned, not yet implemented; no
  retrieval-quality claim is made until they exist.
- Competitive fairness: rivals proxy the identical echo upstream;
  AnywhereMCP's own overhead is measured by `tests/evaluation.py` with native
  workspace tools. Cross-product figures are indicative until an adapter
  exposes the same upstream through AnywhereMCP; the report states this.

## Run it

```sh
AMCP_EVAL_OUT=evaluation-results/local python tests/evaluation.py -v
```

or dispatch the **Evaluations** workflow on GitHub. Competitive comparison:
`python tests/competitive.py -v` (Docker required). Soak: dispatch the Soak
workflow, or follow `RELIABILITY.md` for 24 h.

## Current status (2026-12-26)

- Performance job: green at run
  [51927512819](https://github.com/farrashaykar/AnywhereMCP/actions/runs/51927512819)
  (commit `88b04f1`, pre-rename suite). Numbers are published here only with
  their run link and raw artifact.
- Competitive job: all three rivals blocked for documented reasons (Docker
  MCP Gateway custom server loading, Bifrost virtual key, Obot IdP setup);
  resolution and honest publication tracked in issue #11.
- Soak: not yet run; 6 h CI soak and the 24 h procedure are scheduled for
  v2.1.0.

## Naming history

Runs before 2026-12-26 used `tests/bench.py`, the Benchmarks workflow and
`bench-results/` artifacts. Same suite, renamed to evaluation; old artifacts
keep their original names.
