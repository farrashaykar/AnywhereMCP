"""Long-running reliability soak. Disposable state and synthetic data only.

Duration: $AMCP_SOAK_MINUTES (default 350; leaves room for setup and artifact
upload inside the 360 minute GitHub Actions job ceiling).
Cycles mix MCP reads/writes/memory/approvals with periodic restarts and one
hard kill per 17 cycles to exercise crash recovery. Reports RSS trend for leak
review; a hard RSS ceiling and the approval/run caps are asserted. The 24 h
variant is the same script on a self-hosted machine (docs/RELIABILITY.md).
"""

import json
import os
import random
import signal
import time
import unittest
from pathlib import Path

import integration


def rss_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return None


class Soak(unittest.TestCase):
    def test_soak(self):
        minutes = float(os.environ.get("AMCP_SOAK_MINUTES", "350"))
        deadline = time.monotonic() + minutes * 60
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        (h.workspace / "soak.txt").write_text("soak baseline")
        token = h.issue("--write", "--no-lease")["token"]
        policy = h.owner()["policy"]
        for tool in ("list_files", "read_file", "write_file", "memory_save"):
            policy["rules"][tool] = "allow"
        h.owner("policy", **policy)
        samples, cycles, restarts, crashes, notes = [], 0, 0, 0, []
        rng = random.Random(1234)

        def call(tool, **args):
            return h.call(token, tool, **args)

        while time.monotonic() < deadline:
            cycles += 1
            policy = h.owner()["policy"]
            policy["rules"]["list_files"] = "allow"
            policy["rules"]["read_file"] = "allow"
            policy["rules"]["write_file"] = "allow"
            policy["rules"]["memory_save"] = "allow"
            h.owner("policy", **policy)
            for i in range(20):
                self.assertFalse(call("list_files")["isError"])
                self.assertFalse(call("read_file", path="soak.txt")["isError"])
                self.assertFalse(call(
                    "write_file", path=f"soak-{cycles}-{i}.txt", content="z" * 2048,
                    expected_sha256="new",
                )["isError"])
                saved = call("memory_save", body=f"soak cycle {cycles} note {i}")
                self.assertFalse(saved["isError"])
                notes.append(saved["structuredContent"]["saved"])
            if len(notes) >= 500:
                for note_id in notes[:100]:
                    h.owner("forget", id=note_id)
                notes = notes[100:]
            policy = h.owner()["policy"]
            policy["rules"]["list_files"] = "ask"
            h.owner("policy", **policy)
            pending = call("list_files")
            rid = pending["structuredContent"]["id"]
            h.owner("approve", id=rid)
            self.assertIn(
                "entries", call("approval_resume", id=rid)["structuredContent"]
            )
            state = h.owner()
            self.assertLessEqual(len(state["approvals"]), 32)
            self.assertLessEqual(len(state["history"]["runs"]), 100)
            rss = rss_kib(h.proc.pid)
            if rss:
                samples.append({"at": time.time(), "rss_kib": rss})
                self.assertLess(rss, 512 * 1024, "RSS ceiling exceeded")
            if cycles % 5 == 0:
                h.stop()
                h.start()
                restarts += 1
            if cycles % 17 == 0:
                h.proc.send_signal(signal.SIGKILL)
                h.proc.wait(timeout=10)
                h.start()
                crashes += 1
                # Crash recovery must not replay approved work.
                self.assertEqual(len(h.owner()["approvals"]), 0)
            time.sleep(rng.uniform(0.1, 0.5))

        slope = None
        if len(samples) >= 10:
            xs = [s["at"] - samples[0]["at"] for s in samples]
            ys = [s["rss_kib"] for s in samples]
            mean_x, mean_y = sum(xs) / len(xs), sum(ys) / len(ys)
            denom = sum((x - mean_x) ** 2 for x in xs)
            if denom:
                slope = sum((x - mean_x) * (y - mean_y) for x, y in zip(xs, ys)) / denom
        out = Path(os.environ.get("AMCP_EVAL_SOAK_OUT", "evaluation-results/soak"))
        out.mkdir(parents=True, exist_ok=True)
        report = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "minutes_requested": minutes,
            "cycles": cycles,
            "restarts": restarts,
            "hard_kills": crashes,
            "rss_samples": len(samples),
            "rss_slope_kib_per_hour": round(slope * 3600, 1) if slope is not None else None,
            "peak_rss_kib": max((s["rss_kib"] for s in samples), default=None),
            "note": "slope is reported for review, not asserted; caps and RSS ceiling are asserted",
        }
        (out / "soak.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report))


if __name__ == "__main__":
    unittest.main()
