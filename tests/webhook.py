import hmac
import json
import secrets
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from queue import Queue

import httpx
import integration


class Webhook(unittest.TestCase):
    def test_signed_decision_and_notification(self):
        inbox = Queue()

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"]))
                self.send_response(204)
                self.end_headers()
                inbox.put((self.path, (body, self.headers.get("x-amcp-signature"))))

        server = self.enterContext(ThreadingHTTPServer(("127.0.0.1", 0), Handler))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        port = integration.port()
        url = f"http://127.0.0.1:{server.server_port}"
        key = secrets.token_hex(32)
        h.start(
            {
                "AMCP_WEBHOOK_URL": url + "/notify",
                "AMCP_WEBHOOK_SECRET": key,
                "AMCP_WEBHOOK_PORT": str(port),
                "AMCP_NTFY_URL": url + "/topic",
            }
        )
        for channel in ["webhook", "ntfy"]:
            h.owner("channels", channel=channel, enabled=True)
        token = h.issue("--write")["token"]

        def signature(body):
            return hmac.new(key.encode(), body, "sha256").hexdigest()

        for tool, args, expected in [
            ("git_status", {}, 204),
            (
                "write_file",
                {"path": "new", "content": "hidden content", "expected_sha256": "new"},
                409,
            ),
        ]:
            rid = h.call(token, tool, **args)["structuredContent"]["id"]
            cards = dict(inbox.get(timeout=5) for _ in range(2))
            body, sig = cards["/notify"]
            self.assertEqual(sig, signature(b"notify." + body))
            self.assertNotIn(b"hidden content", body + cards["/topic"][0])
            decision = json.dumps(
                {"nonce": json.loads(body)["nonce"], "action": "approve"}
            ).encode()

            def respond(tag, decision=decision):
                return h.client.post(
                    f"http://127.0.0.1:{port}/webhooks/decision",
                    content=decision,
                    headers={"X-AMCP-Signature": tag},
                ).status_code

            self.assertEqual(respond(sig), 403)
            for _ in range(50):
                if any(
                    a["id"] == rid and a["deliveries"]["webhook"] == "sent"
                    for a in h.owner()["approvals"]
                ):
                    break
                time.sleep(0.01)
            tag = signature(b"decide." + decision)
            self.assertEqual(respond(tag), expected)
            self.assertEqual(respond(tag), 409)
            if expected == 409:
                h.owner("reject", id=rid)
        self.assertTrue(
            any(
                e["actor"] == "webhook"
                and e["operation"] == "decision"
                and e["outcome"] == "bad_signature"
                for e in h.owner()["events"]
            )
        )
        self.assertNotIn(key, json.dumps(h.owner()))

        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("channel_test", channel="telegram")
        for channel, expected_path in [("webhook", "/notify"), ("ntfy", "/topic")]:
            self.assertEqual(
                h.owner("channel_test", channel=channel),
                {"sent": True},
            )
            path, (body, signature_header) = inbox.get(timeout=5)
            self.assertEqual(path, expected_path)
            if channel == "webhook":
                self.assertEqual(signature_header, signature(b"notify." + body))
                self.assertEqual(json.loads(body)["test"], True)
        events = h.owner()["events"]
        for channel in ["webhook", "ntfy"]:
            self.assertTrue(
                any(
                    e["actor"] == channel
                    and e["operation"] == "test_notification"
                    and e["outcome"] == "sent"
                    for e in events
                )
            )


if __name__ == "__main__":
    unittest.main()
