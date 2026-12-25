"""Run with AMCP_PREVIOUS_BIN pointing to the previous, trusted executable."""

import os
import unittest
from pathlib import Path

import integration


class Upgrade(unittest.TestCase):
    def test_old_state(self):
        old = Path(os.environ["AMCP_PREVIOUS_BIN"]).resolve()
        new = integration.BIN
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        try:
            integration.BIN = old
            h.setUp()
            h.owner("note", body="Existing shared note")
            token = h.issue("--no-lease", "--tool", "read_file")["token"]
            rid = h.call(token, "read_file", path="readme.md")["structuredContent"][
                "id"
            ]
            h.owner("approve", id=rid)
            h.stop()
        finally:
            integration.BIN = new
        h.start()
        self.assertEqual(h.owner()["version"], "1.0.0")
        self.assertEqual(
            h.owner("search", query="Existing")["items"][0]["text"],
            "Existing shared note",
        )
        self.assertEqual(
            h.call(token, "approval_resume", id=rid)["structuredContent"]["status"],
            "expired",
        )
        self.assertEqual(h.owner("note", body="Added note")["saved"], 2)
        self.assertEqual(h.owner("ai")["total"], 2)
        self.assertEqual(h.owner()["policy"]["rules"]["desktop"], "deny")
        self.assertTrue(h.call(token, "list_files")["isError"])
        self.assertFalse(h.owner()["channels"]["webhook"]["enabled"])


if __name__ == "__main__":
    unittest.main()
