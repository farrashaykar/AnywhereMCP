"""Concurrency must be enforced across paths to the same gateway."""

import concurrent.futures
import json
import sys
import time
import unittest

import httpx
import integration


class AccessLimits(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        self.a = h.issue("--write", "--no-lease")
        self.b = h.issue("--write")
        self.hosts = ["first.example.org", "second.example.org"]

    def register(self):
        h = self.h
        h.cli("limits", "--tunnels", 2)
        for host in self.hosts:
            h.cli("tunnel", "--add", f"https://{host}/mcp")

    def remote(self, connection, number, tool="list_files", **kwargs):
        host = self.hosts[number]
        payload = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool, "arguments": kwargs},
        }
        r = self.h.client.post(
            self.h.endpoint,
            json=payload,
            headers={
                "Host": host,
                "Origin": "https://" + host,
                "Authorization": "Bearer " + connection["token"],
            },
        )
        return r.raise_for_status().json()["result"]

    def test_address_limit_and_restart(self):
        h = self.h
        self.assertEqual(
            h.owner()["concurrency"]["limits"],
            {"agents": 8, "calls": 8, "tunnels": 1, "idle_seconds": 0},
        )
        self.register()
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("tunnel", mode="add", url="https://third.example.org")
        for change in [
            {"agents": 0},
            {"tunnels": 1},
            {"calls": 9},
            {"idle_seconds": 3601},
        ]:
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner("limits", **change)
        h.stop()
        h.start()
        self.assertFalse(self.remote(self.a, 0)["isError"])
        self.assertFalse(self.remote(self.b, 1)["isError"])
        h.cli("tunnel", "--remove", "https://first.example.org")
        self.assertEqual(h.owner()["endpoint"], "https://second.example.org/mcp")
        with self.assertRaises(httpx.HTTPStatusError) as err:
            self.remote(self.a, 0)
        self.assertEqual(err.exception.response.status_code, 403)

    def test_exclusive_across_tunnels_and_chat(self):
        h = self.h
        self.register()
        h.cli("limits", "--agents", 1, "--idle-seconds", 60)
        self.assertFalse(self.remote(self.a, 0)["isError"])
        self.assertTrue(self.remote(self.b, 1)["isError"])
        self.assertTrue(h.call(self.b["token"], "list_files")["isError"])
        self.assertFalse(self.remote(self.a, 1)["isError"])
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("run_proposal", token=self.b["token"], tool="list_files", args={})
        active = json.loads(h.cli("limits"))["active"]
        self.assertEqual(active[0]["id"], self.a["id"])
        h.cli("release-slot", self.a["id"])
        self.assertFalse(self.remote(self.b, 1)["isError"])
        h.owner("revoke", id=self.b["id"])
        self.assertFalse(self.remote(self.a, 0)["isError"])
        h.stop()
        h.start()
        self.assertEqual(h.owner()["concurrency"]["limits"]["agents"], 1)
        self.assertEqual(h.owner()["concurrency"]["active"], [])
        self.assertIsNone(h.owner()["agents"][0]["expires"])

    def test_exclusive_race_and_timeout(self):
        h = self.h
        h.owner("limits", agents=1, idle_seconds=1)
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results = list(
                pool.map(
                    lambda agent: h.call(agent["token"], "list_files"), [self.a, self.b]
                )
            )
        self.assertEqual(sum(not r["isError"] for r in results), 1)
        other = self.a if results[0]["isError"] else self.b
        time.sleep(1.15)
        self.assertFalse(h.call(other["token"], "list_files")["isError"])

    def test_parallel_guard_and_zero_idle(self):
        h = self.h
        h.stop()
        args = ["-I", "-c", "import time;time.sleep(1.5)"]
        (h.home / "jobs.toml").write_text(
            f'[wait]\nprogram={json.dumps(sys.executable)}\ntool="run_task"\nseconds=5\nargs={json.dumps(args)}\n'
        )
        h.start()
        p = h.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        h.owner("policy", **p)
        h.owner("limits", calls=1, idle_seconds=0, agents=2)
        with concurrent.futures.ThreadPoolExecutor(1) as pool:
            future = pool.submit(h.call, self.a["token"], "run_task", name="wait")
            for _ in range(100):
                if h.owner()["concurrency"]["active"]:
                    break
                time.sleep(0.01)
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner("release_slot", id=self.a["id"])
            self.assertTrue(h.call(self.a["token"], "list_files")["isError"])
            self.assertTrue(h.call(self.b["token"], "list_files")["isError"])
            h.owner("limits", calls=2)
            self.assertFalse(h.call(self.b["token"], "list_files")["isError"])
            self.assertTrue(future.result()["structuredContent"]["ok"])
        self.assertFalse(h.owner()["concurrency"]["active"])


if __name__ == "__main__":
    unittest.main()
