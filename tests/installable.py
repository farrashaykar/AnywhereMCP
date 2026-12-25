import os
import shutil
import unittest
from pathlib import Path

import desktop
import integration
from playwright.sync_api import expect, sync_playwright


class Installable(unittest.TestCase):
    def test_dashboard_and_takeover(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        desktop.configure(h)
        pw = self.enterContext(sync_playwright())
        context = pw.chromium.launch_persistent_context(
            str(h.root / "browser"),
            executable_path=shutil.which("chromium"),
            viewport={"width": 1280, "height": 1080},
        )
        self.addCleanup(context.close)
        p = context.new_page()
        p.set_default_timeout(8000)
        p.goto(h.base)
        p.evaluate("navigator.serviceWorker.ready.then(r=>r.scope)")
        p.reload()
        p.wait_for_function("!!navigator.serviceWorker.controller")
        cdp = context.new_cdp_session(p)
        manifest = cdp.send("Page.getAppManifest")
        self.assertFalse(manifest["errors"])
        errors = cdp.send("Page.getInstallabilityErrors")["installabilityErrors"]
        self.assertEqual(errors, [])
        p.get_by_label("Owner key").fill(h.admin)

        def click(text):
            p.get_by_role("button", name=text, exact=True).click()

        click("Open dashboard")
        click("Jobs")
        click("Start desktop")
        preview = p.get_by_alt_text("Live application screen")
        expect(preview).to_be_visible()
        p.wait_for_function("document.querySelector('.screen img')?.naturalWidth===960")
        click("Share with agents")
        expect(p.get_by_text("Agent access enabled", exact=False)).to_be_visible()
        if os.getenv("AMCP_SHOTS"):
            p.screenshot(path=str(Path(os.environ["AMCP_SHOTS"]) / "desktop.png"))
        click("Take over")
        with p.expect_download() as d:
            p.get_by_text("Save PNG").click()
        self.assertTrue(d.value.path().read_bytes().startswith(b"\x89PNG"))
        click("Stop desktop")
        expect(preview).to_have_count(0)
        self.assertEqual(p.evaluate("caches.keys()"), [])
        context.set_offline(True)
        p.reload()
        expect(
            p.get_by_text("The local gateway is offline", exact=False)
        ).to_be_visible()


if __name__ == "__main__":
    unittest.main()
