import base64
import json
import os
import shutil
import sys
import time
import unittest
from pathlib import Path

import integration


def configure(h):
    h.stop()
    worker = Path(__file__).resolve().parents[1] / "sdk/examples/desktop.py"
    (h.home / "desktop.toml").write_text(f"""
python={json.dumps(os.environ.get("AMCP_DESKTOP_PYTHON", sys.executable))}
worker={json.dumps(str(worker))}
program={json.dumps(shutil.which("xmessage"))}
args=["-geometry","600x280+60+100","-buttons","Close:0","Virtual display"]
""")
    h.start()


class Desktop(unittest.TestCase):
    def test_takeover_and_screen(self):
        h = integration.Gateway()
        self.addCleanup(h.doCleanups)
        h.setUp()
        configure(h)

        def owner(action, **args):
            return h.owner("desktop", action=action, **args)

        info = owner("start")
        original = info["session"]
        self.assertFalse(info["shared"])
        time.sleep(0.25)
        image = base64.b64decode(owner("capture", session=original)["png"])
        self.assertEqual(image[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(int.from_bytes(image[16:20]), 960)
        session = owner("share", session=original)["session"]
        token = h.issue("--write", "--tool", "desktop")["token"]

        def agent(action, **args):
            return h.call(token, "desktop", action=action, session=session, **args)

        self.assertTrue(agent("capture")["isError"])
        p = h.owner()["policy"]
        p["rules"]["desktop"] = "allow"
        h.owner("policy", **p)
        owner("capture", session=session)
        self.assertFalse(agent("capture")["isError"])
        self.assertFalse(agent("click", x="900", y="18")["isError"])
        self.assertFalse(agent("key", key="Tab")["isError"])
        self.assertTrue(agent("click", x="960", y="0")["isError"])
        self.assertTrue(agent("key", key="Control_L")["isError"])
        time.sleep(5.1)
        self.assertTrue(agent("capture")["isError"])
        current = owner("status")["session"]
        owner("capture", session=current)
        session = owner("share", session=current)["session"]
        p["rules"]["desktop"] = "ask"
        h.owner("policy", **p)
        rid = agent("capture")["structuredContent"]["id"]
        h.owner("approve", id=rid)
        current = owner("take_over", session=session)["session"]
        self.assertTrue(h.call(token, "approval_resume", id=rid)["isError"])
        self.assertTrue(owner("click", x="900", y="20", session=current)["ok"])
        self.assertFalse(owner("stop")["active"])


if __name__ == "__main__":
    unittest.main()
