"""Exercise the compiled gateway against disposable state, without a tunnel."""

import concurrent.futures
import json
import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

import httpx

BIN = Path(
    os.environ.get(
        "AMCP_BIN",
        "target/debug/anywheremcp.exe"
        if os.name == "nt"
        else "target/debug/anywheremcp",
    )
).resolve()


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Gateway(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(self._remove_root)
        self.workspace = self.root / "sample-app"
        self.workspace.mkdir()
        (self.workspace / "readme.md").write_text("Only for tests")
        self.home = self.root / "state"
        self.mcp_port, self.owner_port = port(), port()
        while self.owner_port == self.mcp_port:
            self.owner_port = port()
        self.base = f"http://127.0.0.1:{self.owner_port}"
        self.endpoint = f"http://127.0.0.1:{self.mcp_port}/mcp"
        self.cli(
            "init",
            self.workspace,
            "--admin-port",
            self.owner_port,
            "--mcp-port",
            self.mcp_port,
        )
        self.admin = self.cli("admin-key").strip()
        self.client = self.enterContext(httpx.Client(trust_env=False, timeout=35))
        self.start()
        self.addCleanup(self.stop)

    def _remove_root(self):
        # Windows may keep database handles open briefly after termination.
        for _ in range(50):
            try:
                shutil.rmtree(self.root)
                return
            except PermissionError:
                time.sleep(0.1)
        shutil.rmtree(self.root, ignore_errors=True)

    def cli(self, *args):
        return subprocess.check_output(
            [BIN, "--home", self.home, *map(str, args)], text=True, timeout=8
        )

    def wa_settings(self):
        # Never send a message. Configure only the local webhook and
        # toggle routing while the test queue is empty.
        return {
            "AMCP_WA_TOKEN": "local-fake-only",
            "AMCP_WA_APP_SECRET": "test-app-secret",
            "AMCP_WA_VERIFY_TOKEN": "only-for-the-webhook-fixture",
            "AMCP_WA_PORT": str(port()),
            "AMCP_WA_OWNER": "42",
            "AMCP_WA_PHONE_ID": "99",
            "AMCP_WA_VERSION": "v23.0",
        }

    def start(self, settings=None, args=()):
        env = {k: v for k, v in os.environ.items() if not k.startswith("AMCP_")}
        env.update(settings or {})
        self.proc = subprocess.Popen(
            [BIN, "--home", self.home, "start", *args],
            stdout=subprocess.DEVNULL,
            env=env,
        )
        for _ in range(150):
            if self.proc.poll() is not None:
                self.fail("Could not start gateway")
            try:
                self.client.post(
                    self.base + "/api/state",
                    json={},
                    headers={"Authorization": "Bearer " + self.admin},
                    timeout=0.5,
                ).raise_for_status()
                return
            except (httpx.ConnectError, httpx.ConnectTimeout, httpx.ReadTimeout):
                time.sleep(0.02)
        self.stop()
        self.fail("Timed out waiting for gateway")

    def stop(self):
        self.proc.terminate()
        self.proc.wait(timeout=5)

    def owner(self, op="state", **params):
        return (
            self.client.post(
                self.base + "/api/" + op,
                json=params,
                headers={"Authorization": "Bearer " + self.admin},
            )
            .raise_for_status()
            .json()
        )

    def issue(self, *options):
        return json.loads(self.cli("issue", "Test", *options))

    def call(self, token, tool, **args):
        payload = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool, "arguments": args},
        }
        response = self.client.post(
            self.endpoint, json=payload, headers={"Authorization": "Bearer " + token}
        )
        return response.raise_for_status().json()["result"]

    def test_revision_protected_recovery(self):
        import hashlib

        token = self.issue("--write")["token"]
        self.owner("checkpoints", enabled=True)
        path = self.workspace / "readme.md"
        old = path.read_text()
        request = {
            "path": path.name,
            "content": "proposal",
            "expected_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        }

        def write(args):
            rid = self.call(token, "write_file", **args)["structuredContent"]["id"]
            preview = self.owner("preview", id=rid)
            self.assertEqual(preview["proposed"], args["content"])
            self.owner("approve", id=rid)
            self.assertFalse(self.call(token, "approval_resume", id=rid)["isError"])
            return self.owner()["history"]["checkpoints"][0]["id"]

        c = write(request)
        path.write_text("concurrent edit")
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("rollback", id=c)
        self.assertEqual(path.read_text(), "concurrent edit")
        path.write_text("proposal")
        self.owner("rollback", id=c)
        self.assertEqual(path.read_text(), old)
        c = write({"path": "new.txt", "content": "proposal", "expected_sha256": "new"})
        self.owner("rollback", id=c)
        self.assertFalse((self.workspace / "new.txt").exists())
        write(request)
        self.owner("checkpoints", enabled=False)
        info = self.owner()["history"]
        self.assertEqual(info["checkpoints"], [])
        self.assertEqual(len(info["runs"]), 3)
        self.assertNotIn("proposal", json.dumps(info))
        self.assertNotIn("readme.md", json.dumps(info))
        self.assertTrue(
            all(r["ms"] >= 0 and r["outcome"] == "ok" for r in info["runs"])
        )

    def test_no_dashboard_flag_is_a_noop_alias(self):
        self.stop()
        self.start(args=("--no-dashboard",))
        self.assertEqual(self.owner()["workspace"], "sample-app")
        self.assertEqual(self.client.get(self.base + "/").status_code, 404)

    def test_endpoint_check_requires_registered_https_url(self):
        token = self.issue()["token"]
        self.owner("tunnel", url="https://web.example.org/mcp")
        valid = {"url": "https://web.example.org/mcp", "token": token}
        for bad in (
            {**valid, "url": "http://web.example.org/mcp"},
            {**valid, "url": "https://web.example.org/other"},
            {**valid, "url": "https://web.example.org/mcp?x=1"},
            {**valid, "url": "https://unregistered.example.org/mcp"},
            {"url": "https://web.example.org/mcp"},
            {**valid, "oauth": "yes"},
            {**valid, "extra": True},
        ):
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("endpoint_check", **bad)
        with self.assertRaises(httpx.HTTPStatusError) as caught:
            self.owner("endpoint_check", url=valid["url"], token=token, extra=True)
        self.assertIn("Unknown endpoint check setting", caught.exception.response.text)
        with self.assertRaises(httpx.HTTPStatusError) as caught:
            self.owner(
                "endpoint_check", url="https://unregistered.example.org/mcp", token=token
            )
        self.assertIn("Register the public hostname", caught.exception.response.text)

    def test_owner_api_identity_challenge(self):
        import hashlib
        import hmac

        challenge = "ab" * 32
        response = self.client.get(
            self.base + "/api/identity", params={"challenge": challenge}
        )
        response.raise_for_status()
        expected = hmac.new(
            self.admin.encode(), challenge.encode(), hashlib.sha256
        ).hexdigest()
        self.assertEqual(response.json(), {"proof": expected})
        self.assertEqual(response.headers["cache-control"], "no-store")
        for params in (
            {},
            {"challenge": "short"},
            {"challenge": "z" * 64},
            {"challenge": challenge, "extra": "1"},
        ):
            self.assertEqual(
                self.client.get(self.base + "/api/identity", params=params).status_code,
                400,
            )
        self.assertEqual(
            self.client.get(
                self.base + "/api/identity",
                params={"challenge": challenge},
                headers={"Host": "bad.example"},
            ).status_code,
            403,
        )

    def test_boundary(self):
        token = self.issue()["token"]
        for url, key in [
            (self.endpoint, self.admin),
            (self.endpoint, ""),
            (self.base + "/api/state", token),
        ]:
            response = self.client.post(
                url,
                json={},
                headers={"Authorization": "Bearer " + key if key else "invalid"},
            )
            self.assertEqual(response.status_code, 401)
        for header in ({"Host": "bad.example"}, {"Origin": "https://bad.example"}):
            self.assertEqual(
                self.client.post(self.endpoint, json={}, headers=header).status_code,
                403,
            )
            self.assertEqual(
                self.client.post(
                    self.base + "/api/state",
                    json={},
                    headers={"Authorization": "Bearer " + self.admin, **header},
                ).status_code,
                403,
            )
        self.assertEqual(
            self.client.get(self.endpoint.replace("/mcp", "/")).status_code, 404
        )
        self.assertEqual(self.client.post(self.base + "/mcp", json={}).status_code, 404)
        for path in (
            "/",
            "/index.html",
            "/app.js",
            "/app.css",
            "/manifest.webmanifest",
            "/sw.js",
            "/icon-192.png",
            "/icon-512.png",
        ):
            removed = self.client.get(self.base + path)
            self.assertEqual(removed.status_code, 404, path)
            self.assertNotIn(b'<div id="app">', removed.content)
        page = self.client.post(
            self.base + "/api/state",
            json={},
            headers={"Authorization": "Bearer " + self.admin},
        )
        self.assertEqual(page.status_code, 200)
        self.assertIn("default-src 'self'", page.headers["content-security-policy"])
        self.assertIn("frame-ancestors 'none'", page.headers["content-security-policy"])
        self.assertEqual(page.headers["x-content-type-options"], "nosniff")
        self.assertEqual(page.headers["cache-control"], "no-store")
        events = self.owner()["events"]
        self.assertTrue(
            any(
                e["actor"] == "Unknown"
                and e["operation"] == "mcp/auth"
                and e["outcome"] == "unauthorized"
                for e in events
            )
        )
        self.assertTrue(
            any(
                e["actor"] == "Unknown"
                and e["operation"] == "admin/state"
                and e["outcome"] == "unauthorized"
                for e in events
            )
        )
        self.assertEqual(
            sum(
                e["actor"] == "Unknown"
                and e["operation"] == "mcp/request"
                and e["outcome"] == "forbidden"
                for e in events
            ),
            2,
        )
        self.assertEqual(
            sum(
                e["actor"] == "Unknown"
                and e["operation"] == "admin/state"
                and e["outcome"] == "forbidden"
                for e in events
            ),
            2,
        )
        self.assertNotIn(token, json.dumps(self.owner()))
        self.assertTrue(self.call(token, "memory_save", body="no")["isError"])
        self.assertTrue(self.call(token, "list_files", path="../")["isError"])
        self.assertTrue(self.call(token, "list_files", fake="ignored?")["isError"])
        # Boundary guards must reject bad Origin/Auth before parsing JSON bodies.
        self.assertEqual(
            self.client.post(
                self.endpoint,
                content=b"not-json",
                headers={"Origin": "https://bad.example"},
            ).status_code,
            403,
        )
        self.assertEqual(
            self.client.post(
                self.base + "/api/state",
                content=b"not-json",
                headers={"Authorization": "Bearer wrong"},
            ).status_code,
            401,
        )

    def test_invalid_owner_key_fails_closed(self):
        key = self.home / "admin.key"
        original = key.read_text()
        self.addCleanup(lambda: key.write_text(original))
        for value in ("", "abc", "a" * 63, "g" * 64, original + "\n", original + "00"):
            key.write_text(value)
            with self.assertRaises(subprocess.CalledProcessError):
                self.cli("admin-key")
        if os.name != "nt":
            outside = self.root / "outside.key"
            outside.write_text(original)
            os.chmod(outside, 0o600)
            key.unlink()
            key.symlink_to(outside)
            with self.assertRaises(subprocess.CalledProcessError):
                self.cli("admin-key")
            key.unlink()
        else:
            key.unlink()
        with self.assertRaises(subprocess.CalledProcessError):
            self.cli("admin-key")

    def test_invalid_requests_stay_out_of_queue(self):
        token = self.issue("--write")["token"]
        for tool, args in [
            (
                "write_file",
                {"path": "test", "content": "bad", "expected_sha256": "invalid"},
            ),
            ("read_file", {"path": ".env"}),
            ("read_file", {"path": "../other"}),
            ("memory_save", {"body": " "}),
            ("memory_search", {"query": "x" * 129}),
        ]:
            self.assertTrue(self.call(token, tool, **args)["isError"])
        self.assertFalse(self.owner()["approvals"])

    def test_unique_connection_endpoint_path_binds_token(self):
        issued = self.owner(
            "issue",
            name="Path A",
            minutes=60,
            no_lease=False,
            readonly=True,
            scope={"tools": ["list_files"], "jobs": []},
        )
        other = self.issue("--read-only")
        base = f"http://127.0.0.1:{self.mcp_port}"
        headers = {"Authorization": "Bearer " + issued["token"]}
        request = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
        }
        own = self.client.post(f"{base}/mcp/{issued['id']}", json=request, headers=headers)
        self.assertEqual(own.status_code, 200)
        names = [tool["name"] for tool in own.json()["result"]["tools"]]
        self.assertIn("list_files", names)
        self.assertNotIn("read_file", names)
        self.assertNotIn("write_file", names)
        legacy = self.client.post(f"{base}/mcp", json=request, headers=headers)
        self.assertEqual(legacy.status_code, 200)
        wrong = self.client.post(f"{base}/mcp/{other['id']}", json=request, headers=headers)
        self.assertEqual(wrong.status_code, 404)
        malformed = self.client.post(f"{base}/mcp/not-a-number", json=request, headers=headers)
        self.assertEqual(malformed.status_code, 404)

    def test_connection_update_keeps_token_and_audits_changes(self):
        issued = self.owner(
            "issue",
            name="Before",
            minutes=60,
            no_lease=False,
            readonly=True,
            scope={"tools": ["list_files"], "jobs": []},
        )
        agent_id = issued["id"]
        token = issued["token"]
        updated = self.owner(
            "connection_update",
            id=agent_id,
            name="After",
            readonly=False,
            no_lease=True,
            minutes=None,
            scope={"tools": ["read_file", "list_files"], "jobs": []},
        )
        self.assertEqual(
            updated,
            {
                "ok": True,
                "id": agent_id,
                "name": "After",
                "readonly": False,
                "expires": None,
            },
        )
        agent = next(item for item in self.owner()["agents"] if item["id"] == agent_id)
        self.assertEqual(agent["name"], "After")
        self.assertFalse(agent["readonly"])
        self.assertIsNone(agent["expires"])
        self.assertEqual(agent["scope"]["tools"], ["list_files", "read_file"])
        self.assertFalse(self.call(token, "read_file", path="readme.md")["isError"])

        updated = self.owner(
            "connection_update",
            id=agent_id,
            minutes=5,
            no_lease=False,
            readonly=True,
            scope=None,
        )
        self.assertIsInstance(updated["expires"], int)
        agent = next(item for item in self.owner()["agents"] if item["id"] == agent_id)
        self.assertTrue(agent["readonly"])
        self.assertIsNone(agent["scope"])
        self.assertFalse(self.call(token, "list_files")["isError"])

        for args in (
            {"id": agent_id, "name": "Owner"},
            {"id": agent_id, "scope": {"tools": [], "jobs": []}},
            {"id": agent_id, "readonly": "yes"},
            {"id": agent_id, "minutes": 9999},
            {"id": agent_id, "extra": True},
            {"id": 999999, "name": "Missing"},
        ):
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("connection_update", **args)

        self.owner("revoke", id=agent_id)
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("connection_update", id=agent_id, name="Gone")

    def test_snapshot_release_metadata(self):
        state = self.owner()
        release = state["release"]
        self.assertEqual(release["version"], state["version"])
        self.assertTrue(release["commit"])
        self.assertIsInstance(release["notes"], list)
        self.assertTrue(release["notes"])
        self.assertEqual(release["update_check"]["status"], "on_open")
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("update_check", extra=True)

    def test_connection_test_is_read_only(self):
        issued = self.issue("--read-only", "--tool", "list_files")
        result = self.owner("connection_test", token=issued["token"])
        self.assertTrue(result["ok"])
        self.assertEqual(result["tool"], "list_files")
        self.assertEqual(result["rule"], "allow")
        policy = self.owner()["policy"]
        policy["rules"]["list_files"] = "ask"
        self.owner("policy", **policy)
        asked = self.owner("connection_test", token=issued["token"])
        self.assertTrue(asked["ok"])
        self.assertEqual(asked["rule"], "ask")
        self.assertFalse(self.owner()["approvals"])
        self.owner("revoke", id=issued["id"])
        with self.assertRaises(httpx.HTTPStatusError) as error:
            self.owner("connection_test", token=issued["token"])
        self.assertEqual(error.exception.response.status_code, 400)
        with self.assertRaises(httpx.HTTPStatusError) as error:
            self.owner("connection_test", token="0" * 64)
        self.assertEqual(error.exception.response.status_code, 400)

    def test_limits_per_token_and_deduplication(self):
        token = self.issue()["token"]
        for i in range(8):
            self.assertFalse(self.call(token, "read_file", path=str(i))["isError"])
        self.assertTrue(self.call(token, "read_file", path="nine")["isError"])
        self.assertFalse(self.call(token, "read_file", path="1")["isError"])
        self.assertFalse(
            self.call(self.issue()["token"], "read_file", path="nine")["isError"]
        )
        self.assertEqual(len(self.owner()["approvals"]), 9)

    def test_channel_permissions(self):
        flags = json.loads(self.cli("channels"))
        self.assertFalse(flags["telegram"]["configured"])
        self.assertFalse(flags["whatsapp"]["enabled"])
        for channel in ("telegram", "whatsapp", "unknown"):
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("channels", channel=channel, enabled=True)
        self.stop()
        settings = self.wa_settings()
        self.start(settings)
        hook = "http://127.0.0.1:" + settings["AMCP_WA_PORT"]
        self.assertEqual(self.client.get(hook + "/").status_code, 404)
        self.assertEqual(
            self.client.post(hook + "/api/state", json={}).status_code, 404
        )
        self.assertEqual(
            self.client.post(hook + "/webhooks/whatsapp", json={}).status_code, 403
        )
        self.assertEqual(
            self.client.get(
                hook
                + "/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token=wrong&hub.challenge=33"
            ).status_code,
            403,
        )
        events = self.owner()["events"]
        self.assertTrue(
            any(
                e["actor"] == "whatsapp"
                and e["operation"] == "webhook"
                and e["outcome"] == "bad_signature"
                for e in events
            )
        )
        self.assertTrue(
            any(
                e["actor"] == "whatsapp"
                and e["operation"] == "webhook verify"
                and e["outcome"] == "forbidden"
                for e in events
            )
        )
        self.assertTrue(
            json.loads(self.cli("channels", "whatsapp", "on"))["whatsapp"]["enabled"]
        )
        info = self.owner()
        for key in ("AMCP_WA_TOKEN", "AMCP_WA_APP_SECRET", "AMCP_WA_VERIFY_TOKEN"):
            self.assertNotIn(settings[key], json.dumps(info))
        self.stop()
        self.start(settings)
        self.assertTrue(self.owner()["channels"]["whatsapp"]["enabled"])
        self.stop()
        self.start(dict(settings, AMCP_WA_OWNER="43"))
        self.assertFalse(self.owner()["channels"]["whatsapp"]["enabled"])

    def test_channel_config_saved_privately(self):
        token = "123456:bot-token"
        result = self.owner(
            "channel_config",
            channel="telegram",
            values={
                "AMCP_TELEGRAM_TOKEN": token,
                "AMCP_TELEGRAM_OWNER": "42",
            },
        )
        self.assertTrue(result["saved"])
        self.assertTrue(result["restart_required"])
        saved = (self.home / "service.env").read_text()
        self.assertIn("AMCP_TELEGRAM_TOKEN", saved)
        self.assertNotIn(token, json.dumps(self.owner()))
        if os.name == "posix":
            self.assertEqual((self.home / "service.env").stat().st_mode & 0o777, 0o600)
        for bad in [
            {"channel": "telegram", "values": {"AMCP_TELEGRAM_TOKEN": "bad"}},
            {"channel": "telegram", "values": {"PATH": "bad"}},
            {"channel": "unknown", "values": {"AMCP_NTFY_URL": "https://x.test/t"}},
            {"channel": "telegram", "values": {}},
            {"channel": "telegram", "clear": True, "values": {"AMCP_TELEGRAM_OWNER": "1"}},
        ]:
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("channel_config", **bad)
        self.stop()
        self.start()
        flags = self.owner()["channels"]["telegram"]
        self.assertTrue(flags["configured"])
        self.assertFalse(flags["enabled"])
        cleared = self.owner("channel_config", channel="telegram", clear=True)
        self.assertTrue(cleared["cleared"])
        self.stop()
        self.start()
        self.assertFalse(self.owner()["channels"]["telegram"]["configured"])

    def test_oauth_config_applies_without_restart(self):
        host = "oauth.example.org"
        self.owner("tunnel", url=f"https://{host}/mcp")
        token = self.issue("--tool", "list_files")["token"]
        settings = {
            "host": host,
            "issuer": "https://id.example.org/realms/team",
            "introspection": "https://id.example.org/realms/team/introspect",
            "user": "gateway",
            "password": "fixture-secret",
            "subject": "owner",
            "client_id": "desktop",
            "agent_token": token,
        }
        for bad in (
            {**settings, "host": "unregistered.example.org"},
            {**settings, "issuer": "http://id.example.org/realms/team"},
            {**settings, "introspection": "https://other.example.org/introspect"},
            {**settings, "agent_token": "a" * 64},
            {**settings, "password": ""},
            {k: v for k, v in settings.items() if k != "subject"},
            {**settings, "extra": True},
        ):
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("oauth_config", **bad)
        saved = self.owner("oauth_config", **settings)
        self.assertTrue(saved["saved"])
        self.assertFalse(saved["restart_required"])
        self.assertTrue(saved["oauth"]["configured"])
        self.assertEqual(saved["oauth"]["host"], host)
        state = self.owner()
        self.assertTrue(state["oauth"]["configured"])
        self.assertEqual(state["oauth"]["issuer"], settings["issuer"])
        encoded = json.dumps(state)
        self.assertNotIn("fixture-secret", encoded)
        self.assertNotIn(token, encoded)
        env_file = self.home / "service.env"
        self.assertTrue(env_file.is_file())
        if os.name == "posix":
            self.assertEqual(env_file.stat().st_mode & 0o777, 0o600)
        metadata = self.client.get(
            self.endpoint[:-4] + "/.well-known/oauth-protected-resource/mcp",
            headers={"Host": host},
        )
        self.assertEqual(metadata.status_code, 200)
        self.assertEqual(metadata.json()["resource"], f"https://{host}/mcp")
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("oauth_config", clear=True, host=host)
        cleared = self.owner("oauth_config", clear=True)
        self.assertTrue(cleared["cleared"])
        self.assertFalse(cleared["restart_required"])
        self.assertFalse(self.owner()["oauth"]["configured"])
        metadata = self.client.get(
            self.endpoint[:-4] + "/.well-known/oauth-protected-resource/mcp",
            headers={"Host": host},
        )
        self.assertEqual(metadata.status_code, 404)
        self.assertNotIn("AMCP_OAUTH_", env_file.read_text())

    def test_cli_and_dashboard_decide_at_once(self):
        token = self.issue()["token"]
        req = self.call(token, "read_file", path="readme.md")["structuredContent"]["id"]

        def ui():
            return self.client.post(
                self.base + "/api/approve",
                headers={"Authorization": "Bearer " + self.admin},
                json={"id": req},
            ).is_success

        def cli():
            return (
                subprocess.run(
                    [BIN, "--home", self.home, "reject", req],
                    check=False,
                    capture_output=True,
                    timeout=6,
                ).returncode
                == 0
            )

        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            winners = list(pool.map(lambda operation: operation(), [ui, cli]))
        self.assertEqual(sum(winners), 1)
        reply = self.call(token, "approval_status", id=req)["structuredContent"]
        self.assertEqual(reply["status"], "approved" if winners[0] else "rejected")

    def test_doctor_reports_loopback_listeners(self):
        output = self.cli("doctor")
        self.assertIn(f"http://127.0.0.1:{self.mcp_port}/mcp", output)
        self.assertIn(f"http://127.0.0.1:{self.owner_port}/api", output)
        self.assertIn("Both listeners bind loopback only", output)

    def test_lease_controls(self):
        timed = self.issue()
        self.assertGreater(timed["expires"], time.time())
        p = self.owner()["policy"]
        self.owner("policy", **dict(p, no_lease=True, readonly=False))
        persistent = self.issue()
        self.assertIsNone(persistent["expires"])
        self.assertIsNotNone(self.issue("--minutes", "5", "--read-only")["expires"])
        self.owner("policy", **p)
        self.assertIsNone(self.issue("--no-lease")["expires"])
        self.stop()
        self.start()
        self.assertFalse(self.call(persistent["token"], "list_files")["isError"])
        self.owner("revoke", id=persistent["id"])
        with self.assertRaises(httpx.HTTPStatusError) as err:
            self.call(persistent["token"], "list_files")
        self.assertEqual(err.exception.response.status_code, 401)
        with sqlite3.connect(self.home / "gateway.db") as db:
            db.execute("UPDATE agents SET expires=0 WHERE id=?", (timed["id"],))
        with self.assertRaises(httpx.HTTPStatusError):
            self.call(timed["token"], "list_files")

    def test_rate_limited_request_is_audited(self):
        h = self
        h.stop()
        job = f'[slow]\nprogram={json.dumps(sys.executable)}\nargs={json.dumps(["-I", "-c", "import time; time.sleep(1.5)"])}\ntool="run_task"\nseconds=8\n'
        (h.home / "jobs.toml").write_text(job)
        h.start()
        p = h.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        h.owner("policy", **p)
        token = h.issue("--write")["token"]
        payload = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "run_task", "arguments": {"name": "slow"}},
        }

        def call(_):
            return h.client.post(
                h.endpoint,
                json=payload,
                headers={"Authorization": "Bearer " + token},
            ).status_code

        with concurrent.futures.ThreadPoolExecutor(9) as pool:
            statuses = list(pool.map(call, range(9)))
        self.assertIn(429, statuses)
        self.assertTrue(
            any(
                e["actor"] == "Unknown"
                and e["operation"] == "mcp/request"
                and e["outcome"] == "rate_limited"
                for e in h.owner()["events"]
            )
        )

    def test_one_shot(self):
        token = self.issue("--write", "--no-lease")["token"]
        args = {"path": "result.md", "expected_sha256": "new", "content": "approved"}
        req = self.call(token, "write_file", **args)["structuredContent"]["id"]
        self.assertFalse((self.workspace / "result.md").exists())
        self.assertEqual(
            req, self.call(token, "write_file", **args)["structuredContent"]["id"]
        )
        self.assertTrue(
            self.call(self.issue()["token"], "approval_resume", id=req)["isError"]
        )
        self.owner("approve", id=req)
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("reject", id=req)
        self.assertTrue(
            self.call(token, "approval_resume", id=req, content="tamper")["isError"]
        )
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            results = list(
                pool.map(
                    lambda _: self.call(token, "approval_resume", id=req), range(6)
                )
            )
        self.assertEqual(sum("sha256" in r["structuredContent"] for r in results), 1)
        self.assertEqual((self.workspace / "result.md").read_text(), "approved")
        self.assertNotIn("result.md", json.dumps(self.owner()["events"]))

    def test_decisions(self):
        token = self.issue("--no-lease")["token"]

        def ask():
            return self.call(token, "read_file", path="readme.md")["structuredContent"][
                "id"
            ]

        req = ask()
        self.owner("reject", id=req)
        self.assertEqual(
            self.call(token, "approval_resume", id=req)["structuredContent"]["status"],
            "rejected",
        )
        req = ask()
        with sqlite3.connect(self.home / "gateway.db") as db:
            db.execute("UPDATE approvals SET expires=0 WHERE id=?", (req,))
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("approve", id=req)
        req = ask()
        self.owner("approve", id=req)
        self.cli("pause")
        self.assertTrue(self.call(token, "list_files")["isError"])
        self.cli("resume")
        self.assertEqual(
            self.call(token, "approval_resume", id=req)["structuredContent"]["status"],
            "expired",
        )

    def test_memory(self):
        p = self.owner()["policy"]
        for name in ("memory_search", "memory_save", "handoff_create", "handoff_read"):
            p["rules"][name] = "allow"
        self.owner("policy", **p)
        writer = self.issue("--write")["token"]
        reader = self.issue()["token"]
        for name in ("memory_save", "handoff_create"):
            self.assertFalse(self.call(writer, name, body="test deployment")["isError"])
        self.stop()
        self.start()
        for name in ("memory_search", "handoff_read"):
            self.assertEqual(
                len(
                    self.call(reader, name, query="deployment")["structuredContent"][
                        "items"
                    ]
                ),
                1,
            )
        self.assertTrue(self.call(reader, "memory_save", body="read only")["isError"])

    def test_individual_grants(self):
        self.stop()
        program = json.dumps(sys.executable)
        (self.home / "jobs.toml").write_text(
            "".join(
                f'[{name}]\nprogram={program}\ntool="run_task"\nargs=["-I","-V"]\nseconds=5\n'
                for name in ["first", "second"]
            )
        )
        self.start()
        token = self.issue("--write", "--job", "first", "--tool", "list_files")["token"]
        p = self.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        self.owner("policy", **p)
        self.assertTrue(
            self.call(token, "run_task", name="first")["structuredContent"]["ok"]
        )
        self.assertTrue(self.call(token, "run_task", name="second")["isError"])
        self.assertTrue(self.call(token, "read_file", path="readme.md")["isError"])
        self.assertFalse(self.owner()["approvals"])
        tools = self.client.post(
            self.endpoint,
            headers={"Authorization": "Bearer " + token},
            json={"jsonrpc": "2.0", "method": "tools/list", "id": 1},
        ).json()["result"]["tools"]
        advertised = {tool["name"]: tool for tool in tools}
        self.assertNotIn("read_file", advertised)
        self.assertEqual(
            advertised["run_task"]["inputSchema"]["properties"]["name"]["enum"],
            ["first"],
        )
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("issue", name="empty", scope={"tools": [], "jobs": []})
        self.stop()
        self.start()
        self.assertTrue(self.call(token, "run_task", name="second")["isError"])

    def test_tunnel_host_and_origin(self):
        public = "https://dev.example.org"
        token = self.issue()["token"]
        self.owner("tunnel", url=public + "/mcp")
        self.assertEqual(self.owner()["endpoint"], public + "/mcp")
        headers = {
            "Host": "dev.example.org",
            "Origin": public,
            "Authorization": "Bearer " + token,
        }
        payload = {"jsonrpc": "2.0", "id": 1, "method": "ping"}

        def status(**changes):
            return self.client.post(
                self.endpoint, headers={**headers, **changes}, json=payload
            ).status_code

        self.assertEqual(status(), 200)
        self.assertEqual(status(Origin="https://wrong.example.org"), 403)
        self.assertEqual(status(Authorization="Bearer no"), 401)
        self.assertEqual(
            self.client.post(
                self.base + "/api/state", headers=headers, json={}
            ).status_code,
            403,
        )
        self.stop()
        self.start()
        self.assertEqual(status(), 200)
        self.cli("tunnel", "off")
        self.assertEqual(status(), 403)
        self.assertEqual(self.owner()["endpoint"], self.endpoint)

    def test_registered_job(self):
        self.stop()
        program = json.dumps(sys.executable)
        (self.home / "jobs.toml").write_text(
            f'[version]\nprogram={program}\ntool="run_task"\nargs=["-I","-V"]\nseconds=5\n'
        )
        self.start()
        token = self.issue("--write")["token"]
        self.assertTrue(self.call(token, "run_task", name="version")["isError"])
        p = self.owner()["policy"]
        p["rules"]["run_task"] = "allow"
        self.owner("policy", **p)
        self.assertTrue(self.call(token, "run_task", name="other")["isError"])
        self.assertTrue(
            self.call(token, "run_task", name="version", args="--help")["isError"]
        )
        self.assertIn(
            "Python",
            self.call(token, "run_task", name="version")["structuredContent"]["stdout"],
        )


    def test_job_save_from_console(self):
        saved = self.owner(
            "job_save",
            id="console-job",
            program=sys.executable,
            args=["-I", "-V"],
            tool="run_task",
            seconds=5,
            workflow_only=False,
        )
        self.assertTrue(saved["saved"])
        self.assertTrue(saved["restart_required"])
        self.assertEqual(saved["id"], "console-job")
        for bad in [
            dict(
                id="console-job",
                program=sys.executable,
                args=[],
                tool="run_task",
                seconds=5,
            ),
            dict(
                id="inside",
                program=str(self.workspace / "readme.md"),
                args=[],
                tool="run_task",
                seconds=5,
            ),
            dict(
                id="bad name",
                program=sys.executable,
                args=[],
                tool="run_task",
                seconds=5,
            ),
        ]:
            with self.assertRaises(httpx.HTTPStatusError):
                self.owner("job_save", **bad)
        text = (self.home / "jobs.toml").read_text()
        self.assertEqual(text.count("[console-job]"), 1)
        self.assertNotIn("[inside]", text)
        self.assertNotIn("console-job", self.owner()["jobs"])
        self.stop()
        self.start()
        jobs = self.owner()["jobs"]
        self.assertIn("console-job", jobs)
        self.assertEqual(jobs["console-job"]["args"], ["-I", "-V"])
        self.assertFalse(jobs["console-job"]["workflow_only"])
        token = self.issue("--write")["token"]
        policy = self.owner()["policy"]
        policy["rules"]["run_task"] = "allow"
        self.owner("policy", **policy)
        result = self.call(token, "run_task", name="console-job")
        self.assertFalse(result["isError"])
        self.assertIn("Python", result["structuredContent"]["stdout"])

    def test_admin_logs_and_approvals_ops(self):
        self.assertIsInstance(self.owner("logs"), list)
        self.assertIsInstance(self.owner("approvals"), list)
        try:
            self.owner("workflow_save", name="broken", steps=["missing-job"], minutes=0)
        except httpx.HTTPStatusError:
            return  # rejecting an unknown job at save time is also graceful
        wid = next(w["id"] for w in self.owner()["workflows"] if w["name"] == "broken")
        with self.assertRaises(httpx.HTTPStatusError):
            self.owner("workflow_run", id=wid)


class FirstRun(unittest.TestCase):
    def test_grouped_help(self):
        out = subprocess.run(
            [str(BIN), "--help"], capture_output=True, text=True, timeout=10
        )
        self.assertEqual(out.returncode, 0)
        for heading in ("Setup:", "Daily:", "Access:", "Advanced:"):
            self.assertIn(heading, out.stdout)
        self.assertIn("start --init", out.stdout)

    def test_start_init(self):
        root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, root, ignore_errors=True)
        workspace = root / "ws"
        workspace.mkdir()
        home = root / "state"
        mcp_port, owner_port = port(), port()
        while owner_port == mcp_port:
            owner_port = port()
        env = {k: v for k, v in os.environ.items() if not k.startswith("AMCP_")}
        env["AMCP_HOME"] = str(home)
        env["CI"] = "1"
        proc = subprocess.Popen(
            [str(BIN), "start", "--init",
             "--mcp-port", str(mcp_port), "--admin-port", str(owner_port)],
            cwd=workspace, env=env,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        self.addCleanup(proc.kill)
        reply = None
        for _ in range(80):
            key = home / "admin.key"
            if key.exists():
                try:
                    reply = httpx.post(
                        f"http://127.0.0.1:{owner_port}/api/state",
                        headers={"Authorization": f"Bearer {key.read_text().strip()}"},
                        json={}, timeout=2, trust_env=False,
                    )
                    if reply.status_code == 200:
                        break
                except httpx.HTTPError:
                    pass
            time.sleep(0.2)
        self.assertIsNotNone(reply, "first-run start --init never served")
        self.assertEqual(reply.status_code, 200)
        self.assertTrue((home / "gateway.db").exists())
        self.assertEqual(reply.json()["workspace"], "ws")
        proc.kill()
        out = proc.stdout.read()
        self.assertIn("Initialized", out)


if __name__ == "__main__":
    unittest.main()
