"""Reproducible evaluation suite. Synthetic data and disposable state only.

Writes raw JSON + CSV to $AMCP_EVAL_OUT (default evaluation-results/local) with
environment metadata. Configured concurrency caps are reported separately
from observed capacity: requests rejected by policy are counted, not hidden.
Text tools cap at 128 KiB by design, so 1 MB / 10 MB workloads measure limit
enforcement, not throughput.
"""

import csv
import json
import os
import platform
import statistics
import subprocess
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import integration

SIZES = {"1kb": 1024, "100kb": 100 * 1024, "1mb": 1024 * 1024, "10mb": 10 * 1024 * 1024}
LADDER = [1, 2, 4, 8, 16, 32, 64]


def stats(latencies):
    if not latencies:
        return {}
    ordered = sorted(latencies)
    quant = statistics.quantiles(ordered, n=100) if len(ordered) >= 2 else ordered
    return {
        "count": len(ordered),
        "min_ms": round(ordered[0], 3),
        "p50_ms": round(statistics.median(ordered), 3),
        "p95_ms": round(quant[94], 3) if len(quant) >= 95 else round(ordered[-1], 3),
        "p99_ms": round(quant[98], 3) if len(quant) >= 99 else round(ordered[-1], 3),
        "max_ms": round(ordered[-1], 3),
    }


def rss_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return None


def cpu_seconds(pid):
    try:
        fields = Path(f"/proc/{pid}/stat").read_text().split()
        ticks = os.sysconf("SC_CLK_TCK")
        return (int(fields[13]) + int(fields[14])) / ticks
    except (OSError, IndexError, ValueError):
        return None


class Evaluation(unittest.TestCase):
    def test_suite(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        for name, size in SIZES.items():
            (h.workspace / f"file-{name}.txt").write_text("x" * size)
        token = h.issue("--write")["token"]
        policy = h.owner()["policy"]
        for tool in ("list_files", "read_file", "write_file", "memory_save", "memory_search"):
            policy["rules"][tool] = "allow"
        h.owner("policy", **policy)
        rows = []
        scenarios = {}

        def record(name, latencies, **extra):
            entry = {"scenario": name, **stats(latencies), **extra}
            scenarios[name] = entry
            rows.append(entry)

        def timed(fn):
            began = perf_counter()
            result = fn()
            return 1000 * (perf_counter() - began), result

        # Startup (restart of an initialized state directory).
        h.stop()
        began = perf_counter()
        h.start()
        record("gateway_startup_ms", [1000 * (perf_counter() - began)])

        def rpc(method, params=None):
            payload = {"jsonrpc": "2.0", "id": 1, "method": method}
            if params is not None:
                payload["params"] = params
            return h.client.post(
                h.endpoint,
                headers={"Authorization": f"Bearer {token}"},
                json=payload,
            ).json()

        lat = []
        for _ in range(30):
            ms, reply = timed(lambda: rpc("initialize", {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "evaluation", "version": "1"},
            }))
            self.assertIn("result", reply)
            lat.append(ms)
        record("mcp_initialize", lat)

        lat = []
        for _ in range(30):
            ms, reply = timed(lambda: rpc("tools/list"))
            self.assertIn("result", reply)
            lat.append(ms)
        record("mcp_tools_list", lat)

        def call(tool, **args):
            return rpc("tools/call", {"name": tool, "arguments": args})

        for name in SIZES:
            lat, rejected = [], 0
            for _ in range(20):
                ms, reply = timed(lambda: call("read_file", path=f"file-{name}.txt"))
                result = reply.get("result", {})
                err = (
                    bool(reply.get("error"))
                    or result.get("isError")
                    or result.get("structuredContent", {}).get("isError")
                )
                if err:
                    rejected += 1
                lat.append(ms)
            if SIZES[name] > 128 * 1024:
                self.assertEqual(rejected, 20, "128 KiB cap must reject oversized reads")
                record(
                    f"read_file_{name}_over_cap",
                    lat,
                    rejected=rejected,
                    note="rejected by the 128 KiB text cap by design; latency is the enforcement round-trip, not a transfer",
                )
            else:
                self.assertEqual(rejected, 0)
                record(f"read_file_{name}", lat, rejected=rejected, note="within 128 KiB cap")

        for name in ("1kb", "100kb"):
            lat = []
            for i in range(20):
                path = f"write-{name}-{i}.txt"
                ms, reply = timed(lambda: call(
                    "write_file", path=path, content="y" * SIZES[name],
                    expected_sha256="new",
                ))
                self.assertFalse(reply["result"]["structuredContent"].get("isError"))
                lat.append(ms)
            record(f"write_file_{name}", lat)

        # Approval round trip, automated owner decision.
        policy = h.owner()["policy"]
        policy["rules"]["list_files"] = "ask"
        h.owner("policy", **policy)
        lat = []
        for _ in range(10):
            began = perf_counter()
            pending = call("list_files")["result"]["structuredContent"]
            rid = pending["id"]
            h.owner("approve", id=rid)
            done = call("approval_resume", id=rid)["result"]["structuredContent"]
            self.assertIn("entries", done)
            lat.append(1000 * (perf_counter() - began))
        record("approval_round_trip", lat)
        policy["rules"]["list_files"] = "allow"
        h.owner("policy", **policy)

        # SQLite-backed memory write and keyword retrieval.
        lat = []
        for i in range(200):
            ms, reply = timed(lambda: call(
                "memory_save", body=f"evaluation note {i} about sqlite topic {i % 7}",
            ))
            self.assertFalse(reply["result"]["structuredContent"].get("isError"))
            lat.append(ms)
        record("memory_save", lat)
        lat = []
        for _ in range(30):
            ms, reply = timed(lambda: call("memory_search", query="sqlite topic 3"))
            self.assertIn("items", reply["result"]["structuredContent"])
            lat.append(ms)
        record("memory_search_keyword", lat)

        # Concurrency ladder: configured caps vs observed rejections.
        tokens = [h.issue()["token"] for _ in range(max(LADDER))]
        peak = {"rss_kib": rss_kib(h.proc.pid)}
        stop = threading.Event()

        def sample():
            while not stop.is_set():
                value = rss_kib(h.proc.pid)
                if value:
                    peak["rss_kib"] = max(peak["rss_kib"] or 0, value)
                time.sleep(0.2)

        sampler = threading.Thread(target=sample, daemon=True)
        sampler.start()
        cpu_before = cpu_seconds(h.proc.pid)
        for concurrency in LADDER:
            lat, rejected, failed = [], 0, 0

            def listing(i):
                began = perf_counter()
                reply = h.client.post(
                    h.endpoint,
                    headers={"Authorization": f"Bearer {tokens[i % concurrency]}"},
                    json={"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": "list_files", "arguments": {}}},
                )
                ms = 1000 * (perf_counter() - began)
                if reply.status_code == 429:
                    return ms, "rejected"
                body = reply.json()
                result = body.get("result", {})
                content = result.get("structuredContent", {})
                if body.get("error") or result.get("isError") or content.get("isError"):
                    return ms, "rejected" if content.get("busy") else "failed"
                return ms, "ok"

            with ThreadPoolExecutor(concurrency) as pool:
                began = perf_counter()
                outcomes = list(pool.map(listing, range(200)))
                elapsed = perf_counter() - began
            for ms, outcome in outcomes:
                lat.append(ms)
                rejected += outcome == "rejected"
                failed += outcome == "failed"
            record(
                f"list_files_concurrency_{concurrency}",
                lat,
                concurrency=concurrency,
                requests_per_second=round(200 / elapsed, 1),
                ok=200 - rejected - failed,
                rejected=rejected,
                failed=failed,
            )
        stop.set()
        sampler.join(timeout=2)
        cpu_after = cpu_seconds(h.proc.pid)

        out = Path(os.environ.get("AMCP_EVAL_OUT", "evaluation-results/local"))
        out.mkdir(parents=True, exist_ok=True)
        commit = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True,
        ).stdout.strip()
        report = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "commit": commit,
            "platform": platform.platform(),
            "machine": platform.machine(),
            "cpu_count": os.cpu_count(),
            "python": platform.python_version(),
            "configured_caps": {"agents": 8, "calls": 8, "http_inflight": 8},
            "text_tool_cap_bytes": 128 * 1024,
            "peak_rss_kib": peak["rss_kib"],
            "cpu_seconds_delta": (
                round(cpu_after - cpu_before, 3)
                if cpu_before is not None and cpu_after is not None else None
            ),
            "scenarios": scenarios,
        }
        (out / "evaluation.json").write_text(json.dumps(report, indent=2) + "\n")
        with (out / "evaluation.csv").open("w", newline="") as handle:
            writer = csv.DictWriter(handle, fieldnames=sorted({k for r in rows for k in r}))
            writer.writeheader()
            writer.writerows(rows)
        print(json.dumps({"out": str(out), "scenarios": len(scenarios),
                          "peak_rss_kib": peak["rss_kib"]}))


if __name__ == "__main__":
    unittest.main()
