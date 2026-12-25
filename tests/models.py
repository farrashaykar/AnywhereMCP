"""Provider contracts and state changes with a deterministic loopback HTTP server."""

import json
import sqlite3
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import httpx
import integration


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send(self, data):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())

    def do_GET(self):
        if self.path == "/api/tags":
            self.send({"models": [{"name": "nomic-embed-text"}, {"name": "llama3.2"}]})
        elif self.path == "/v1/models":
            self.send({"data": [{"id": "minilm"}]})
        else:
            self.send_error(404)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        server = self.server
        server.calls.append((self.path, self.headers.get("Authorization"), body))
        if server.fail:
            self.send_error(500, "sensitive upstream error")
        elif self.path in ["/api/embed", "/v1/embeddings"]:
            server.received.set()
            server.resume.wait(timeout=5)
            v = server.vector
            if v is None:
                v = (
                    [1, 0]
                    if any(
                        term in body["input"].lower()
                        for term in ["sqlite", "storage", "disk"]
                    )
                    else [0, 1]
                )
            self.send(
                {"embeddings": [v]}
                if self.path == "/api/embed"
                else {"data": [{"embedding": v}]}
            )
        elif self.path in ["/api/chat", "/v1/chat/completions"]:
            msg = {"content": "Ready."}
            if body.get("tools"):
                msg["tool_calls"] = [
                    {
                        "function": {
                            "name": "read_file",
                            "arguments": json.dumps({"path": "readme.md"}),
                        }
                    }
                ]
            self.send(
                {"message": msg}
                if self.path == "/api/chat"
                else {"choices": [{"message": msg}]}
            )
        else:
            self.send_error(404)


class Models(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        server = self.server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
        server.calls = []
        server.vector = None
        server.fail = False
        server.received = threading.Event()
        server.resume = threading.Event()
        server.resume.set()
        threading.Thread(target=server.serve_forever, daemon=True, args=(0.01,)).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        url = f"http://127.0.0.1:{server.server_port}"
        self.env = {
            "AMCP_OLLAMA_URL": url,
            "AMCP_CHAT_BASE_URL": url + "/v1",
            "AMCP_EMBED_BASE_URL": url + "/v1",
            "AMCP_CHAT_API_KEY": "test-chat",
            "AMCP_EMBED_API_KEY": "test-embed",
        }
        h.start(self.env)
        self.cfg = h.owner("ai")["settings"]
        self.cfg.update(
            chat={
                "provider": "compatible",
                "name": "llama3.2",
                "endpoint": url + "/v1",
            },
            embedding={
                "provider": "ollama",
                "name": "nomic-embed-text",
                "endpoint": url,
            },
            mode="hybrid",
        )

    def test_list_and_probe(self):
        h = self.h
        for task, provider, name in [
            ("embedding", "ollama", "nomic-embed-text"),
            ("chat", "compatible", "minilm"),
        ]:
            self.assertIn(
                name, h.owner("models", task=task, provider=provider)["names"]
            )
            h.owner("test_model", task=task, model=self.cfg[task])
        self.assertIsNone(self.server.calls[0][1])
        self.assertEqual(self.server.calls[1][1], "Bearer test-chat")
        self.assertNotIn("test-chat", json.dumps(h.owner()))
        self.cfg["embedding"]["endpoint"] = "http://127.0.0.1:1"
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("ai", **self.cfg)

    def test_keyword_and_hybrid(self):
        h = self.h
        h.owner("note", body="Use SQLite.")
        h.owner("note", body="Ask the reviewer.")
        self.assertFalse(h.owner("search", query="storage")["items"])
        self.assertFalse(self.server.calls)
        h.owner("ai", **self.cfg)
        item = h.owner("search", query="storage")["items"][0]
        self.assertEqual(item["text"], "Use SQLite.")
        self.assertEqual(h.owner("ai")["indexed"], 2)
        self.server.fail = True
        failed = h.owner("search", query="SQLite")
        self.assertEqual(failed["mode"], "keyword")
        self.assertTrue(failed["warning"])
        self.assertEqual(failed["items"][0]["id"], item["id"])
        with self.assertRaises(httpx.HTTPStatusError) as e:
            h.owner("search", query="SQLite", mode="semantic")
        self.assertNotIn("sensitive upstream", e.exception.response.text)

    def test_index_restart_switch_and_invalid_vector(self):
        h = self.h
        h.owner("ai", **self.cfg)
        h.owner("note", body="SQLite")
        self.assertEqual(h.owner("rebuild")["indexed"], 1)
        h.stop()
        h.start(self.env)
        self.assertEqual(h.owner("ai")["dimensions"], 2)
        for invalid in [[0, 0], [], [1] * 8193]:
            self.server.vector = invalid
            with self.assertRaises(httpx.HTTPStatusError):
                h.owner("rebuild")
            self.assertEqual(h.owner("ai")["indexed"], 1)
        self.server.vector = [1, 2, 3]
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("search", query="disk", mode="semantic")
        self.assertEqual(h.owner("rebuild")["dimensions"], 3)
        self.cfg["embedding"]["name"] = "other-model"
        self.assertEqual(h.owner("ai", **self.cfg)["indexed"], 0)
        self.assertEqual(h.owner("rebuild")["indexed"], 1)
        self.assertEqual(h.owner("clear_index")["total"], 1)
        self.assertEqual(h.owner("ai")["indexed"], 0)

    def test_delete_during_rebuild(self):
        h = self.h
        h.owner("ai", **self.cfg)
        old = h.owner("note", body="SQLite")["saved"]
        self.server.resume.clear()
        with ThreadPoolExecutor(1) as ex:
            result = ex.submit(h.owner, "rebuild")
            self.assertTrue(self.server.received.wait(4))
            h.owner("forget", id=old)
            new = h.owner("note", body="Unrelated")["saved"]
            self.server.resume.set()
            self.assertGreater(new, old)
            self.assertEqual(result.result()["indexed"], 0)

    def test_mcp_approval_and_kind(self):
        h = self.h
        h.owner("ai", **self.cfg)
        h.owner("note", body="SQLite")
        h.owner("note", body="SQLite follow-up", kind="handoff")
        token = h.issue()["token"]
        for tool, kind in [("handoff_read", "handoff"), ("memory_search", "note")]:
            before = len(self.server.calls)
            req = h.call(token, tool, mode="semantic", query="storage")[
                "structuredContent"
            ]
            self.assertEqual(before, len(self.server.calls))
            h.owner("approve", id=req["id"])
            result = h.call(token, "approval_resume", id=req["id"])["structuredContent"]
            self.assertEqual([v["kind"] for v in result["items"]], [kind])
        self.assertTrue(h.call(token, "memory_search", mode="bad")["isError"])

    def test_chat_opt_in_and_history(self):
        h = self.h
        h.owner("note", body="SQLite")
        h.owner("ai", **self.cfg)
        first = h.owner("chat", text="storage")
        self.assertFalse(first["sources"])
        self.assertNotIn("SQLite", str(self.server.calls))
        second = h.owner(
            "chat",
            text="disk",
            history=[{"question": "storage", "answer": first["answer"]}],
            context=True,
        )
        self.assertEqual(second["sources"][0]["text"], "SQLite")
        messages = self.server.calls[-1][2]["messages"]
        self.assertEqual(
            [m["role"] for m in messages], ["system", "user", "assistant", "user"]
        )
        self.assertIn("SQLite", messages[-1]["content"])
        self.assertNotIn(h.admin, str(self.server.calls))
        self.assertFalse(h.owner()["approvals"])

    def test_tool_proposal(self):
        h = self.h
        h.owner("ai", **self.cfg)
        token = h.issue()["token"]
        proposal = h.owner("chat", text="Read the file", tools=True)["proposal"]
        self.assertEqual(proposal["tool"], "read_file")
        self.assertFalse(h.owner()["approvals"])
        req = h.owner("run_proposal", token=token, **proposal)
        self.assertEqual(req["status"], "approval_required")
        h.owner("approve", id=req["id"])
        resume = {"token": token, "tool": "approval_resume", "args": {"id": req["id"]}}
        self.assertEqual(h.owner("run_proposal", **resume)["content"], "Only for tests")
        self.assertEqual(h.owner("run_proposal", **resume), {"status": "consumed"})
        self.assertNotIn(token, str(self.server.calls))
        self.assertNotIn("Only for tests", str(self.server.calls))

    def test_retention_export_and_secret_filter(self):
        h = self.h
        token = h.issue("--write")["token"]
        with self.assertRaises(httpx.HTTPStatusError):
            h.owner("note", body="key " + h.admin)
        self.assertTrue(h.call(token, "memory_save", body="secret " + token)["isError"])
        self.assertFalse(h.owner()["approvals"])
        h.owner("ai", **self.cfg)
        h.owner("note", body="old")
        h.owner("note", body="current")
        h.owner("rebuild")
        with sqlite3.connect(h.home / "gateway.db") as conn:
            conn.execute("UPDATE memory SET created=0 WHERE body='old'")
        h.owner("ai", **dict(self.cfg, retention_days=1))
        self.assertEqual(h.owner("ai")["indexed"], 1)
        self.assertEqual(
            [m["text"] for m in h.owner("export_memory")["items"]], ["current"]
        )


if __name__ == "__main__":
    unittest.main()
