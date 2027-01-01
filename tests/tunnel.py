"""Exercise the built-in reverse tunnel between a public relay and a NATed gateway."""

import json
import os
import shutil
import ssl
import subprocess
import time
import unittest
from pathlib import Path
from urllib.parse import parse_qs, urlencode, urlparse

import httpx
import integration


def free_port():
    return integration.port()


def make_certificates(root: Path):
    ca_key, ca_cert = root / "ca.key", root / "ca.crt"
    key, csr, cert = root / "tls.key", root / "tls.csr", root / "tls.crt"
    ext = root / "tls.ext"
    subprocess.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            str(ca_key),
            "-out",
            str(ca_cert),
            "-days",
            "1",
            "-subj",
            "/CN=AnywhereMCP Test CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
        ],
        check=True,
        capture_output=True,
        timeout=30,
    )
    subprocess.run(
        [
            "openssl",
            "req",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            str(key),
            "-out",
            str(csr),
            "-subj",
            "/CN=tunnel.example.org",
        ],
        check=True,
        capture_output=True,
        timeout=30,
    )
    ext.write_text(
        "subjectAltName=DNS:localhost,DNS:tunnel.example.org,IP:127.0.0.1\n"
        "basicConstraints=critical,CA:FALSE\n"
        "keyUsage=digitalSignature,keyEncipherment\n"
        "extendedKeyUsage=serverAuth\n"
    )
    subprocess.run(
        [
            "openssl",
            "x509",
            "-req",
            "-in",
            str(csr),
            "-CA",
            str(ca_cert),
            "-CAkey",
            str(ca_key),
            "-CAcreateserial",
            "-out",
            str(cert),
            "-days",
            "1",
            "-extfile",
            str(ext),
        ],
        check=True,
        capture_output=True,
        timeout=30,
    )
    return ca_cert, cert, key


def start_server(home: Path, cert: Path, key: Path, port: int):
    proc = subprocess.Popen(
        [
            str(integration.BIN),
            "--home",
            str(home),
            "tunnel",
            "serve",
            "--host",
            "tunnel.example.org",
            "--cert",
            str(cert),
            "--key",
            str(key),
            "--bind",
            f"127.0.0.1:{port}",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    code = None
    invite = None
    for _ in range(40):
        line = proc.stdout.readline()
        if not line:
            break
        if line.startswith("Pairing code (one-time): "):
            code = line.split(": ", 1)[1].strip()
        elif line.startswith("Pairing invite (one-time): "):
            invite = line.split(": ", 1)[1].strip()
            break
    if code is None or invite is None:
        proc.terminate()
        output, error = proc.communicate(timeout=5)
        raise AssertionError(
            f"Tunnel server did not print a code and invite: {output} {error}"
        )
    return proc, code, invite


def stop_server(proc):
    if proc is None or proc.poll() is not None:
        return
    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5)


@unittest.skipUnless(shutil.which("openssl"), "requires OpenSSL")
class ReverseTunnel(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        self.ca, self.cert, self.key = make_certificates(h.root)
        h.stop()
        h.start({"AMCP_TUNNEL_CA": str(self.ca)})
        self.port = free_port()
        self.server_home = h.root / "server-state"
        self.public_url = f"https://127.0.0.1:{self.port}/mcp"
        self.client = self.open_client()
        self.server, self.code, self.invite = start_server(
            self.server_home, self.cert, self.key, self.port
        )
        self.addCleanup(stop_server, self.server)

    def open_client(self):
        return self.enterContext(
            httpx.Client(
                verify=ssl.create_default_context(cafile=str(self.ca)),
                trust_env=False,
                timeout=25,
            )
        )

    def wait_state(self, gateway, state, timeout=15):
        deadline = time.time() + timeout
        while time.time() < deadline:
            snapshot = gateway.owner()
            if snapshot["reverse_tunnel"]["state"] == state:
                return snapshot
            time.sleep(0.05)
        self.fail(f"Tunnel did not reach {state}: {gateway.owner()['reverse_tunnel']}")

    def public_call(self, token, tool, **arguments):
        payload = {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool, "arguments": arguments},
        }
        headers = {"Host": "tunnel.example.org"}
        if token:
            headers["Authorization"] = "Bearer " + token
        response = self.client.post(self.public_url, json=payload, headers=headers)
        return response

    def public_post(self, path, token, body):
        headers = {"Host": "tunnel.example.org"}
        if token:
            headers["Authorization"] = "Bearer " + token
        url = f"https://127.0.0.1:{self.port}{path}"
        return self.client.post(url, json=body, headers=headers)

    def connect(self, gateway, code=None):
        return gateway.cli(
            "tunnel",
            "connect",
            "--server",
            f"wss://127.0.0.1:{self.port}/tunnel",
            "--host",
            "tunnel.example.org",
            "--code",
            code or self.code,
        )

    def connect_invite(self, gateway, invite):
        return gateway.cli("tunnel", "connect", "--invite", invite)

    def test_connect_with_pairing_invite(self):
        h = self.h
        parsed = urlparse(self.invite)
        self.assertEqual(parsed.scheme, "anywheremcp")
        self.assertEqual(parsed.netloc, "tunnel")
        query = parse_qs(parsed.query)
        self.assertEqual(query["code"], [self.code])
        self.assertEqual(query["host"], ["tunnel.example.org"])
        self.assertEqual(
            query["server"], [f"wss://tunnel.example.org:{self.port}/tunnel"]
        )
        # The test relay binds loopback while advertising the public hostname;
        # rewrite only the server address so the TLS client can reach it.
        local_invite = "anywheremcp://tunnel?" + urlencode(
            {
                "server": f"wss://127.0.0.1:{self.port}/tunnel",
                "host": "tunnel.example.org",
                "code": self.code,
            }
        )

        with self.assertRaises(subprocess.CalledProcessError):
            self.connect_invite(
                h, local_invite.replace("code=" + self.code, "code=0")
            )
        self.assertFalse((h.home / "tunnel.toml").exists())

        result = json.loads(self.connect_invite(h, local_invite))
        self.assertIn(result["state"], ("connecting", "connected"))
        self.wait_state(h, "connected")
        self.assertNotIn("client_secret", json.dumps(h.owner()))

    def test_connect_with_owner_invite(self):
        h = self.h
        local_invite = "anywheremcp://tunnel?" + urlencode(
            {
                "server": f"wss://127.0.0.1:{self.port}/tunnel",
                "host": "tunnel.example.org",
                "code": self.code,
            }
        )
        with self.assertRaises(httpx.HTTPStatusError) as caught:
            h.owner("tunnel_connect", invite=local_invite, code=self.code)
        self.assertNotIn(self.code, caught.exception.response.text)
        result = h.owner("tunnel_connect", invite=local_invite)
        self.assertIn(result["state"], ("connecting", "connected"))
        self.wait_state(h, "connected")

    def test_pair_policy_reconnect_replay_and_kill_switch(self):
        h = self.h
        self.connect(h)
        snapshot = self.wait_state(h, "connected")
        self.assertEqual(
            snapshot["reverse_tunnel"]["endpoint"],
            f"https://tunnel.example.org:{self.port}/mcp",
        )
        self.assertEqual(snapshot["reverse_tunnel"]["host"], "tunnel.example.org")
        self.assertIn("https://tunnel.example.org/mcp", snapshot["tunnels"])
        state_file = h.home / "tunnel.toml"
        self.assertTrue(state_file.is_file())
        saved = state_file.read_text()
        self.assertNotIn("client_secret", json.dumps(snapshot))
        secret = next(
            line.split("=", 1)[1].strip().strip('"')
            for line in saved.splitlines()
            if line.startswith("client_secret")
        )
        self.assertNotIn(secret, json.dumps(snapshot))
        if os.name == "posix":
            self.assertEqual(state_file.stat().st_mode & 0o777, 0o600)

        # The owner API is never reachable through the public tunnel.
        owner = self.public_post("/api/state", h.admin, {})
        self.assertEqual(owner.status_code, 404)
        self.assertEqual(self.public_post("/mcp", None, {}).status_code, 401)

        readonly_issue = h.issue("--tool", "list_files")
        readonly = readonly_issue["token"]
        result = self.public_call(readonly, "list_files").raise_for_status().json()[
            "result"
        ]
        self.assertFalse(result["isError"])
        self.assertIn("readme.md", result["structuredContent"]["entries"])
        own_path = self.public_post(
            f"/mcp/{readonly_issue['id']}",
            readonly,
            {"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
        )
        self.assertEqual(own_path.status_code, 200)
        self.assertIn(
            "list_files", [tool["name"] for tool in own_path.json()["result"]["tools"]]
        )
        wrong_path = self.public_post(
            f"/mcp/{readonly_issue['id'] + 1000}",
            readonly,
            {"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
        )
        self.assertEqual(wrong_path.status_code, 404)

        reader = h.issue("--write", "--tool", "read_file")["token"]
        ask = self.public_call(reader, "read_file", path="readme.md")
        ask = ask.raise_for_status().json()["result"]
        self.assertFalse(ask["isError"])
        request_id = ask["structuredContent"]["id"]
        self.assertTrue(
            any(
                item["id"] == request_id and item["state"] == "pending"
                for item in h.owner()["approvals"]
            )
        )
        h.owner("approve", id=request_id)
        resumed = self.public_call(reader, "approval_resume", id=request_id)
        resumed = resumed.raise_for_status().json()["result"]
        self.assertFalse(resumed["isError"])
        self.assertIn("Only for tests", json.dumps(resumed))
        denied = self.public_call(readonly, "write_file", path="x", content="no")
        self.assertEqual(denied.status_code, 200)
        self.assertTrue(denied.json()["result"]["isError"])

        # A consumed pairing code cannot be replayed by another gateway.
        other = integration.Gateway()
        self.addCleanup(other.doCleanups)
        other.setUp()
        try:
            other.stop()
            other.start({"AMCP_TUNNEL_CA": str(self.ca)})
            with self.assertRaises(subprocess.CalledProcessError):
                self.connect(other, self.code)
            self.assertFalse((other.home / "tunnel.toml").exists())
        finally:
            other.stop()

        # The relay remembers the paired client across restarts. The gateway
        # reconnects using its saved credential and a fresh pairing code is not needed.
        self.client.close()
        stop_server(self.server)
        self.server = None
        deadline = time.time() + 8
        while time.time() < deadline:
            if h.owner()["reverse_tunnel"]["state"] != "connected":
                break
            time.sleep(0.05)
        self.assertEqual(h.owner()["reverse_tunnel"]["state"], "reconnecting")
        self.server, new_code, new_invite = start_server(
            self.server_home, self.cert, self.key, self.port
        )
        self.addCleanup(stop_server, self.server)
        self.client = self.open_client()
        self.assertNotEqual(new_code, self.code)
        self.assertNotEqual(new_invite, self.invite)
        self.wait_state(h, "connected", timeout=20)
        result = self.public_call(readonly, "list_files").raise_for_status().json()[
            "result"
        ]
        self.assertFalse(result["isError"])

        # Kill switch cuts the tunnel immediately and revokes every token.
        locked = json.loads(h.cli("kill-switch"))
        self.assertTrue(locked["locked"])
        self.assertEqual(h.owner()["reverse_tunnel"]["state"], "stopped")
        deadline = time.time() + 8
        while time.time() < deadline:
            response = self.public_call(readonly, "list_files")
            if response.status_code == 503:
                break
            time.sleep(0.05)
        else:
            self.fail("Public endpoint stayed reachable after kill switch")
        h.cli("unlock")
        h.cli("resume")
        h.cli("tunnel", "connect")
        self.wait_state(h, "connected")
        fresh = h.issue("--tool", "list_files")["token"]
        result = self.public_call(fresh, "list_files").raise_for_status().json()[
            "result"
        ]
        self.assertFalse(result["isError"])
        events = h.owner()["events"]
        self.assertTrue(
            any(
                event["actor"] == "Gateway"
                and event["operation"] == "tunnel/connect"
                and event["outcome"] == "ok"
                for event in events
            )
        )
        self.assertTrue(
            any(
                event["operation"] == "tunnel/disconnect"
                and event["outcome"] == "stopped"
                for event in events
            )
        )

        # Disconnecting keeps the saved pair; forget removes it and its hostname.
        disconnected = json.loads(h.cli("tunnel", "disconnect"))
        self.assertEqual(disconnected["state"], "disconnected")
        self.assertTrue((h.home / "tunnel.toml").exists())
        forgotten = json.loads(h.cli("tunnel", "disconnect", "--forget"))
        self.assertFalse(forgotten["configured"])
        self.assertEqual(forgotten["state"], "unconfigured")
        self.assertFalse((h.home / "tunnel.toml").exists())
        self.assertNotIn("https://tunnel.example.org/mcp", h.owner()["tunnels"])


if __name__ == "__main__":
    unittest.main()
