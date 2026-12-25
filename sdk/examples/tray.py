"""Linux XEmbed shortcut. Left-click opens the console, right-click exits."""

import os
import tomllib
import webbrowser
from contextlib import closing
from pathlib import Path

from Xlib import X, display, protocol


def draw(window, screen):
    size = window.get_geometry()

    def point(x, y):
        return (x * size.width // 32, y * size.height // 32)

    for y, color in [(21, "#b5cfbc"), (16, "#ff7733"), (11, "#f6f5e8")]:
        brush = window.create_gc(
            foreground=screen.default_colormap.alloc_named_color(color).pixel
        )
        polygon = [
            point(3, y),
            point(16, y - 7),
            point(29, y),
            point(29, y + 3),
            point(16, y + 10),
            point(3, y + 3),
        ]
        window.fill_poly(brush, X.Convex, X.CoordModeOrigin, polygon)
        brush.free()


def main():
    home = Path(os.getenv("AMCP_HOME", Path.home() / ".anywheremcp"))
    with (home / "config.toml").open("rb") as f:
        port = int(tomllib.load(f)["admin_port"])
    with closing(display.Display()) as d:
        screen = d.screen()
        selection = d.intern_atom(f"_NET_SYSTEM_TRAY_S{d.get_default_screen()}")
        manager = d.get_selection_owner(selection)
        if not manager:
            raise SystemExit("An XEmbed system tray is required")
        window = screen.root.create_window(
            0,
            0,
            32,
            32,
            0,
            X.CopyFromParent,
            background_pixel=screen.default_colormap.alloc_named_color("#182823").pixel,
            event_mask=X.ExposureMask | X.ButtonPressMask | X.StructureNotifyMask,
        )
        window.set_wm_name("AnywhereMCP")
        embed = d.intern_atom("_XEMBED_INFO")
        window.change_property(embed, embed, 32, [0, 1])
        manager.send_event(
            protocol.event.ClientMessage(
                window=manager,
                client_type=d.intern_atom("_NET_SYSTEM_TRAY_OPCODE"),
                data=(32, [X.CurrentTime, 0, window.id, 0, 0]),
            )
        )
        d.flush()
        while True:
            event = d.next_event()
            if event.type == X.Expose and event.count == 0:
                draw(window, screen)
                d.flush()
            elif event.type == X.ButtonPress:
                if event.detail == 3:
                    return
                if event.detail == 1:
                    webbrowser.open(f"http://127.0.0.1:{port}/")
            elif event.type == X.DestroyNotify:
                return


if __name__ == "__main__":
    main()
