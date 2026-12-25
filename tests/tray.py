"""Run with xvfb-run. Act as the XEmbed tray selection owner on a fresh display."""

import os
import select
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from Xlib import X, display
from Xlib.ext import xtest


def main():
    d = display.Display()
    root = d.screen().root
    manager = root.create_window(0, 0, 64, 64, 0, X.CopyFromParent)
    selection = d.intern_atom("_NET_SYSTEM_TRAY_S0")
    if d.get_selection_owner(selection):
        raise SystemExit("Use a fresh Xvfb display")
    manager.map()
    manager.set_selection_owner(selection, X.CurrentTime)
    opcode = d.intern_atom("_NET_SYSTEM_TRAY_OPCODE")
    with tempfile.TemporaryDirectory() as tmp:
        Path(tmp, "config.toml").write_text("admin_port=8932")
        script = Path(__file__).resolve().parents[1] / "sdk/examples/tray.py"
        with subprocess.Popen(
            [sys.executable, "-I", script],
            env={**os.environ, "AMCP_HOME": tmp},
        ) as proc:
            try:
                deadline = time.monotonic() + 8
                while time.monotonic() < deadline and proc.poll() is None:
                    if d.pending_events() or select.select([d], [], [], 0.2)[0]:
                        event = d.next_event()
                        if (
                            event.type == X.ClientMessage
                            and event.client_type == opcode
                        ):
                            assert event.data[1][1] == 0
                            window = d.create_resource_object(
                                "window", event.data[1][2]
                            )
                            window.reparent(manager, 0, 0)
                            window.map()
                            d.sync()
                            assert window.query_tree().parent.id == manager.id
                            for _ in range(40):
                                data = window.get_image(
                                    0, 0, 32, 32, X.ZPixmap, 0xFFFFFFFF
                                ).data
                                if len(set(data)) > 5:
                                    break
                                time.sleep(0.05)
                            assert len(set(data)) > 5
                            xtest.fake_input(d, X.MotionNotify, x=15, y=15)
                            xtest.fake_input(d, X.ButtonPress, 3)
                            xtest.fake_input(d, X.ButtonRelease, 3)
                            d.sync()
                            assert proc.wait(timeout=3) == 0
                            print("Tray docked, painted and closed")
                            return
                raise RuntimeError("No XEmbed request")
            finally:
                proc.terminate()


if __name__ == "__main__":
    main()
