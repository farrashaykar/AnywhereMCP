"""Single application on a dedicated X server. Never attach to the host screen."""

import base64
import json
import os
import secrets
import select
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

from Xlib import XK, X, display
from Xlib.ext import xtest


def png(pixels, width, height):
    """Pack the Xvfb BGRX framebuffer into unfiltered, true-color PNG rows."""
    if len(pixels) != width * height * 4:
        raise ValueError("Unexpected Xvfb pixel format")

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data))
        )

    rgb = bytearray(width * height * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = pixels[2::4], pixels[1::4], pixels[0::4]
    stride = width * 3
    rows = b"".join(b"\0" + rgb[i : i + stride] for i in range(0, len(rgb), stride))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows, 3))
        + chunk(b"IEND", b"")
    )


def authority(path, cookie, number=b""):
    # Xvfb reads the cookie first. Set FamilyLocal and the assigned display
    # number for Xlib once -displayfd signals that the listener is ready.
    def field(data):
        return struct.pack(">H", len(data)) + data

    path.write_bytes(
        b"\x01\x00"
        + field(socket.gethostname().encode())
        + field(number)
        + field(b"MIT-MAGIC-COOKIE-1")
        + field(cookie)
    )


def run(home):
    auth = home / "auth"
    cookie = secrets.token_bytes(16)
    authority(auth, cookie)
    os.environ.update(HOME=str(home), XAUTHORITY=str(auth))
    reader, writer = os.pipe()
    server = subprocess.Popen(
        [
            "Xvfb",
            "-displayfd",
            str(writer),
            "-auth",
            str(auth),
            "-nolisten",
            "tcp",
            "-screen",
            "0",
            "960x600x24",
            "-noreset",
        ],
        pass_fds=(writer,),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
    )
    os.close(writer)
    app = None
    try:
        if not select.select([reader], [], [], 5)[0]:
            raise RuntimeError("X server timed out")
        number = os.read(reader, 16).strip()
        if not number.isdigit():
            raise RuntimeError("No display")
        os.environ["DISPLAY"] = ":" + number.decode()
        authority(auth, cookie, number)
        connection = display.Display()
        root = connection.screen().root
        app = subprocess.Popen(
            sys.argv[1:],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            cwd=home,
            start_new_session=True,
        )
        print('{"ready":true}', flush=True)
        # The daemon closes stdin on stop, exit or a protocol error.
        for line in sys.stdin:
            if app.poll() is not None:
                break
            command = json.loads(line)
            kind = command["action"]
            result = {"ok": True}
            if kind == "capture":
                raw = root.get_image(0, 0, 960, 600, X.ZPixmap, 0xFFFFFFFF)
                result["png"] = base64.b64encode(png(raw.data, 960, 600)).decode(
                    "ascii"
                )
            elif kind == "click":
                xtest.fake_input(
                    connection, X.MotionNotify, x=int(command["x"]), y=int(command["y"])
                )
                xtest.fake_input(connection, X.ButtonPress, 1)
                xtest.fake_input(connection, X.ButtonRelease, 1)
            elif kind == "key":
                code = connection.keysym_to_keycode(XK.string_to_keysym(command["key"]))
                xtest.fake_input(connection, X.KeyPress, code)
                xtest.fake_input(connection, X.KeyRelease, code)
            else:
                break
            connection.sync()
            print(json.dumps(result), flush=True)
    finally:
        if app is not None:
            try:
                os.killpg(app.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            app.wait()
        server.terminate()
        server.wait()
        os.close(reader)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="anywheremcp-") as tmp:
        run(Path(tmp))
