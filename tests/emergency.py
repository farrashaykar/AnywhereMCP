import concurrent.futures
import json
import sys
import time
import unittest

import httpx
import integration


class Emergency(unittest.TestCase):
    def setUp(self):
        h = self.h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()

    def test_lock_survives_restart(self):
        h = self.h
        token = h.issue("--no-lease")["token"]
        rid = h.call(token, "read_file", path="readme.md")["structuredContent"]["id"]
        h.owner("approve", id=rid)
        response = json.loads(h.cli("kill-switch"))
        self.assertEqual(response, {"locked": True, "revoked": 1})
        h.stop()
        h.start()
        self.assertTrue(h.owner()["locked"])
        self.assertTrue(h.owner()["policy"]["paused"])
        for op, args in [
            ("issue", {"name": "blocked"}),
            ("policy", {**h.owner()["policy"], "paused": False}),
            ("desktop", {"action": "start"}),
        ]:
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner(op, **args)
        h.cli("unlock")
        self.assertTrue(h.owner()["policy"]["paused"])
        h.cli("resume")
        with self.assertRaises(httpx.HTTPStatusError):
            h.call(token, "list_files")
        self.assertFalse(h.call(h.issue()["token"], "list_files")["isError"])

    def test_interrupt_agent_and_scheduler(self):
        h = self.h
        h.stop()

        def job(name):
            code = f"import time,pathlib;pathlib.Path('{name}.start').touch();time.sleep(2);pathlib.Path('{name}.end').touch()"
            code = f"import subprocess,sys;subprocess.run([sys.executable,'-I','-c',{code!r}])"
            return f'[{name}]\nprogram={json.dumps(sys.executable)}\nargs={json.dumps(["-I", "-c", code])}\ntool="run_task"\nseconds=8\n'

        (h.home / "jobs.toml").write_text(job("scheduled") + job("interactive"))
        h.start()
        p = h.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        h.owner("policy", **p)
        token = h.issue("--write")["token"]
        wid = h.owner("workflow_save", name="Build", steps=["scheduled"], minutes=10)[
            "id"
        ]
        h.owner("workflow_run", id=wid)
        with concurrent.futures.ThreadPoolExecutor(1) as pool:
            call = pool.submit(h.call, token, "run_task", name="interactive")
            for _ in range(100):
                if len(list(h.workspace.glob("*.start"))) == 2:
                    break
                time.sleep(0.02)
            self.assertEqual(len(list(h.workspace.glob("*.start"))), 2)
            h.owner("kill_switch")
            self.assertTrue(call.result(timeout=2)["isError"])
        time.sleep(2.1)
        self.assertFalse(list(h.workspace.glob("*.end")))
        w = h.owner()["workflows"][0]
        self.assertEqual((w["state"], w["minutes"], w["next_at"]), ("stopped", 0, None))

    def test_job_timeout_kills_process_tree(self):
        h = self.h
        h.stop()
        code = "import time,pathlib;pathlib.Path('timeout.start').touch();time.sleep(2);pathlib.Path('timeout.end').touch()"
        code = f"import subprocess,sys;subprocess.run([sys.executable,'-I','-c',{code!r}])"
        job = f'[timeout]\nprogram={json.dumps(sys.executable)}\nargs={json.dumps(["-I", "-c", code])}\ntool="run_task"\nseconds=1\n'
        (h.home / "jobs.toml").write_text(job)
        h.start()
        p = h.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        h.owner("policy", **p)
        token = h.issue("--write")["token"]
        result = h.call(token, "run_task", name="timeout")
        self.assertTrue(result["isError"])
        self.assertIn("timed out", json.dumps(result).lower())
        time.sleep(1.5)
        self.assertTrue((h.workspace / "timeout.start").exists())
        self.assertFalse((h.workspace / "timeout.end").exists())


if __name__ == "__main__":
    unittest.main()
