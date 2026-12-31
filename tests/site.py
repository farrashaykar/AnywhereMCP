"""Serve the extracted static site without any internet or gateway access."""

import functools
import shutil
import threading
import unittest
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


class Tour(unittest.TestCase):
    def test_offline(self):
        pw = self.enterContext(sync_playwright())
        browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
        self.addCleanup(browser.close)
        page = browser.new_page()
        path = Path(__file__).resolve().parents[1] / "docs" / "index.html"
        server = self.enterContext(
            ThreadingHTTPServer(
                ("127.0.0.1", 0),
                functools.partial(SimpleHTTPRequestHandler, directory=str(path.parent)),
            )
        )
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        root = f"http://127.0.0.1:{server.server_port}/"
        external = []

        def offline(route):
            if route.request.url.startswith(root):
                route.continue_()
            else:
                external.append(route.request.url)
                route.abort()

        page.route("**/*", offline)
        page.goto(root)
        self.assertFalse(external)
        for width in (320, 1360):
            page.set_viewport_size({"width": width, "height": 860})
            self.assertTrue(
                page.evaluate("document.documentElement.scrollWidth<=innerWidth")
            )
        for url in page.locator("a[href]").evaluate_all(
            "links=>links.map(a=>a.getAttribute('href'))"
        ):
            if not url.startswith("#") and not url.startswith(("http://", "https://")):
                self.assertTrue((path.parent / url).is_file(), url)
        page.get_by_text("Reject", exact=True).click()
        expect(page.get_by_role("status")).to_contain_text("Rejected")
        page.get_by_text("Start over").click()
        page.get_by_text("Approve once").click()
        page.locator("#resume").click()
        expect(page.locator("#resume")).to_be_disabled()
        expect(page.get_by_role("status")).to_contain_text("Hello from the workspace")


if __name__ == "__main__":
    unittest.main()
