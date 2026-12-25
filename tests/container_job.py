"""Opt-in Docker smoke test using an explicitly supplied local BusyBox image ID."""

import json
import os
import shutil
import unittest

import integration


@unittest.skipUnless(
    os.getenv("AMCP_TEST_BUSYBOX"), "set AMCP_TEST_BUSYBOX to a local BusyBox image ID"
)
class Containers(unittest.TestCase):
    def test_docker_job(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        (h.home / "jobs.toml").write_text(
            """[limits]
program = {}
args = ["/bin/sh", "-ec", "id -u; ulimit -v; ulimit -n; ulimit -t; test ! -e /var/run/docker.sock; test ! -e /workspace; test ! -e /sys/class/net/eth0; touch /tmp/ok; ! touch /root-test"]
tool = "run_task"
seconds = 15
[limits.container]
memory_mib = 64
image = {}
""".format(
                json.dumps(shutil.which("docker")),
                json.dumps(os.environ["AMCP_TEST_BUSYBOX"]),
            )
        )
        h.start()
        p = h.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        h.owner("policy", **p)
        token = h.issue("--write", "--job", "limits")["token"]
        result = h.call(token, "run_task", name="limits")["structuredContent"]
        self.assertTrue(result["ok"], result)
        self.assertEqual(result["stdout"].splitlines(), ["65534", "65536", "128", "15"])


if __name__ == "__main__":
    unittest.main()
