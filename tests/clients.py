"""Use the official SDK to negotiate both client transports with a real daemon."""

import asyncio
import json
import os
import shutil
import sys
import unittest
from pathlib import Path

import httpx
import integration
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp.client.streamable_http import streamable_http_client
from playwright.sync_api import expect, sync_playwright
from ui_host import UiHost


class Clients(unittest.TestCase):
    def setUp(self):
        self.host = integration.Gateway()
        self.addCleanup(self.host.doCleanups)
        self.host.setUp()

    def test_sdk(self):
        async def check(streams):
            async with ClientSession(streams[0], streams[1]) as session:
                await session.initialize()
                result = await session.list_tools()
                self.assertIn("read_file", [tool.name for tool in result.tools])
                files = await session.call_tool("list_files", {})
                self.assertFalse(files.isError)
                self.assertEqual(files.structuredContent["entries"], ["readme.md"])

        async def run():
            token = self.host.issue()["token"]
            async with (
                httpx.AsyncClient(
                    headers={"Authorization": "Bearer " + token}, trust_env=False
                ) as client,
                streamable_http_client(
                    self.host.endpoint, http_client=client
                ) as streams,
            ):
                await check(streams)
            params = StdioServerParameters(
                command=str(integration.BIN),
                args=["--home", str(self.host.home), "stdio"],
                env={"AMCP_TOKEN": token},
            )
            async with stdio_client(params) as streams:
                await check(streams)

        asyncio.run(run())

    @unittest.skipUnless(shutil.which("chromium"), "requires a system Chromium binary")
    def test_browser_job(self):
        h = self.host
        ui = UiHost(h)
        self.addCleanup(ui.close)
        h.stop()
        script = (
            Path(__file__).resolve().parents[1] / "sdk/examples/browser_snapshot.py"
        )
        args = [
            "-I",
            str(script),
            ui.base,
            "--chromium",
            shutil.which("chromium"),
            "--width",
            "390",
        ]
        (h.home / "jobs.toml").write_text(
            f'[preview]\nprogram={json.dumps(sys.executable)}\ntool="browser_snapshot"\nargs={json.dumps(args)}\nseconds=30\n'
        )
        h.start()
        token = h.issue("--write")["token"]
        policy = h.owner()["policy"]
        policy["rules"]["browser_snapshot"] = "ask"
        h.owner("policy", **policy)
        req = h.call(token, "browser_snapshot", name="preview")["structuredContent"][
            "id"
        ]
        h.owner("approve", id=req)
        result = h.call(token, "approval_resume", id=req)["structuredContent"]
        self.assertTrue(result["ok"], result)
        page = json.loads(result["stdout"])
        self.assertIn("AnywhereMCP", page["title"])
        self.assertFalse(page["horizontal_overflow"])
        self.assertNotIn(h.admin, page["snapshot"])

    def test_channel_switches(self):
        h = self.host
        h.stop()
        h.start(h.wa_settings())
        ui = UiHost(h)
        self.addCleanup(ui.close)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                executable_path=shutil.which("chromium"), headless=True
            )
            tab = browser.new_page(viewport={"width": 1280, "height": 860})
            tab.set_default_timeout(5000)
            tab.on("dialog", lambda dialog: dialog.accept())
            tab.goto(ui.base)
            tab.get_by_label("Owner key").fill(h.admin)
            tab.get_by_role("button", name="Open dashboard").click()
            tab.get_by_role("button", name="Approvals", exact=True).click()
            tab.get_by_role("button", name="Channels", exact=True).click()
            switch = tab.get_by_role("switch", name="WhatsApp")
            expect(switch).to_have_attribute("aria-checked", "false")
            switch.click()
            expect(switch).to_have_attribute("aria-checked", "true")
            expect(tab.get_by_role("button", name="Send test notification")).to_be_visible()
            self.assertTrue(json.loads(h.cli("channels"))["whatsapp"]["enabled"])
            h.cli("channels", "whatsapp", "off")
            tab.get_by_role("button", name="Refresh").click()
            expect(switch).to_have_attribute("aria-checked", "false")
            expect(tab.get_by_text("Enabled for new requests")).to_have_count(0)
            tab.get_by_text("Set up Telegram").click()
            expect(tab.get_by_text("AMCP_TELEGRAM_TOKEN", exact=False)).to_be_visible()
            tab.get_by_label("Bot token", exact=False).fill("123456:console-token")
            tab.get_by_label("Owner user ID", exact=False).fill("42")
            tab.get_by_role("button", name="Save Telegram").click()
            expect(tab.get_by_role("status")).to_contain_text(
                "Saved to private service.env"
            )
            self.assertIn(
                "AMCP_TELEGRAM_TOKEN", (h.home / "service.env").read_text()
            )
            self.assertNotIn("console-token", json.dumps(h.owner()))
            tab.get_by_text("Set up Telegram").click()
            out = os.getenv("AMCP_SHOTS")
            if out:
                tab.screenshot(path=str(Path(out) / "channels.png"))
            tab.set_viewport_size({"width": 390, "height": 844})
            tab.get_by_text("Set up WhatsApp").click()
            self.assertTrue(
                tab.evaluate("document.documentElement.scrollWidth<=innerWidth")
            )
            if out:
                tab.screenshot(
                    path=str(Path(out) / "channels-mobile.png"), full_page=True
                )
            browser.close()

    def test_dashboard(self):
        h = self.host
        ui = UiHost(h)
        self.addCleanup(ui.close)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                executable_path=shutil.which("chromium"), headless=True
            )
            tab = browser.new_page(viewport={"width": 1360, "height": 910})
            errors = []
            tab.on("pageerror", lambda ex: errors.append(str(ex)))
            tab.on("dialog", lambda dialog: dialog.accept())
            tab.set_default_timeout(4500)
            tab.goto(ui.base)

            def click(name):
                tab.get_by_role("button", name=name, exact=True).click()

            tab.get_by_label("Owner key").fill(h.admin)
            click("Open dashboard")
            expect(tab.get_by_text("Start here", exact=True)).to_be_visible()
            click("Open the guide")
            expect(tab.get_by_role("heading", name="Help and guide")).to_be_visible()
            expect(tab.get_by_text("Words you may see", exact=True)).to_be_visible()
            click("Close help")
            expect(tab.get_by_role("heading", name="Help and guide")).to_be_hidden()
            click("Policies")
            tab.get_by_label("Lifetime").select_option(label="No lease · until revoked")
            tab.get_by_label("Approval in minutes").fill("8")
            click("Save policy")
            expect(tab.get_by_role("status")).to_contain_text("Policy saved")
            self.assertTrue(h.owner()["policy"]["no_lease"])
            click("Connections")
            click("Add connection")
            expect(tab.get_by_label("Lifetime")).to_have_value("true")
            tab.get_by_label("Agent name").fill("Test reader")
            click("Create token")
            expect(tab.get_by_text("Copy this token now")).to_be_visible()
            expect(tab.get_by_text("MCP address", exact=True)).to_be_visible()
            expect(tab.locator(".drawer .endpoint code").first).to_contain_text("/mcp")
            token = tab.locator(".drawer .endpoint code").last.inner_text()
            click("Test connection")
            expect(tab.locator(".drawer .test-result")).to_contain_text("Token is valid")
            self.assertIsNone(h.owner()["agents"][0]["expires"])
            click("Done")
            click("Add connection")
            tab.get_by_label("Agent name").fill("Timed reader")
            tab.get_by_label("Lifetime").select_option(label="Timed lease")
            tab.get_by_label("Lease in minutes").fill("20")
            click("Create token")
            click("Done")
            self.assertIsNotNone(h.owner()["agents"][0]["expires"])
            req = h.call(token, "read_file", path="readme.md")["structuredContent"][
                "id"
            ]
            click("Overview")
            click("Refresh")
            expect(tab.get_by_text("read_file", exact=True).first).to_be_visible()
            expect(tab.locator(".vitals .vital-label").first).to_contain_text("MCP endpoint")
            expect(tab.locator(".request.expanded .req-context")).to_be_visible()
            out = os.getenv("AMCP_SHOTS")
            if out:
                tab.screenshot(path=str(Path(out) / "overview.png"), full_page=True)
            click("Review request")
            click("Approve once")
            expect(
                tab.get_by_text("Approved · Waiting for the agent to resume")
            ).to_be_visible()
            self.assertEqual(
                h.call(token, "approval_resume", id=req)["structuredContent"][
                    "content"
                ],
                "Only for tests",
            )
            click("Toggle theme")
            tab.set_viewport_size({"width": 390, "height": 844})
            for page in (
                "Overview",
                "Connections",
                "Policies",
                "Memory",
                "Activity",
                "Workflows",
                "Chat",
            ):
                click(page)
                self.assertTrue(
                    tab.evaluate("document.documentElement.scrollWidth<=innerWidth"),
                    page,
                )
                if out and page == "Policies":
                    tab.screenshot(path=str(Path(out) / "mobile.png"))
            tab.set_viewport_size({"width": 1360, "height": 910})
            click("Settings")
            tab.get_by_role("button", name="Bahasa Indonesia", exact=True).click()
            expect(tab.get_by_role("button", name="Ringkasan", exact=True)).to_be_visible()
            expect(tab.get_by_role("heading", name="Pengaturan")).to_be_visible()
            tab.get_by_role("button", name="English", exact=True).click()
            expect(tab.get_by_role("button", name="Overview", exact=True)).to_be_visible()
            click("Connections")
            tab.get_by_role("button", name="Revoke").last.click()
            expect(tab.get_by_role("status")).to_contain_text("Token revoked")
            click("Sign out")
            expect(tab.get_by_label("Owner key")).to_be_empty()
            self.assertFalse(errors, errors)
            browser.close()


if __name__ == "__main__":
    unittest.main()
