"""Automatic Quick Tunnel lifecycle with a fake helper binary."""

import json
import os
import stat
import time
import unittest

import httpx
import integration


class QuickTunnel(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        self.fake = h.root / "fake-cloudflared"
        self.host_file = h.root / "fake-cloudflared.host"
        self.host_file.write_text("quick-one.trycloudflare.com")
        self.fake.write_text(
            "#!/bin/sh\n"
            'host=$(cat "$0.host")\n'
            'echo "INF |  https://$host  |" >&2\n'
            "trap 'exit 0' TERM INT\n"
            "while true; do sleep 1; done\n"
        )
        self.fake.chmod(self.fake.stat().st_mode | stat.S_IXUSR)
        self.env = {"AMCP_CLOUDFLARED_BIN": str(self.fake)}
        h.start(self.env)

    def wait_state(self, state, timeout=10):
        deadline = time.time() + timeout
        while time.time() < deadline:
            snapshot = self.h.owner()
            if snapshot["quick_tunnel"]["state"] == state:
                return snapshot
            time.sleep(0.05)
        self.fail(f"Quick Tunnel did not reach {state}: {self.h.owner()['quick_tunnel']}")

    def test_lifecycle_restart_and_cleanup_keep_token(self):
        h = self.h
        token = h.issue("--read-only")["token"]
        result = h.owner("quick_tunnel", action="start")
        self.assertIn(result["state"], ("starting", "on"))
        snapshot = self.wait_state("on")
        self.assertEqual(snapshot["quick_tunnel"]["provider"], "cloudflare")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-one.trycloudflare.com/mcp",
        )
        self.assertEqual(
            snapshot["tunnels"], ["https://quick-one.trycloudflare.com/mcp"]
        )
        self.assertTrue((h.home / "quick.toml").is_file())
        self.assertFalse(h.call(token, "list_files")["isError"])

        stopped = h.owner("quick_tunnel", action="stop")
        self.assertEqual(stopped["state"], "off")
        self.assertFalse(stopped["enabled"])
        snapshot = h.owner()
        self.assertEqual(snapshot["tunnels"], [])
        self.assertEqual(len(snapshot["agents"]), 1)
        self.assertFalse(h.call(token, "list_files")["isError"])

        h.owner("quick_tunnel", action="start")
        self.wait_state("on")
        h.stop()
        h.start(self.env)
        snapshot = self.wait_state("on")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-one.trycloudflare.com/mcp",
        )
        self.assertEqual(len(snapshot["agents"]), 1)
        self.assertFalse(h.call(token, "list_files")["isError"])

        # Restart while enabled with a new URL must replace the old allowlist
        # host even when the tunnel hostname limit is one.
        h.stop()
        self.host_file.write_text("quick-two.trycloudflare.com")
        h.start(self.env)
        snapshot = self.wait_state("on")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-two.trycloudflare.com/mcp",
        )
        self.assertEqual(
            snapshot["tunnels"], ["https://quick-two.trycloudflare.com/mcp"]
        )
        self.assertEqual(len(snapshot["agents"]), 1)
        self.assertFalse(h.call(token, "list_files")["isError"])

        cleaned = h.owner("quick_tunnel", action="cleanup")
        self.assertEqual(cleaned["state"], "off")
        self.assertFalse(cleaned["configured"])
        self.assertFalse((h.home / "quick.toml").exists())
        self.assertEqual(h.owner()["tunnels"], [])
        self.assertEqual(len(h.owner()["agents"]), 1)
        self.assertFalse(h.call(token, "list_files")["isError"])

        for bad in (
            {"action": "start", "extra": True},
            {"action": "unknown"},
            {},
        ):
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner("quick_tunnel", **bad)

    def test_kill_switch_stops_and_disables_quick_tunnel(self):
        h = self.h
        token = h.issue("--read-only")["token"]
        h.owner("quick_tunnel", action="start")
        self.wait_state("on")
        locked = json.loads(h.cli("kill-switch"))
        self.assertTrue(locked["locked"])
        snapshot = h.owner()
        self.assertEqual(snapshot["quick_tunnel"]["state"], "stopped")
        self.assertFalse(snapshot["quick_tunnel"]["enabled"])
        self.assertEqual(snapshot["tunnels"], [])
        self.assertEqual(snapshot["agents"], [])
        with self.assertRaises(httpx.HTTPStatusError):
            h.call(token, "list_files")
        h.cli("unlock")
        h.cli("resume")
        h.stop()
        h.start(self.env)
        snapshot = h.owner()
        self.assertEqual(snapshot["quick_tunnel"]["state"], "off")
        self.assertFalse(snapshot["quick_tunnel"]["enabled"])
        self.assertEqual(snapshot["tunnels"], [])


if __name__ == "__main__":
    unittest.main()
