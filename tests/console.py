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
        if os.name == "posix":
            fake = self.host.root / "fake-cloudflared"
            fake.write_text(
                "#!/bin/sh\n"
                'echo "INF |  https://console-test.trycloudflare.com  |" >&2\n'
                "trap 'exit 0' TERM INT\n"
                "while true; do sleep 1; done\n"
            )
            fake.chmod(fake.stat().st_mode | 0o111)
            self.host.stop()
            self.host.start({**env.env, "AMCP_CLOUDFLARED_BIN": str(fake)})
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
        p.route(
            "**/api/update_check",
            lambda route: route.fulfill(
                status=200,
                content_type="application/json",
                body=json.dumps(
                    {
                        "current": "2.0.0-beta.1",
                        "latest": "v1.0.2",
                        "update_available": False,
                        "release_url": "https://github.com/farrashaykar/AnywhereMCP/releases/tag/v1.0.2",
                        "release_name": "v1.0.2",
                        "prerelease": False,
                        "checked_at": 1,
                    }
                ),
            ),
        )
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
        self.click("Advanced network")
        expect(p.get_by_text("Built-in reverse tunnel", exact=True)).to_be_visible()
        p.get_by_text("Enter server details manually", exact=True).click()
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
        if os.name != "posix":
            self.skipTest("Quick Tunnel fake helper uses a POSIX script")
        p = self.page
        h = self.host
        self.click("Connections")
        expect(
            p.get_by_role("heading", name="Connect an AI web app automatically")
        ).to_be_visible()
        provider = p.get_by_label("Tunnel provider")
        expect(provider.locator('option[value="relay"]')).to_have_count(1)
        expect(provider.locator('option[value="relay"]')).to_be_enabled()
        provider.select_option("relay")
        expect(
            p.get_by_text("Set up the Built-in reverse tunnel below first.", exact=False)
        ).to_be_visible()
        expect(p.get_by_label("Public relay hostname")).to_be_visible()
        expect(
            p.get_by_role("button", name="Activate AI web access", exact=True)
        ).to_be_disabled()
        provider.select_option("cloudflare")
        p.get_by_text("Advanced options", exact=True).click()
        self.click("Activate AI web access")
        expect(p.get_by_role("status")).to_contain_text(
            "AI web access is active", timeout=15000
        )
        snapshot = h.owner()
        self.assertEqual(snapshot["quick_tunnel"]["state"], "on")
        self.assertEqual(
            snapshot["quick_tunnel"]["endpoint"],
            "https://console-test.trycloudflare.com/mcp",
        )
        self.assertEqual(
            snapshot["tunnels"], ["https://console-test.trycloudflare.com/mcp"]
        )
        self.assertEqual(len(snapshot["agents"]), 1)
        self.assertEqual(snapshot["agents"][0]["name"], "AI web")
        self.assertIsNone(snapshot["agents"][0]["expires"])
        self.assertEqual(
            snapshot["agents"][0]["scope"]["tools"], ["list_files", "read_file"]
        )
        expect(p.locator(".cw-copyrow code.cw-secret")).to_contain_text(
            "Authorization: Bearer "
        )
        header = p.locator(".cw-copyrow code.cw-secret").inner_text()
        expect(p.locator(".cw-copyrow code").first).to_have_text(
            f"https://console-test.trycloudflare.com/mcp/{snapshot['agents'][0]['id']}"
        )

        p.get_by_label("Only one active AI connection at a time").check()
        expect(p.get_by_role("status")).to_contain_text(
            "Single-connection limit enabled"
        )
        self.assertEqual(
            h.owner()["concurrency"]["limits"],
            {"calls": 1, "agents": 1, "tunnels": 1, "idle_seconds": 60},
        )
        p.get_by_label("Only one active AI connection at a time").uncheck()
        expect(p.get_by_role("status")).to_contain_text(
            "Single-connection limit disabled"
        )
        self.assertEqual(
            h.owner()["concurrency"]["limits"],
            {"calls": 8, "agents": 8, "tunnels": 1, "idle_seconds": 0},
        )

        self.click("Turn public access off")
        expect(p.get_by_role("status")).to_contain_text(
            "Public access is off. The token is still active"
        )
        self.assertEqual(h.owner()["quick_tunnel"]["state"], "off")
        self.assertEqual(h.owner()["tunnels"], [])
        self.assertEqual(len(h.owner()["agents"]), 1)
        expect(p.locator(".cw-copyrow code.cw-secret")).to_have_text(header)

        self.click("Activate AI web access")
        expect(p.get_by_role("status")).to_contain_text(
            "AI web access is active", timeout=15000
        )
        self.assertEqual(len(h.owner()["agents"]), 1)
        self.assertEqual(
            h.owner()["tunnels"], ["https://console-test.trycloudflare.com/mcp"]
        )
        expect(p.locator(".cw-copyrow code.cw-secret")).to_have_text(header)

        p.get_by_text("Advanced options", exact=True).click()
        p.get_by_text("OAuth settings", exact=True).click()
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
        self.assertEqual(oauth["host"], "console-test.trycloudflare.com")
        self.assertNotIn("fixture-secret", json.dumps(h.owner()))

        # The panel unmounts when navigating away; the token remains active
        # and cleanup must still work from persisted owner state.
        self.click("Activity")
        self.click("Connections")
        expect(
            p.get_by_role("heading", name="Connect an AI web app automatically")
        ).to_be_visible()
        expect(
            p.get_by_text("token is active and stays the same after restart", exact=False)
        ).to_be_visible()
        self.assertEqual(len(h.owner()["agents"]), 1)
        self.assertEqual(
            h.owner()["tunnels"], ["https://console-test.trycloudflare.com/mcp"]
        )
        self.click("Revoke access")
        expect(p.get_by_role("status")).to_contain_text(
            "Public access stopped and the AI web token was revoked"
        )
        snapshot = h.owner()
        self.assertEqual(snapshot["agents"], [])
        self.assertEqual(snapshot["tunnels"], [])
        self.assertFalse(snapshot["oauth"]["configured"])
        self.assertEqual(snapshot["quick_tunnel"]["state"], "off")
        self.assertFalse(snapshot["quick_tunnel"]["configured"])
        self.assertFalse((h.home / "quick.toml").exists())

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
        self.click("Advanced network")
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

    def test_edit_connection_and_update_info(self):
        p = self.page
        h = self.host
        issued = h.owner(
            "issue",
            name="Editable",
            minutes=60,
            no_lease=False,
            readonly=True,
            scope={"tools": ["list_files"], "jobs": []},
        )
        self.click("Refresh")
        self.click("Connections")
        row = p.locator("article.entry", has_text="Editable")
        expect(row).to_be_visible()
        row.get_by_role("button", name="Edit", exact=True).click()
        dialog = p.get_by_role("dialog")
        expect(dialog).to_contain_text("Edit connection")
        p.get_by_label("Agent name").fill("Renamed")
        p.get_by_label("Access").select_option(label="Follow tool rules")
        p.get_by_label("Limit this connection", exact=False).uncheck()
        self.click("Save changes")
        expect(p.get_by_role("status")).to_contain_text("Connection updated")
        expect(p.locator("article.entry", has_text="Renamed")).to_be_visible()
        agent = next(
            item for item in h.owner()["agents"] if item["id"] == issued["id"]
        )
        self.assertEqual(agent["name"], "Renamed")
        self.assertFalse(agent["readonly"])
        self.assertIsNone(agent["scope"])
        self.assertFalse(h.call(issued["token"], "list_files")["isError"])

        self.click("Settings")
        expect(
            p.get_by_role("heading", name="Version and updates")
        ).to_be_visible()
        expect(p.get_by_text("What's new", exact=True)).to_be_visible()
        expect(p.locator(".release-notes li").first).to_be_visible()
        expect(
            p.get_by_text("The console checks for updates on open", exact=False)
        ).to_be_visible()

    def test_update_check_banner(self):
        p = self.page
        payload = {
            "current": "2.0.0-beta.1",
            "latest": "v2.0.0-beta.2",
            "update_available": True,
            "release_url": "https://github.com/farrashaykar/AnywhereMCP/releases/tag/v2.0.0-beta.2",
            "release_name": "v2.0.0-beta.2",
            "prerelease": True,
            "checked_at": 1,
        }
        p.route(
            "**/api/update_check",
            lambda route: route.fulfill(
                status=200,
                content_type="application/json",
                body=json.dumps(payload),
            ),
        )
        self.click("Settings")
        expect(p.get_by_text("Version and updates", exact=True)).to_be_visible()
        self.click("Check for updates")
        expect(p.get_by_role("status")).to_contain_text(
            "AnywhereMCP v2.0.0-beta.2 is available."
        )
        expect(
            p.get_by_text(
                "https://github.com/farrashaykar/AnywhereMCP/releases/tag/v2.0.0-beta.2",
                exact=False,
            )
        ).to_be_visible()
        self.click("Overview")
        expect(p.get_by_role("status")).to_contain_text(
            "Update available: v2.0.0-beta.2. You are on 2.0.0-beta.1."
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
