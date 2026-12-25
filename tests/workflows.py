"""Workflow execution and restart tests. All jobs use an isolated test directory."""

import json
import sqlite3
import sys
import time
import unittest

import httpx
import integration


class Pipelines(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        self.jobs = h.home / "jobs.toml"
        rows = []
        for name, script in {
            "build": "open('artifact.txt','w').write('built')",
            "deploy": "import shutil;shutil.copy('artifact.txt','published.txt')",
            "broken": "raise SystemExit(1)",
            "slow": "import time;time.sleep(1)",
        }.items():
            rows.append(
                f'[{name}]\nprogram={json.dumps(sys.executable)}\ntool="run_task"\nargs={json.dumps(["-I", "-c", script])}\nseconds=4\nworkflow_only=true\n'
            )
        self.jobs.write_text("".join(rows))
        h.start()
        self.pipeline = {
            "name": "Publish sample",
            "steps": ["build", "deploy"],
            "minutes": 0,
        }
        self.published = h.workspace / "published.txt"

    def allow(self):
        policy = self.h.owner()["policy"]
        policy["rules"]["run_task"] = "allow"
        self.h.owner("policy", **policy)

    def until(self, state):
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            flow = self.h.owner()["workflows"][0]
            if flow["state"] == state:
                return flow
            time.sleep(0.05)
        self.fail(f"Expected {state}, saw {flow}")

    def test_owner_pipeline(self):
        h = self.h
        wid = h.owner("workflow_save", **self.pipeline)["id"]
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("workflow_run", id=wid)
        self.allow()
        self.assertTrue(
            h.call(h.issue("--write")["token"], "run_task", name="deploy")["isError"]
        )
        h.cli("workflow", "run", wid)
        self.assertEqual(self.until("ok")["position"], 2)
        self.assertEqual(self.published.read_text(), "built")
        self.assertEqual(
            json.loads(h.cli("workflows"))[0]["name"], self.pipeline["name"]
        )
        h.cli("workflow", "delete", wid)
        self.assertEqual(h.owner()["workflows"], [])

    def test_stop_and_failure(self):
        h = self.h
        self.allow()
        for first in ["slow", "broken"]:
            wid = h.owner(
                "workflow_save", **dict(self.pipeline, steps=[first, "build", "deploy"])
            )["id"]
            h.owner("workflow_run", id=wid)
            if first == "slow":
                self.until("running")
                h.owner("workflow_stop", id=wid)
                self.until("stopped")
            else:
                self.until("failed")
            self.assertFalse(self.published.exists())
            h.owner("workflow_delete", id=wid)

    def test_interval_and_changed_registration(self):
        h = self.h
        self.allow()
        h.owner("workflow_save", **dict(self.pipeline, minutes=1))
        h.stop()

        def make_due():
            with sqlite3.connect(h.home / "gateway.db") as db:
                db.execute("UPDATE workflows SET next_at=unixepoch()-1")

        make_due()
        h.start()
        self.assertIsNotNone(self.until("ok")["next_at"])
        self.assertTrue(self.published.exists())
        h.stop()
        self.jobs.write_text(self.jobs.read_text().replace("seconds=4", "seconds=3"))
        make_due()
        h.start()
        self.assertIsNone(self.until("changed")["next_at"])

    def test_crash_never_replays_active_steps(self):
        h = self.h
        self.allow()
        wid = h.owner(
            "workflow_save",
            **dict(self.pipeline, steps=["slow", "build", "deploy"], minutes=1),
        )["id"]
        h.owner("workflow_run", id=wid)
        self.until("running")
        h.stop()
        h.start()
        self.assertIsNone(self.until("interrupted")["next_at"])
        self.assertFalse(self.published.exists())


if __name__ == "__main__":
    unittest.main()
