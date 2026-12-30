"""Measure MCP request overhead through the built-in reverse tunnel.

Compares direct loopback HTTP with the public HTTPS route through the local
TLS WebSocket relay. The relay and gateway run on the same runner, so this
isolates protocol and relay overhead, not internet or VPS network latency.
"""

import json
import os
import platform
import shutil
import ssl
import subprocess
import time
import unittest
from pathlib import Path
from time import perf_counter

import httpx

import integration
import tunnel
from evaluation import stats


@unittest.skipUnless(
    os.name == "posix" and shutil.which("openssl"), "requires OpenSSL on POSIX"
)
class TunnelEvaluation(unittest.TestCase):
    def test_tunnel_overhead(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        self.ca, cert, key = tunnel.make_certificates(h.root)
        (h.workspace / "payload.txt").write_text("x" * (64 * 1024))
        h.stop()
        h.start({"AMCP_TUNNEL_CA": str(self.ca)})
        policy = h.owner()["policy"]
        policy["rules"]["read_file"] = "allow"
        h.owner("policy", **policy)
        token = h.issue("--read-only", "--tool", "list_files", "--tool", "read_file")[
            "token"
        ]
        port = tunnel.free_port()
        server_home = h.root / "server-state"
        server, code = tunnel.start_server(server_home, cert, key, port)
        self.addCleanup(tunnel.stop_server, server)
        verify = ssl.create_default_context(cafile=str(self.ca))
        client = self.enterContext(
            httpx.Client(verify=verify, trust_env=False, timeout=25)
        )
        h.cli(
            "tunnel",
            "connect",
            "--server",
            f"wss://127.0.0.1:{port}/tunnel",
            "--host",
            "tunnel.example.org",
            "--code",
            code,
        )
        deadline = time.time() + 15
        while time.time() < deadline:
            if h.owner()["reverse_tunnel"]["state"] == "connected":
                break
            time.sleep(0.05)
        else:
            self.fail(f"Tunnel did not connect: {h.owner()['reverse_tunnel']}")
        public = f"https://127.0.0.1:{port}/mcp"
        headers = {"Authorization": f"Bearer {token}"}

        def payload(method, params=None):
            body = {"jsonrpc": "2.0", "id": 1, "method": method}
            if params is not None:
                body["params"] = params
            return body

        def call(url, body, extra=None):
            request_headers = {**headers, **(extra or {})}
            began = perf_counter()
            response = client.post(url, headers=request_headers, json=body)
            elapsed = 1000 * (perf_counter() - began)
            response.raise_for_status()
            reply = response.json()
            result = reply.get("result", {})
            content = result.get("structuredContent", {})
            self.assertFalse(
                reply.get("error") or result.get("isError") or content.get("isError"),
                reply,
            )
            return elapsed, reply

        initialize = payload(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "tunnel-evaluation", "version": "1"},
            },
        )
        listing = payload("tools/call", {"name": "list_files", "arguments": {}})
        reading = payload(
            "tools/call",
            {"name": "read_file", "arguments": {"path": "payload.txt"}},
        )
        tunnel_headers = {"Host": "tunnel.example.org"}
        scenarios = {}

        def run(name, body, samples, check=None):
            direct, through = [], []
            for _ in range(3):
                call(h.endpoint, body)
                call(public, body, tunnel_headers)
            for _ in range(samples):
                ms, reply = call(h.endpoint, body)
                if check:
                    check(reply)
                direct.append(ms)
            for _ in range(samples):
                ms, reply = call(public, body, tunnel_headers)
                if check:
                    check(reply)
                through.append(ms)
            direct_stats = stats(direct)
            tunnel_stats = stats(through)
            overhead = round(tunnel_stats["p50_ms"] - direct_stats["p50_ms"], 3)
            ratio = (
                round(tunnel_stats["p50_ms"] / direct_stats["p50_ms"], 2)
                if direct_stats["p50_ms"]
                else None
            )
            scenarios[name] = {
                "direct": direct_stats,
                "tunnel": tunnel_stats,
                "overhead_p50_ms": overhead,
                "p50_ratio": ratio,
            }

        run("mcp_initialize", initialize, 30)
        run(
            "list_files",
            listing,
            50,
            lambda reply: self.assertIn(
                "readme.md", reply["result"]["structuredContent"]["entries"]
            ),
        )
        run(
            "read_file_64kb",
            reading,
            30,
            lambda reply: self.assertIn(
                "content", reply["result"]["structuredContent"]
            ),
        )

        out = Path(
            os.environ.get("AMCP_EVAL_TUNNEL_OUT", "evaluation-results/tunnel")
        )
        out.mkdir(parents=True, exist_ok=True)
        commit = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
        ).stdout.strip()
        report = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "commit": commit,
            "platform": platform.platform(),
            "machine": platform.machine(),
            "cpu_count": os.cpu_count(),
            "python": platform.python_version(),
            "transport": {
                "direct": f"http://127.0.0.1:{h.mcp_port}/mcp",
                "tunnel": "public HTTPS route through local TLS WebSocket relay",
            },
            "samples_per_side": {
                "mcp_initialize": 30,
                "list_files": 50,
                "read_file_64kb": 30,
            },
            "scenarios": scenarios,
            "notes": [
                "Both paths run on the same GitHub runner and loopback interface.",
                "No internet, VPS, DNS lookup or geographic latency is included.",
                "Direct uses plain HTTP keep-alive; tunnel uses TLS HTTPS keep-alive, one WebSocket relay hop and the gateway loopback listener.",
                "latency samples include client request time only; first three calls per side are warmup and excluded.",
            ],
        }
        (out / "tunnel.json").write_text(json.dumps(report, indent=2) + "\n")
        print(
            json.dumps(
                {
                    "out": str(out),
                    "scenarios": {
                        name: value["overhead_p50_ms"]
                        for name, value in scenarios.items()
                    },
                }
            )
        )


if __name__ == "__main__":
    unittest.main()
