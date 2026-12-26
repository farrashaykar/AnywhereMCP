import json
import secrets
import sqlite3
import subprocess
import unittest

import integration


class Native(unittest.TestCase):
    def setUp(self):
        self.h = integration.Gateway()
        self.addCleanup(self.h.doCleanups)
        self.h.setUp()
        self.h.stop()
        self.db = self.h.root / "example.db"
        with sqlite3.connect(self.db) as db:
            db.executescript(
                "CREATE TABLE employees(name, private); INSERT INTO employees VALUES('Pat','hidden'); CREATE VIEW report AS SELECT name FROM employees"
            )
        self.spec = self.h.home / "jobs.toml"
        self.spec.write_text(f"""
[history]
tool="connector_call"
seconds=10
connector={{kind="git_log"}}
[summary]
tool="connector_call"
seconds=10
connector={{kind="sqlite", database={json.dumps(str(self.db))}, view="report"}}
[upstream]
tool="connector_call"
seconds=10
connector={{kind="github", repository="example/project"}}
""")
        self.env = {"AMCP_VAULT_KEY": secrets.token_hex(32)}
        self.h.start(self.env)
        p = self.h.owner()["policy"]
        p["rules"]["connector_call"] = "allow"
        self.h.owner("policy", **p)
        self.token = self.h.issue("--write", "--job", "summary")["token"]

    def test_scoped_reports(self):
        def read(**args):
            return self.h.call(self.token, "connector_call", name="summary", **args)

        self.assertTrue(read()["isError"])
        self.h.owner("connector", name="summary", action="enable")
        self.assertTrue(read(sql="SELECT * FROM employees")["isError"])
        self.assertEqual(
            read()["structuredContent"],
            {"ok": True, "columns": ["name"], "rows": [["Pat"]]},
        )
        self.h.owner("connector", name="summary", action="disable")
        self.assertTrue(read()["isError"])

    def test_history(self):
        for args in (
            ["init", "--quiet"],
            ["add", "readme.md"],
            [
                "-c",
                "user.name=Sample",
                "-c",
                "user.email=sample@example.org",
                "commit",
                "--quiet",
                "-m",
                "Test change",
            ],
        ):
            subprocess.run(["git", *args], cwd=self.h.workspace, check=True)
        self.h.owner("connector", name="history", action="enable")
        self.assertTrue(
            self.h.call(self.token, "connector_call", name="history")["isError"]
        )
        token = self.h.issue("--write", "--job", "history")["token"]
        self.assertIn(
            "Test change",
            self.h.call(token, "connector_call", name="history")["structuredContent"][
                "stdout"
            ],
        )

    def test_rotation_and_destination_change(self):
        def change(action, **args):
            self.h.owner("connector", name="upstream", action=action, **args)

        def state():
            return self.h.owner()["vault"]["entries"]["upstream"]

        for _ in range(2):
            token = secrets.token_hex(24)
            change("save", token=token)
            self.assertEqual(state(), {"enabled": False, "stored": True})
            change("enable")
            self.assertTrue(state()["enabled"])
            self.assertNotIn(token, json.dumps(self.h.owner()))
            for f in self.h.home.glob("gateway.db*"):
                self.assertNotIn(token.encode(), f.read_bytes())
        self.h.stop()
        self.spec.write_text(
            self.spec.read_text().replace("example/project", "another/project")
        )
        self.h.start(self.env)
        self.assertEqual(state(), {"enabled": False, "stored": False})
        change("forget")
        with sqlite3.connect(self.h.home / "gateway.db") as db:
            self.assertEqual(
                db.execute("SELECT count(*) FROM connectors").fetchone()[0], 0
            )


    def test_secret_file_feeds_startup(self):
        self.h.stop()
        value = "https://ntfy.example.org/private-topic"
        proc = subprocess.run(
            [
                integration.BIN,
                "--home",
                str(self.h.home),
                "secret",
                "set",
                "AMCP_NTFY_URL",
            ],
            input=value + "\n",
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertNotIn(value, proc.stdout)
        self.assertIn("AMCP_NTFY_URL=", (self.h.home / "service.env").read_text())
        self.h.start(self.env)
        self.assertTrue(self.h.owner()["channels"]["ntfy"]["configured"])


if __name__ == "__main__":
    unittest.main()
