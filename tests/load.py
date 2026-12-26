"""Repeatable local smoke evaluation. Only uses disposable state and synthetic data."""

import json
import unittest
from concurrent.futures import ThreadPoolExecutor
from statistics import median, quantiles
from time import perf_counter

import integration


class Load(unittest.TestCase):
    def test_reads_and_approval_pressure(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        tokens = [h.issue()["token"] for _ in range(6)]

        def listing(i):
            start = perf_counter()
            r = h.call(tokens[i % len(tokens)], "list_files")
            self.assertEqual(r["structuredContent"]["entries"], ["readme.md"])
            return 1000 * (perf_counter() - start)

        with ThreadPoolExecutor(6) as pool:
            began = perf_counter()
            latencies = list(pool.map(listing, range(300)))
            elapsed = perf_counter() - began
            print(
                json.dumps(
                    {
                        "requests": len(latencies),
                        "concurrency": 6,
                        "requests_per_second": round(len(latencies) / elapsed, 1),
                        "median_ms": round(median(latencies), 2),
                        "p95_ms": round(quantiles(latencies, n=20)[-1], 2),
                    }
                )
            )

            def queue(i):
                return h.call(tokens[i % len(tokens)], "read_file", path=f"note-{i}.md")

            results = list(pool.map(queue, range(120)))
        self.assertEqual(sum(not r["isError"] for r in results), 32)
        self.assertEqual(len(h.owner()["approvals"]), 32)
        self.assertEqual(len(h.owner()["history"]["runs"]), 100)
        oversized = h.client.post(
            h.endpoint,
            headers={"Authorization": "Bearer " + tokens[0]},
            json={"payload": "x" * 262145},
        )
        self.assertEqual(oversized.status_code, 413)
        h.cli("pause")
        self.assertFalse(h.owner()["approvals"])
        self.assertTrue(h.call(tokens[0], "list_files")["isError"])
        h.cli("resume")
        listing(0)


if __name__ == "__main__":
    unittest.main()
