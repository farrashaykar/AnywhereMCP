# Evaluation

The measurement suite is published as **evaluation** (decision 2026-12-26, previously called benchmark). Every performance, security or compatibility claim should link to an executed run here, or to a stated constraint plus a reproduction procedure. If a number looks weak, the fix goes into the product or the test, never the report.

Raw output from the runs below lives in `docs/evaluation/` and as workflow artifacts. Runs use a stock GitHub Actions `ubuntu-latest` runner (4 vCPU) unless noted.

## Latest results

Run [52289205998](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52289205998), commit `81966a0`, generated 2026-12-28T11:53:15Z. Raw files: [`evaluation.json`](evaluation/2026-12-28-81966a0/evaluation.json), [`evaluation.csv`](evaluation/2026-12-28-81966a0/evaluation.csv), [`competitive.json`](evaluation/2026-12-28-81966a0/competitive.json).

### Gateway latency

AnywhereMCP uses native workspace tools here; these numbers measure its own overhead, not a proxy.

| Scenario | Samples | p50 ms | p95 ms | p99 ms | Notes |
| --- | ---: | ---: | ---: | ---: | --- |
| Gateway startup | 1 | 21.85 | 21.85 | 21.85 | process launch until HTTP ready |
| MCP initialize | 30 | 0.30 | 0.57 | 0.71 | |
| MCP tools/list | 30 | 0.33 | 0.45 | 0.46 | |
| read_file, 1 KB | 20 | 1.71 | 2.25 | 4.97 | |
| read_file, 100 KB | 20 | 2.31 | 2.59 | 2.89 | within 128 KiB text cap |
| read_file, 1 MB (over cap) | 20 | 1.79 | 4.53 | 15.26 | 20/20 rejected by the 128 KiB cap; latency is the refusal |
| read_file, 10 MB (over cap) | 20 | 1.71 | 1.88 | 1.88 | 20/20 rejected by the 128 KiB cap; latency is the refusal |
| write_file, 1 KB | 20 | 2.08 | 2.22 | 2.78 | |
| write_file, 100 KB | 20 | 2.41 | 3.11 | 22.50 | |
| Approval round trip | 10 | 3.77 | 4.12 | 4.12 | request queued until resume |
| memory_save | 200 | 1.21 | 2.00 | 16.66 | |
| memory_search, keyword | 30 | 1.16 | 1.34 | 1.35 | |

Resource use during the run: peak RSS 13,668 KiB (about 13.3 MiB), CPU time 0.59 s.

### Concurrency ladder

Each rung sends 200 `list_files` tool requests. Configured caps for the run are 8 agents, 8 calls and 8 in-flight, recorded in the JSON report.

| Concurrent workers | Requests/s | ok | rejected | failed | p50 ms | p95 ms | p99 ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 673.5 | 200 | 0 | 0 | 1.29 | 1.58 | 2.77 |
| 2 | 744.9 | 200 | 0 | 0 | 2.33 | 3.14 | 13.95 |
| 4 | 870.8 | 200 | 0 | 0 | 3.99 | 5.18 | 20.05 |
| 8 | 871.0 | 200 | 0 | 0 | 7.84 | 23.59 | 24.06 |
| 16 | 1,084.9 | 127 | 73 | 0 | 12.61 | 30.26 | 30.53 |
| 32 | 1,343.7 | 74 | 126 | 0 | 17.75 | 40.77 | 42.24 |
| 64 | 1,402.5 | 66 | 134 | 0 | 33.98 | 62.44 | 79.88 |

Throughput runs from 674 to 1,403 requests/s across the ladder. From 16 workers up the cap rejects excess work and nothing fails. Rejection counts vary between runs with worker scheduling; the raw counts are recorded here and in the JSON.

### Desktop app startup and idle memory

Run [52489166920](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52489166920), commit `5072c89`, generated 2026-12-29T09:19:44Z. Raw file: [`desktop.json`](evaluation/2026-12-29-5072c89/desktop.json). The `desktop-evaluation` job builds the Tauri release app on an Ubuntu runner and runs it under Xvfb with `dbus-run-session`; no gateway binary is spawned (`AMCP_DESKTOP_BIN` points at a missing path), and each trial waits 3 seconds after the window appears. Startup is the time until the visible `AnywhereMCP` window appears. Idle RSS is the sum of the main process and its descendant processes (WebKitGTK helpers); main-process RSS is listed separately.

| Metric | Trial 1 | Trial 2 | Trial 3 | p50 | max |
| --- | ---: | ---: | ---: | ---: | ---: |
| Startup to window (ms) | 525.5 | 135.2 | 124.3 | 135.2 | 525.5 |
| Idle RSS, process tree (KiB) | 444,404 | 442,376 | 443,380 | 443,380 | 444,404 |
| Main process RSS (KiB) | 175,856 | 181,272 | 181,664 | 181,272 | 181,664 |

The first trial carries cold-start cost; the two warm starts are 124 to 135 ms. The process tree holds 6 processes in every trial. The browser console was removed in D2, so there is no current browser-console baseline to compare; the gateway server alone remains the ~13 MiB process reported above.

### Tunnel overhead

Run [52820039291](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52820039291), commit `4b2de30`, generated 2026-12-30T19:08:38Z. Raw file: [`tunnel.json`](evaluation/2026-12-30-4b2de30/tunnel.json). The `tunnel-evaluation` workflow runs the TLS WebSocket relay and gateway on the same `ubuntu-latest` runner and compares direct loopback HTTP keep-alive with the public HTTPS route through the relay. This measures local protocol and relay overhead only; it excludes internet, VPS, DNS and geographic latency.

| Scenario | Samples per side | Direct p50 ms | Tunnel p50 ms | Overhead p50 ms | Direct p95 ms | Tunnel p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| MCP initialize | 30 | 0.360 | 0.542 | 0.182 | 0.423 | 0.666 |
| list_files | 50 | 1.913 | 2.125 | 0.212 | 2.470 | 2.387 |
| read_file, 64 KiB | 30 | 2.031 | 3.012 | 0.981 | 2.303 | 3.427 |

The first run [52819335453](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52819335453) on commit `19e13a6` measured much larger p50 overhead: 81.659 ms for initialize, 82.828 ms for `list_files` and 43.357 ms for `read_file` 64 KiB. Raw file: [`tunnel.json`](evaluation/2026-12-30-19e13a6/tunnel.json). That pattern matched Nagle and delayed-ACK stalls on the relay accepted socket and the gateway's loopback HTTP client. `4b2de30` enables `TCP_NODELAY` on both paths; the rerun is the table above. The earlier raw run stays published as evidence of the fix for this environment. Neither run includes a real VPS network path.

### Competitive evaluation

The `competitive-evaluation` job runs Docker MCP Gateway, Bifrost and Obot on the same runner against one upstream MCP server (`tests/echo_server.py`, Streamable HTTP, inside the `eval-upstream` container). Each measured product gets three trials of initialize, 30 echo tool calls and 200 concurrent `tools/list` requests. Any non-200 response or errored tool result marks a product blocked; image digests and memory readings are in the JSON.

| Product | Status | Initialize ms (3 trials) | echo p50 / p95 ms | tools/list req/s | Non-200 | Idle RSS |
| --- | --- | --- | --- | --- | --- | ---: |
| Bifrost (`maximhq/bifrost:v2.9.2`, `sha256:1d0a243b...`) | measured | 2.07 / 1.82 / 1.72 | 8.89 / 9.71, 8.80 / 9.51, 8.73 / 9.19 | 901.9 / 926.9 / 943.0 | 0 / 0 / 0 | 219,648 KiB |
| Docker MCP Gateway (`docker/mcp-gateway@sha256:bae58d80...`) | blocked | | | | | 9,644 KiB |
| Obot (`ghcr.io/obot-platform/obot:v0.30.0`) | blocked | | | | | |

Bifrost memory readings after each trial were 217,805 / 217,702 / 217,907 KiB, below the idle sample of 219,648 KiB. These are Docker `stats --no-stream` values recorded as `idle_rss_kib` and `post_trial_rss_kib`, not peak RSS. Bifrost latency varies across runner dispatches: the previous dispatch ([52288755219](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52288755219), commit `eb3773f`) measured echo p50 4.78 to 5.46 ms and tools/list 1,624 to 1,765 req/s, while this run measured 8.73 to 8.89 ms and 902 to 943 req/s. Both raw files are kept; neither is tuned.

Docker MCP Gateway started, resolved the `echo` tool through the upstream and answered tool calls in about 1.38 ms according to its container log. It is marked blocked because the concurrent `tools/list` step failed with a client `ReadTimeout`; no three-trial latency set exists for it yet. Reproduce with `python tests/competitive.py -v`.

Obot is blocked by setup, not by performance: it needs an IdP or local provider, then vMCP and server registration through its API before an MCP endpoint exists. Automated configuration is not implemented. Procedure: follow `docs.obot.ai/v0.30.0` installation and `mcp-gateway connect-clients`, then point the same client at `/mcp-connect/{id}`.

Fairness: rivals proxy the identical HTTP upstream, and the echo tool name is resolved from each gateway's `tools/list` because Bifrost prefixes client names (`eval-echo`). AnywhereMCP's own latency above uses native workspace tools; cross-product numbers stay indicative until an adapter exposes the same upstream through AnywhereMCP.

### Earlier dispatches

- Run [52288755219](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52288755219), commit `eb3773f`, generated 2026-12-28T11:50:29Z. Raw files: [`evaluation.json`](evaluation/2026-12-28-eb3773f/evaluation.json), [`evaluation.csv`](evaluation/2026-12-28-eb3773f/evaluation.csv), [`competitive.json`](evaluation/2026-12-28-eb3773f/competitive.json). Runner pauses inflated tails on read_file 1 KB (p99 21.2 ms), write_file 1 KB (p95 12.4 ms) and one concurrency-2 sample (max 265.6 ms) while p50 stayed low; the next dispatch returned to normal tails. Bifrost measured faster here than in the next run (echo p50 4.78 to 5.46 ms, tools/list 1,624 to 1,765 req/s). Kept as evidence and not used for headline numbers.
- Run [52163507518](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52163507518), commit `b56a73c`, generated 2026-12-27T20:01:09Z. Raw files: [`evaluation.json`](evaluation/2026-12-27-b56a73c/evaluation.json), [`evaluation.csv`](evaluation/2026-12-27-b56a73c/evaluation.csv), [`competitive.json`](evaluation/2026-12-27-b56a73c/competitive.json). Previous headline run: peak RSS 12,944 KiB, CPU 1.13 s; startup 21.8 ms, initialize p50 0.63 ms, read 1 KB p50 2.35 ms, concurrency 8 at 696.3 requests/s with 200/200 ok. Its p95/p99 were computed with the old exclusive quantile method, which could exceed the sample max; kept as evidence behind the new nearest-rank results.
- Run [52161842541](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52161842541), commit `ba3b854`, generated 2026-12-27T19:46:48Z. Raw files: [`evaluation.json`](evaluation/2026-12-27-ba3b854/evaluation.json), [`evaluation.csv`](evaluation/2026-12-27-ba3b854/evaluation.csv), [`competitive.json`](evaluation/2026-12-27-ba3b854/competitive.json). Runner pauses inflated tails on read, write and memory_save (p95 up to 304 ms while p50 stayed 1.7 to 2.9 ms); the next dispatch returned to normal ranges. Bifrost was also measured faster here than in the prior run (echo p50 5.16 to 5.70 ms, tools/list 1,509 to 1,736 req/s). Kept as evidence and not used for headline numbers.
- Run [52151803630](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52151803630), commit `6030d1c`, generated 2026-12-27T18:24:12Z. Raw files: [`evaluation.json`](evaluation/2026-12-27-6030d1c/evaluation.json), [`evaluation.csv`](evaluation/2026-12-27-6030d1c/evaluation.csv), [`competitive.json`](evaluation/2026-12-27-6030d1c/competitive.json). Peak RSS 13,068 KiB, CPU 1.01 s; startup 21.8 ms, initialize p50 0.60 ms, tools/list p50 0.66 ms, read 1 KB p50 2.56 ms, write 1 KB p50 2.74 ms, approval round trip p50 5.70 ms, 8 workers at 881.0 requests/s with 200/200 ok. Bifrost measured across three trials (echo p50 about 8.7 ms, tools/list about 900 req/s, idle RSS about 213 MiB).
- Run [52151082555](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52151082555), commit `2a786d6`, generated 2026-12-27T18:18:17Z. Raw files: [`evaluation.json`](evaluation/2026-12-27-2a786d6/evaluation.json), [`evaluation.csv`](evaluation/2026-12-27-2a786d6/evaluation.csv). Peak RSS 12,764 KiB, CPU 1.04 s; startup 22.2 ms, initialize p50 0.71 ms, tools/list p50 0.78 ms, read 1 KB p50 2.35 ms, write 1 KB p50 2.53 ms, approval round trip p50 5.34 ms, concurrency 8 at 916.8 requests/s with 200/200 ok.
- Run [52151383624](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52151383624), commit `6073353`, generated 2026-12-27T18:20:42Z. Raw files: [`evaluation.json`](evaluation/2026-12-27-6073353/evaluation.json), [`evaluation.csv`](evaluation/2026-12-27-6073353/evaluation.csv), [`competitive.json`](evaluation/2026-12-27-6073353/competitive.json). Bifrost measured for the first time (echo p50 8.32 to 8.53 ms, tools/list 930 to 962 requests/s); Docker MCP Gateway blocked on a client timeout (phase not yet labelled); peak RSS for Bifrost not yet parsed.

## Method

- Latency per scenario reports p50, p95, p99, min and max from the recorded samples. p50 is the median; p95 and p99 use nearest-rank, so they stay within the sample range. Earlier runs used `statistics.quantiles` exclusive extrapolation, which could report p99 above the sample max. Tool errors are detected at the JSON-RPC result level (`isError`) and in `structuredContent`, so an error reply is never counted as a successful call.
- File reads and writes cover 1 KB and 100 KB. The gateway caps text reads at 128 KiB by design. The 1 MB and 10 MB scenarios are named `read_file_*_over_cap`; they record how long the refusal takes, not a transfer. No large-file throughput claim is made.
- The concurrency ladder runs 1, 2, 4, 8, 16, 32 and 64 workers with 200 requests each. Successful, rejected and failed requests are counted separately next to the configured caps.
- Resource cost is the peak RSS and CPU seconds of the gateway process sampled during the ladder. For containers it is Docker's `MemUsage` reading, converted to KiB.
- Desktop evaluation uses three fresh state directories per run on Linux under Xvfb. Startup is measured to the visible `AnywhereMCP` window; idle RSS sums `/proc/<pid>/statm` for the app process and its descendants after a 3 second idle wait, with the main process also recorded. No browser-console comparison is made after D2 removed the browser console.
- Tunnel evaluation compares direct loopback HTTP with the public HTTPS route through a local TLS WebSocket relay for initialize, `list_files` and a 64 KiB `read_file`. Three warmup calls per side are excluded; direct uses plain HTTP keep-alive and the tunnel path uses TLS HTTPS keep-alive plus one relay hop and the gateway loopback listener. It does not include internet latency.
- Every report carries commit, platform, machine, CPU count and Python version. Repeated trials mean dispatching the workflow again; each run's artifact is kept as evidence and the raw JSON/CSV for the runs above are committed under `docs/evaluation/`.
- Retrieval-quality metrics (Recall@5, Precision@5, MRR, NDCG@5 against ground-truth labels) are planned, not implemented. No such claim is made yet.

## Run it

```sh
AMCP_EVAL_OUT=evaluation-results/local python tests/evaluation.py -v
```

Or dispatch the **Evaluations** workflow on GitHub. Competitive evaluation needs Docker:

```sh
AMCP_EVAL_COMPARE_OUT=evaluation-results/competitive python tests/competitive.py -v
```

Tunnel overhead evaluation:

```sh
AMCP_EVAL_TUNNEL_OUT=evaluation-results/tunnel python tests/tunnel_evaluation.py -v
```

Or dispatch the **Tunnel evaluation** workflow on GitHub. Soak testing is separate: dispatch the **Soak** workflow for the CI run (default 350 minutes inside GitHub's 360 minute job ceiling), or follow `RELIABILITY.md` for the 24 hour self-host procedure.

## Status (2026-12-28)

- Evaluation job: green on run `52289205998`; numbers above. The earlier dispatch `52288755219` is preserved under earlier dispatches because runner pauses inflated several tails.
- Tunnel evaluation job: green on run `52820039291`; numbers above. The earlier run `52819335453` is preserved as the pre-`TCP_NODELAY` measurement.
- Competitive job: green on run `52289205998`, with Bifrost measured and Docker MCP Gateway and Obot blocked for the reasons above. Bifrost is pinned to `maximhq/bifrost:v2.9.2`; non-200 or errored calls mark a product blocked.
- Soak: the first long CI soak, run [52165444543](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52165444543) on commit `e17fa53`, failed after 2 minutes. The cause was a test bug: `tests/soak.py` issued a read-only token and then asserted that `write_file` succeeded. Fixed in `ab5c0d4` (issue the token with `--write`) and `1276a0b` (resume approvals through `structuredContent` and restore allow rules each cycle). A 1 minute validation run [52197387933](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52197387933) on `1276a0b` passed: 106 cycles, 21 restarts, 6 hard kills, 106 RSS samples, peak RSS 11,892 KiB, raw file [`soak-1m.json`](evaluation/2026-12-28-1276a0b/soak-1m.json). Slope is reported for review only.
- The 360 minute CI run [52197806545](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52197806545) on `1276a0b` started 2026-12-28T00:50:37Z and was cancelled at the 360 minute job ceiling before `tests/soak.py` wrote a report (the script started 54 seconds after the job, so its 360 minute deadline fell after the job limit). The workflow now defaults to 350 minutes, rejects inputs above 350 before the job starts, and `tests/soak.py` defaults to 350.
- The 350 minute CI soak [52243092379](https://github.com/farrashaykar/AnywhereMCP/actions/runs/52243092379) on commit `fe065b8` completed 2026-12-28T12:44:02Z: 36,090 cycles, 7,218 restarts, 2,122 hard kills, 36,090 RSS samples, peak RSS 14,408 KiB (about 14.1 MiB, below the asserted 512 MiB ceiling), RSS slope 343.6 KiB/hour reported for review only. Raw file: [`soak-350m.json`](evaluation/2026-12-28-fe065b8/soak-350m.json). The 24 hour procedure remains self-hosted.

## Naming history

Runs before 2026-12-26 used `tests/bench.py`, the Benchmarks workflow and `bench-results/` artifacts. The suite was renamed to evaluation; old artifacts keep their old names.
