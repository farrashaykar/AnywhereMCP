"""RFC 9728 discovery and RFC 7662 resource-server checks against a local issuer."""

import base64
import json
import threading
import time
import unittest
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import integration


class OAuth(unittest.TestCase):
    def test_bound_issuer(self):
        seen = []
        claims = {}

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                body = urllib.parse.parse_qs(
                    self.rfile.read(int(self.headers["Content-Length"])).decode()
                )
                if (
                    self.path != "/introspect"
                    or self.headers.get("Authorization")
                    != "Basic " + base64.b64encode(b"gateway:fixture").decode()
                ):
                    self.send_error(401)
                    return
                seen.append(body["token"][0])
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps(claims).encode())

        server = self.enterContext(ThreadingHTTPServer(("127.0.0.1", 0), Handler))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        issuer = f"http://127.0.0.1:{server.server_port}"
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        host = "auth.example.org"
        url = f"https://{host}/mcp"
        h.owner("tunnel", url=url)
        grant = h.issue("--tool", "list_files")
        h.stop()
        h.start(
            {
                "AMCP_OAUTH_" + k: v
                for k, v in {
                    "HOST": host,
                    "ISSUER": issuer,
                    "INTROSPECTION": issuer + "/introspect",
                    "USER": "gateway",
                    "PASSWORD": "fixture",
                    "SUBJECT": "owner",
                    "CLIENT_ID": "desktop",
                    "AGENT_TOKEN": grant["token"],
                }.items()
            }
        )
        headers = {"Host": host}
        discovery = "/.well-known/oauth-protected-resource/mcp"
        metadata = h.client.get(h.endpoint[:-4] + discovery, headers=headers).json()
        self.assertEqual(metadata["authorization_servers"], [issuer])
        self.assertEqual(metadata["resource"], url)

        def request(token="external"):
            return h.client.post(
                h.endpoint,
                headers={**headers, "Authorization": "Bearer " + token},
                json={"jsonrpc": "2.0", "id": 1, "method": "tools/list"},
            )

        unauthorized = request(grant["token"])
        self.assertEqual(unauthorized.status_code, 401)
        self.assertIn(discovery, unauthorized.headers["www-authenticate"])
        self.assertEqual(request(h.admin).status_code, 401)
        self.assertFalse(seen)
        valid = {
            "active": True,
            "iss": issuer,
            "sub": "owner",
            "client_id": "desktop",
            "aud": url,
            "scope": "mcp",
            "exp": int(time.time()) + 300,
            "token_type": "bearer",
        }
        for k, v in {
            "active": False,
            "iss": "other",
            "sub": "other",
            "client_id": "other",
            "aud": "elsewhere",
            "scope": "mcp_admin",
            "exp": 0,
            "nbf": int(time.time()) + 600,
            "token_type": "refresh_token",
        }.items():
            claims = {**valid, k: v}
            self.assertEqual(request().status_code, 401, k)
        claims = valid
        tools = request().json()["result"]["tools"]
        self.assertNotIn("write_file", [t["name"] for t in tools])
        self.assertIn("list_files", [t["name"] for t in tools])
        h.cli("revoke", grant["id"])
        self.assertEqual(request().status_code, 401)
        self.assertEqual(set(seen), {"external"})


if __name__ == "__main__":
    unittest.main()
