"""Open the desktop window and confirm the app stays alive.

On Linux run with xvfb-run (and a session bus when available); uses xwininfo
from x11-utils. On Windows uses EnumWindows through ctypes. On macOS compiles
a tiny CoreGraphics window probe with swiftc. Does not spawn a gateway: the
AMCP_DESKTOP_BIN override points at a missing path so discovery stops early.
"""

import ctypes
import os
import pathlib
import subprocess
import sys
import tempfile
import time

binary = pathlib.Path(sys.argv[1]).resolve()
if not binary.is_file():
    raise SystemExit(f"desktop binary missing: {binary}")

SWIFT_PROBE = """
import CoreGraphics
import Foundation
let target = CommandLine.arguments[1].lowercased()
let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
if let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] {
    for window in windows {
        if let owner = window[kCGWindowOwnerName as String] as? String,
           owner.lowercased().contains(target) {
            exit(0)
        }
    }
}
exit(1)
"""


def compile_macos_probe(root: pathlib.Path) -> pathlib.Path:
    source = root / "window_probe.swift"
    output = root / "window_probe"
    source.write_text(SWIFT_PROBE)
    built = subprocess.run(
        ["swiftc", str(source), "-o", str(output)],
        capture_output=True,
        text=True,
        timeout=60,
    )
    if built.returncode != 0:
        raise SystemExit(f"failed to compile macOS window probe: {built.stderr}")
    return output


def find_window(probe=None) -> bool:
    if os.name == "nt":
        user32 = ctypes.windll.user32
        found = []

        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def visit(hwnd, _lparam):
            if user32.IsWindowVisible(hwnd):
                length = user32.GetWindowTextLengthW(hwnd)
                if length:
                    title = ctypes.create_unicode_buffer(length + 1)
                    user32.GetWindowTextW(hwnd, title, length + 1)
                    if "AnywhereMCP" in title.value:
                        found.append(title.value)
                        return False
            return True

        user32.EnumWindows(visit, 0)
        return bool(found)
    if sys.platform == "darwin":
        found = subprocess.run(
            [str(probe), "AnywhereMCP"],
            capture_output=True,
            text=True,
            timeout=5,
        )
        return found.returncode == 0
    info = subprocess.run(
        ["xwininfo", "-root", "-tree"],
        capture_output=True,
        text=True,
        timeout=5,
    )
    return "AnywhereMCP" in info.stdout


with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)
    workspace = root / "workspace"
    state = root / "state"
    workspace.mkdir()
    state.mkdir()
    probe = compile_macos_probe(root) if sys.platform == "darwin" else None
    (state / "config.toml").write_text(
        f'workspace = "{workspace.as_posix()}"\nadmin_port = 18932\nmcp_port = 18931\n'
    )
    (state / "admin.key").write_text("a" * 64)
    if os.name != "nt":
        os.chmod(state, 0o700)
        os.chmod(state / "config.toml", 0o600)
        os.chmod(state / "admin.key", 0o600)
    env = {
        **os.environ,
        "AMCP_HOME": str(state),
        "AMCP_DESKTOP_BIN": str(root / "no-gateway-binary"),
        "WEBKIT_DISABLE_COMPOSITING_MODE": "1",
        "WEBKIT_DISABLE_DMABUF_RENDERER": "1",
    }
    started = time.monotonic()
    proc = subprocess.Popen(
        [str(binary)],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            code = proc.poll()
            if code is not None:
                out = proc.stdout.read() if proc.stdout else ""
                raise SystemExit(f"desktop exited early with {code}: {out[-2000:]}")
            if find_window(probe):
                elapsed = time.monotonic() - started
                rss_kib = None
                try:
                    status = pathlib.Path(f"/proc/{proc.pid}/status").read_text()
                    for line in status.splitlines():
                        if line.startswith("VmRSS:"):
                            rss_kib = int(line.split()[1])
                            break
                except OSError:
                    pass
                suffix = f", idle RSS {rss_kib} KiB" if rss_kib is not None else ""
                print(f"Desktop window opened in {elapsed:.2f}s{suffix}")
                break
            time.sleep(0.4)
        else:
            raise SystemExit("no AnywhereMCP window appeared")
        time.sleep(1)
        assert proc.poll() is None, "desktop exited after opening its window"
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
