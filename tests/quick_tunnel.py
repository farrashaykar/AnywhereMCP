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
        self.bin_dir = h.root / "bin"
        self.bin_dir.mkdir()
        ssh = self.bin_dir / "ssh"
        ssh.write_text(
            "#!/bin/sh\n"
            'for arg in "$@"; do\n'
            '  case "$arg" in\n'
            '    nokey@localhost.run) echo "tunneled with tls termination, https://quick-lr.app.lhr.life"; break;;\n'
            '    free.pinggy.io) echo "https://quick-pg.run.pinggy-free.link"; break;;\n'
            "  esac\n"
            "done\n"
            "echo fake > quick_known_hosts\n"
            "trap 'exit 0' TERM INT\n"
            "while true; do sleep 1; done\n"
        )
        ssh.chmod(ssh.stat().st_mode | stat.S_IXUSR)
        keygen = self.bin_dir / "ssh-keygen"
        keygen.write_text(
            "#!/bin/sh\n"
            'path=""\n'
            'while [ $# -gt 0 ]; do\n'
            '  if [ "$1" = "-f" ]; then shift; path="$1"; fi\n'
            "  shift\n"
            "done\n"
            'if [ -n "$path" ]; then\n'
            '  printf "FAKE PRIVATE KEY\\n" > "$path"\n'
            '  printf "ssh-ed25519 AAAA fake\\n" > "$path.pub"\n'
            "fi\n"
            "exit 0\n"
        )
        keygen.chmod(keygen.stat().st_mode | stat.S_IXUSR)
        self.env = {
            "AMCP_CLOUDFLARED_BIN": str(self.fake),
            "PATH": str(self.bin_dir) + os.pathsep + os.environ.get("PATH", ""),
        }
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
        providers = {
            item["id"]: item["available"]
            for item in snapshot["quick_tunnel"]["providers"]
        }
        self.assertEqual(
            providers, {"cloudflare": True, "localhostrun": True, "pinggy": True}
        )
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

    def test_ssh_providers_switch_and_cleanup(self):
        h = self.h
        token = h.issue("--read-only")["token"]
        result = h.owner("quick_tunnel", action="start", provider="localhostrun")
        self.assertEqual(result["provider"], "localhostrun")
        snapshot = self.wait_state("on")
        self.assertEqual(snapshot["quick_tunnel"]["provider"], "localhostrun")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-lr.app.lhr.life/mcp",
        )
        self.assertEqual(snapshot["tunnels"], ["https://quick-lr.app.lhr.life/mcp"])
        self.assertFalse(h.call(token, "list_files")["isError"])

        h.owner("quick_tunnel", action="stop")
        self.assertEqual(h.owner()["tunnels"], [])
        h.owner("quick_tunnel", action="start", provider="pinggy")
        snapshot = self.wait_state("on")
        self.assertEqual(snapshot["quick_tunnel"]["provider"], "pinggy")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-pg.run.pinggy-free.link/mcp",
        )
        self.assertEqual(
            snapshot["tunnels"], ["https://quick-pg.run.pinggy-free.link/mcp"]
        )
        key = h.home / "quick_ssh_key"
        self.assertTrue(key.is_file())
        self.assertEqual(stat.S_IMODE(key.stat().st_mode), 0o600)
        self.assertTrue((h.home / "quick_known_hosts").is_file())
        self.assertFalse(h.call(token, "list_files")["isError"])

        # Switching provider while active must replace the old hostname.
        h.owner("quick_tunnel", action="start", provider="localhostrun")
        snapshot = self.wait_state("on")
        self.assertEqual(snapshot["quick_tunnel"]["provider"], "localhostrun")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://quick-lr.app.lhr.life/mcp",
        )
        self.assertEqual(snapshot["tunnels"], ["https://quick-lr.app.lhr.life/mcp"])
        self.assertEqual(len(snapshot["agents"]), 1)

        cleaned = h.owner("quick_tunnel", action="cleanup")
        self.assertFalse(cleaned["configured"])
        self.assertFalse((h.home / "quick.toml").exists())
        self.assertFalse(key.exists())
        self.assertFalse((h.home / "quick_ssh_key.pub").exists())
        self.assertFalse((h.home / "quick_known_hosts").exists())
        self.assertEqual(h.owner()["tunnels"], [])
        self.assertEqual(len(h.owner()["agents"]), 1)
        self.assertFalse(h.call(token, "list_files")["isError"])

        for bad in (
            {"action": "start", "provider": "evil"},
            {"action": "start", "provider": 1},
            {"action": "stop", "provider": "pinggy"},
        ):
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner("quick_tunnel", **bad)

    def test_helper_exit_clears_stale_host(self):
        h = self.h
        token = h.issue("--read-only")["token"]
        exiting = h.root / "exiting-cloudflared"
        exiting.write_text(
            "#!/bin/sh\n"
            'echo "INF |  https://exiting-test.trycloudflare.com  |" >&2\n'
            "sleep 1\n"
            "exit 1\n"
        )
        exiting.chmod(exiting.stat().st_mode | stat.S_IXUSR)
        h.stop()
        h.start({**self.env, "AMCP_CLOUDFLARED_BIN": str(exiting)})
        h.owner("quick_tunnel", action="start")
        snapshot = self.wait_state("error")
        self.assertTrue(snapshot["quick_tunnel"]["enabled"])
        self.assertIsNone(snapshot["quick_tunnel"]["host"])
        self.assertTrue(snapshot["quick_tunnel"]["error"])
        self.assertEqual(snapshot["tunnels"], [])
        self.assertFalse(h.call(token, "list_files")["isError"])
        h.owner("quick_tunnel", action="cleanup")
        self.assertFalse((h.home / "quick.toml").exists())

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
