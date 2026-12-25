"""Exercise the SDK through a TLS reverse proxy without an external tunnel."""

import asyncio
import shutil
import ssl
import subprocess
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import httpx
import integration
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


class Proxy(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/mcp":
            self.send_error(404)
            return
        response = self.server.gateway.client.post(
            self.server.gateway.endpoint,
            content=self.rfile.read(int(self.headers["Content-Length"])),
            headers={
                "Host": "gateway.example.org",
                "Content-Type": "application/json",
                "Authorization": self.headers.get("Authorization", ""),
            },
        )
        self.send_response(response.status_code)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(response.content)


@unittest.skipUnless(shutil.which("openssl"), "requires OpenSSL")
class TLS(unittest.TestCase):
    def test_remote_sdk(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        key, cert = h.root / "tls.key", h.root / "tls.crt"
        subprocess.run(
            [
                "openssl",
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                str(key),
                "-out",
                str(cert),
                "-days",
                "1",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=IP:127.0.0.1",
            ],
            check=True,
            capture_output=True,
            timeout=20,
        )
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        server = ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
        server.gateway = h
        server.socket = context.wrap_socket(server.socket, server_side=True)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        public = f"https://127.0.0.1:{server.server_port}"
        h.owner("tunnel", url="https://gateway.example.org/mcp")
        token = h.issue("--tool", "list_files")["token"]

        async def check():
            async with httpx.AsyncClient(
                verify=ssl.create_default_context(cafile=str(cert)),
                trust_env=False,
                headers={"Authorization": "Bearer " + token},
            ) as client:
                self.assertEqual(
                    (await client.post(public + "/api/state", json={})).status_code, 404
                )
                async with (
                    streamable_http_client(
                        public + "/mcp", http_client=client
                    ) as streams,
                    ClientSession(streams[0], streams[1]) as session,
                ):
                    await session.initialize()
                    result = await session.call_tool("list_files", {})
                    self.assertEqual(result.structuredContent["entries"], ["readme.md"])
                    self.assertTrue(
                        (
                            await session.call_tool("read_file", {"path": "readme.md"})
                        ).isError
                    )

        asyncio.run(check())


if __name__ == "__main__":
    unittest.main()
