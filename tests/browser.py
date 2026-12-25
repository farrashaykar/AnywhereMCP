"""Run a disposable browser journey through the same job boundary as an agent."""

import json
import shutil
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import integration


class Preview(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(b"""<title>Sign up</title>
         <label>Alias <input id="alias"></label>
         <button onclick="document.querySelector('p').textContent=document.querySelector('input').value">Preview</button>
         <p></p>""")


@unittest.skipUnless(shutil.which("chromium"), "requires Chromium on PATH")
class Journey(unittest.TestCase):
    def run_recipe(self, headed):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()
        server = ThreadingHTTPServer(("127.0.0.1", 0), Preview)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        recipe = h.home / "recipe.json"
        recipe.write_text(
            json.dumps(
                [
                    {"fill": "Alias", "value": "Sam"},
                    {"click": "Preview"},
                    {"expect": "Sam"},
                ]
            )
        )
        program = sys.executable
        script = (
            Path(__file__).resolve().parents[1] / "sdk/examples/browser_snapshot.py"
        )
        args = [
            "-I",
            str(script),
            f"http://127.0.0.1:{server.server_port}",
            "--chromium",
            shutil.which("chromium"),
            "--recipe",
            str(recipe),
            "--artifacts",
            str(h.home),
        ]
        if headed:
            args = [
                "-a",
                "-s",
                "-screen 0 1440x1000x24 -nolisten tcp",
                sys.executable,
                *args,
                "--headed",
            ]
            program = shutil.which("xvfb-run")
        (h.home / "jobs.toml").write_text(
            f'[journey]\nprogram={json.dumps(program)}\nargs={json.dumps(args)}\nseconds=30\ntool="browser_snapshot"'
        )
        h.start()
        p = h.owner()["policy"]
        p["rules"]["browser_snapshot"] = "allow"
        h.owner("policy", **p)
        token = h.issue("--write", "--job", "journey")["token"]
        result = h.call(token, "browser_snapshot", name="journey")["structuredContent"]
        self.assertTrue(result["ok"], result)
        data = json.loads(result["stdout"])
        self.assertIn("Sam", data["snapshot"])
        self.assertTrue((h.home / data["artifact"]).read_bytes().startswith(b"\x89PNG"))
        self.assertNotIn(str(h.home), result["stdout"])

    def test_headless(self):
        self.run_recipe(False)

    @unittest.skipUnless(shutil.which("xvfb-run"), "requires an Xvfb virtual display")
    def test_virtual_display(self):
        self.run_recipe(True)


if __name__ == "__main__":
    unittest.main()
