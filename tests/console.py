"""Run dashboard acceptance tests against an isolated gateway with model fixtures."""

import json
import os
import shutil
import sys
import unittest
from pathlib import Path

import models
from playwright.sync_api import expect, sync_playwright
from ui_host import UiHost


class Console(unittest.TestCase):
    def setUp(self):
        env = models.Models()
        self.addCleanup(env.doCleanups)
        env.setUp()
        self.host = env.h
        self.cfg = env.cfg
        self.ui = UiHost(self.host)
        self.addCleanup(self.ui.close)
        pw = self.enterContext(sync_playwright())
        browser = pw.chromium.launch(
            executable_path=shutil.which("chromium"), headless=True
        )
        self.addCleanup(browser.close)
        self.page = p = browser.new_page(viewport={"width": 1360, "height": 920})
        self.errors = []
        p.on("pageerror", lambda e: self.errors.append(str(e)))
        p.on("dialog", lambda dialog: dialog.accept())
        p.set_default_timeout(6000)
        p.goto(self.ui.base)
        p.evaluate("document.fonts.ready")
        self.shot("signin")
        p.get_by_label("Owner key").fill(self.host.admin)
        self.click("Open dashboard")
        # The workflow fixture restarts the server. Let the initial state
        # request finish before the test can stop its listener.
        expect(p.get_by_role("button", name="Refresh", exact=True)).to_be_visible()

    def tearDown(self):
        self.assertFalse(self.errors, self.errors)

    def shot(self, name):
        out = os.getenv("AMCP_SHOTS")
        if out:
            self.page.screenshot(path=str(Path(out) / (name + ".png")), full_page=True)

    def click(self, name):
        self.page.get_by_role("button", name=name, exact=True).click()

    def test_emergency_lock(self):
        h = self.host
        h.issue("--no-lease")
        self.click("Workflows")
        self.click("Kill switch")
        expect(self.page.get_by_text("Gateway locked", exact=True)).to_be_visible()
        self.assertTrue(h.owner()["locked"])
        self.shot("locked")
        self.click("Unlock gateway")
        expect(
            self.page.get_by_role("button", name="Resume", exact=True)
        ).to_be_enabled()
        self.assertFalse(h.owner()["agents"])
        self.assertTrue(h.owner()["policy"]["paused"])

    def test_concurrency_settings(self):
        p = self.page
        h = self.host
        self.click("Policies")
        self.click("Concurrency")
        self.click("One agent")
        p.get_by_label("Tunnel hostnames", exact=False).select_option("2")
        self.click("Save limits")
        expect(p.get_by_role("status")).to_contain_text("Access limits saved")
        self.assertEqual(
            h.owner()["concurrency"]["limits"],
            {"calls": 1, "agents": 1, "tunnels": 2, "idle_seconds": 60},
        )
        token = h.issue()["token"]
        self.assertFalse(h.call(token, "list_files")["isError"])
        self.click("Refresh")
        expect(p.get_by_role("button", name="Release slot")).to_be_visible()
        self.shot("access-limits")
        self.click("Release slot")
        expect(p.get_by_text("Idle slot released.", exact=False)).to_be_visible()
        self.click("Connections")
        expect(p.get_by_text("Built-in reverse tunnel", exact=True)).to_be_visible()
        expect(p.get_by_label("Server URL")).to_be_visible()
        for i in [1, 2]:
            p.get_by_text(
                "Connect through a tunnel" if i == 1 else "Manage tunnels", exact=True
            ).click()
            p.get_by_label("Public MCP URL").fill(f"https://node{i}.example.org/mcp")
            self.click("Save URL")
            expect(p.get_by_role("status")).to_contain_text("Tunnel hostname saved")
            expect(p.get_by_text("Manage tunnels", exact=True)).to_be_visible()
        self.assertEqual(len(h.owner()["tunnels"]), 2)
        p.get_by_text("Manage tunnels", exact=True).click()
        expect(p.get_by_text("All 2 tunnel slots", exact=False)).to_be_visible()
        self.shot("tunnels")
        p.get_by_role("button", name="Forget URL").first.click()
        expect(p.get_by_role("status")).to_contain_text("URL removed")
        self.assertEqual(h.owner()["tunnels"], ["https://node2.example.org/mcp"])

    def test_connect_ai_web_wizard(self):
        p = self.page
        h = self.host
        self.click("Connections")
        expect(
            p.get_by_role("heading", name="Connect an AI web app in three steps")
        ).to_be_visible()
        self.click("Create safe access")
        expect(p.get_by_role("status")).to_contain_text("Safe access created")
        expect(p.locator(".cw-copyrow code.cw-secret")).to_contain_text(
            "Authorization: Bearer "
        )
        agents = h.owner()["agents"]
        self.assertEqual(agents[-1]["name"], "AI web")
        self.assertEqual(
            agents[-1]["scope"]["tools"], ["list_files", "read_file"]
        )
        p.get_by_label("Public relay hostname").fill("mcp.example.org")
        p.get_by_label("Email for the TLS certificate").fill("owner@example.org")
        expect(p.locator(".cw-cmd pre")).to_contain_text(
            "install-relay.sh | sudo sh -s -- --host mcp.example.org"
        )
        expect(p.locator(".cw-cmd pre")).to_contain_text(
            "--email owner@example.org"
        )
        self.click("Cloudflare Quick Tunnel (temporary)")
        expect(p.get_by_text("Temporary and third-party", exact=False)).to_be_visible()
        p.get_by_label("Public HTTPS address").fill("https://trial.trycloudflare.com")
        self.click("Save public URL")
        expect(p.get_by_role("status")).to_contain_text("Public URL registered")
        self.assertEqual(h.owner()["tunnels"], ["https://trial.trycloudflare.com/mcp"])
        expect(p.locator(".cw-copyrow code").last).to_have_text(
            "https://trial.trycloudflare.com/mcp"
        )
        p.get_by_label("This AI web app uses OAuth").check()
        p.get_by_label("OAuth issuer URL").fill("https://id.example.org/realms/team")
        p.get_by_label("OAuth introspection URL").fill(
            "https://id.example.org/realms/team/protocol/openid-connect/token/introspect"
        )
        p.get_by_label("OAuth client ID").fill("desktop")
        p.get_by_label("OAuth client secret").fill("fixture-secret")
        p.get_by_label("OAuth introspection user").fill("gateway")
        p.get_by_label("OAuth allowed subject").fill("owner")
        self.click("Save OAuth settings")
        expect(p.get_by_role("status")).to_contain_text("OAuth settings saved and applied")
        oauth = h.owner()["oauth"]
        self.assertTrue(oauth["configured"])
        self.assertEqual(oauth["host"], "trial.trycloudflare.com")
        self.assertNotIn("fixture-secret", json.dumps(h.owner()))
        # The panel unmounts when navigating away; cleanup must still work
        # from persisted owner state after returning.
        self.click("Activity")
        self.click("Connections")
        expect(
            p.get_by_role("heading", name="Connect an AI web app in three steps")
        ).to_be_visible()
        self.click("Disconnect access")
        expect(p.get_by_role("status")).to_contain_text("Public access stopped")
        self.assertEqual(h.owner()["agents"], [])
        self.assertEqual(h.owner()["tunnels"], [])
        self.assertFalse(h.owner()["oauth"]["configured"])

    def test_job_save_helper(self):
        p = self.page
        h = self.host
        self.click("Workflows")
        p.get_by_text("Job setup helper").click()
        p.get_by_label("Job ID").fill("from-console")
        p.get_by_label("Program path").fill(sys.executable)
        p.get_by_label("Arguments, one per line").fill("-I\n-V")
        self.click("Save job")
        expect(p.locator(".job-helper")).to_contain_text("saved to jobs.toml")
        text = (h.home / "jobs.toml").read_text()
        self.assertIn("[from-console]", text)
        self.assertIn("args = [", text)
        self.assertNotIn("from-console", h.owner()["jobs"])

    def test_workflow_editor(self):
        h = self.host
        h.stop()
        program = json.dumps(sys.executable)
        (h.home / "jobs.toml").write_text(
            "".join(
                f'[{job}]\nprogram={program}\nargs=["-I","-V"]\nseconds=10\ntool="run_task"\nworkflow_only=true\n'
                for job in ("compile", "smoke")
            )
        )
        h.start()
        policy = h.owner()["policy"]
        policy["rules"]["run_task"] = "allow"
        h.owner("policy", **policy)
        with self.page.expect_response(self.ui.base + "/api/state"):
            self.click("Refresh")
        self.click("Workflows")
        self.click("New workflow")
        self.page.get_by_label("Workflow name").fill("Release checks")
        self.click("smoke")
        self.click("compile")
        self.click("Move step 2 up")
        self.click("Save workflow")
        self.click("Run now")
        expect(self.page.get_by_text("ok", exact=True)).to_be_visible(timeout=10000)
        self.assertEqual(h.owner()["workflows"][0]["steps"], ["compile", "smoke"])
        self.click("Delete")
        expect(self.page.get_by_text("Release checks", exact=True)).to_have_count(0)

    def test_onboard_tunnel_and_limited_connection(self):
        p = self.page
        self.click("Connections")
        p.get_by_text("Connect through a tunnel").click()
        guide = p.get_by_label("Setup guide")
        guide.select_option("tailscale")
        expect(p.get_by_text("tailscale serve --bg", exact=False)).to_be_visible()
        guide.select_option("cloudflare")
        expect(p.get_by_text("Cloudflare Zero Trust", exact=False)).to_be_visible()
        p.get_by_label("Public MCP URL").fill("https://lab.example.org/mcp")
        self.click("Save URL")
        expect(p.locator(".endpoint code")).to_have_text("https://lab.example.org/mcp")
        self.click("Add connection")
        p.get_by_label("Agent name").fill("Notes")
        p.get_by_label("Limit this connection", exact=False).check()
        p.get_by_label("memory_search", exact=True).check()
        self.click("Create token")
        expect(p.get_by_text("Scope · memory_search", exact=True)).to_be_visible()
        self.assertEqual(
            self.host.owner()["agents"][0]["scope"]["tools"], ["memory_search"]
        )

    def test_recovery(self):
        p = self.page
        self.click("Activity")
        self.click("Enable recovery")
        expect(p.get_by_text("Disable and erase")).to_be_visible()
        token = self.host.issue("--write")["token"]
        rid = self.host.call(
            token,
            "write_file",
            path="plan.md",
            content="Check diagnostics",
            expected_sha256="new",
        )["structuredContent"]["id"]
        self.click("Approvals")
        self.click("Refresh")
        self.click("Compare versions")
        expect(p.get_by_text("Check diagnostics", exact=True)).to_be_visible()
        self.click("Approve once")
        expect(p.get_by_role("status")).to_contain_text("Approved.")
        self.host.call(token, "approval_resume", id=rid)
        self.click("Activity")
        self.click("Refresh")
        self.click("Roll back")
        expect(p.get_by_role("status")).to_contain_text("Write reverted.")
        self.assertFalse((self.host.workspace / "plan.md").exists())
        with p.expect_download() as download:
            self.click("Export activity")
        self.assertEqual(
            json.loads(download.value.path().read_text())["runs"][0]["outcome"], "ok"
        )

    def test_models_to_chat(self):
        p = self.page
        self.click("Models")
        p.get_by_text("Choose a model and check device requirements").click()
        expect(p.get_by_text("This device", exact=True)).to_be_visible()
        p.get_by_label("Provider for embedding").select_option("ollama")
        self.click("Find models")
        expect(p.locator("#embedding-models option")).to_have_count(2)
        p.get_by_label("Model for embedding").fill("nomic-embed-text")
        self.click("Test model")
        expect(p.get_by_role("status")).to_contain_text("2 dimensions")
        p.get_by_label("Provider for chat").select_option("compatible")
        p.get_by_label("Model for chat").fill("llama3.2")
        p.get_by_label("Default search").select_option("hybrid")
        self.click("Save settings")
        expect(p.get_by_role("status")).to_have_text("Settings saved.")
        self.shot("models")
        self.click("Memory")
        self.click("New entry")
        p.get_by_label("New note").fill("Use SQLite for this project.")
        self.click("Save note")
        expect(p.get_by_text("Use SQLite for this project.")).to_be_visible()
        p.get_by_label("Search all memory").fill("storage")
        self.click("Search")
        expect(p.get_by_text("similarity 1.00", exact=False)).to_be_visible()
        with p.expect_download() as download:
            self.click("Export")
        self.assertEqual(
            json.loads(download.value.path().read_text())[0]["text"],
            "Use SQLite for this project.",
        )
        self.shot("memory")
        self.click("Models")
        self.click("Clear index")
        expect(p.get_by_text("0 of 1 indexed")).to_be_visible()
        self.click("Rebuild")
        expect(p.get_by_text("1 of 1 indexed")).to_be_visible()
        self.click("Chat")
        p.get_by_label("Message", exact=True).fill("storage")
        p.get_by_label("Include memory").check()
        p.get_by_label("Suggest tools").check()
        self.click("Send")
        p.get_by_text("Shared context", exact=False).click()
        expect(p.get_by_text("[1] Use SQLite for this project.")).to_be_visible()
        self.shot("chat")
        token = self.host.issue()["token"]
        p.get_by_label("Agent token", exact=True).fill(token)
        self.click("Submit request")
        expect(p.get_by_text("Review in Approvals", exact=False)).to_be_visible()
        self.click("Approvals")
        self.click("Refresh")
        self.click("Approve once")
        expect(p.get_by_role("status")).to_contain_text("Approved.")
        self.click("Chat")
        p.get_by_label("Agent token", exact=True).fill(token)
        self.click("Resume request")
        expect(p.get_by_text("Only for tests", exact=False)).to_be_visible()
        self.click("Clear chat")
        expect(p.get_by_text("Only for tests", exact=False)).to_have_count(0)

    def test_mobile(self):
        p = self.page
        self.host.owner("ai", **self.cfg)
        self.click("Refresh")
        self.click("Toggle theme")
        for width in (390, 320, 768):
            p.set_viewport_size({"width": width, "height": 844})
            for page in (
                "Overview",
                "Models",
                "Memory",
                "Chat",
                "Policies",
                "Connections",
                "Activity",
                "Workflows",
                "Approvals",
            ):
                self.click(page)
                if page == "Memory":
                    self.click("New entry")
                if width == 390 and page in ("Models", "Overview"):
                    self.shot("mobile-" + page.lower())
                self.assertTrue(
                    p.evaluate("document.documentElement.scrollWidth<=innerWidth"),
                    (page, width),
                )


if __name__ == "__main__":
    unittest.main()
