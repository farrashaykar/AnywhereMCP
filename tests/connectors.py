import json
import sqlite3
import subprocess
import sys
import unittest
from pathlib import Path

import integration


class Adapters(unittest.TestCase):
    def setUp(self):
        self.h = h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        h.stop()

    def register(self, script, *args):
        h = self.h
        example = (
            Path(__file__).resolve().parents[1] / "sdk/examples" / (script + ".py")
        )
        argv = ["-I", str(example), *map(str, args)]
        (h.home / "jobs.toml").write_text(
            f'[adapter]\nprogram={json.dumps(sys.executable)}\ntool="connector_call"\nargs={json.dumps(argv)}\nseconds=30\n'
        )
        h.start()
        p = h.owner()["policy"]
        p["rules"]["connector_call"] = "ask"
        h.owner("policy", **p)
        token = h.issue("--write", "--job", "adapter")["token"]

        def run():
            rid = h.call(token, "connector_call", name="adapter")["structuredContent"][
                "id"
            ]
            h.owner("approve", id=rid)
            return h.call(token, "approval_resume", id=rid)["structuredContent"]

        return run

    def test_upstream_session(self):
        h = self.h
        upstream = integration.Gateway()
        self.addCleanup(upstream.doCleanups)
        upstream.setUp()
        token = upstream.issue("--tool", "list_files")["token"]
        key = h.home / "upstream.key"
        key.write_text(token)
        run = self.register(
            "mcp_bridge", upstream.endpoint, "--token-file", key, "--tool", "list_files"
        )
        result = run()
        self.assertTrue(result["ok"], result)
        self.assertEqual(json.loads(result["stdout"])["entries"], ["readme.md"])
        self.assertNotIn(token, json.dumps(h.owner()))

    def test_database_view(self):
        db = self.h.home / "report.db"
        with sqlite3.connect(db) as conn:
            conn.executescript(
                "CREATE TABLE private(title,hidden); INSERT INTO private VALUES('test','unshared'); CREATE VIEW summary AS SELECT title FROM private;"
            )
        result = self.register("sqlite_report", db, "summary")()
        self.assertEqual(json.loads(result["stdout"])["rows"], [{"title": "test"}])
        self.assertNotIn("unshared", result["stdout"])

    def test_git_review_branch(self):
        h = self.h
        for command in [
            ["init", "--quiet"],
            ["add", "readme.md"],
            [
                "-c",
                "user.name=Example",
                "-c",
                "user.email=example@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "Sample",
            ],
        ]:
            subprocess.run(["git", *command], cwd=h.workspace, check=True)
        parent = h.root / "reviews"
        parent.mkdir()
        run = self.register("git_worktree", parent, "draft")
        result = run()
        self.assertEqual(json.loads(result["stdout"])["branch"], "review/draft")
        path = parent / "draft" / "readme.md"
        path.write_text("worktree only")
        self.assertEqual((h.workspace / "readme.md").read_text(), "Only for tests")
        self.assertFalse(run()["ok"])
        self.assertEqual(path.read_text(), "worktree only")


if __name__ == "__main__":
    unittest.main()
