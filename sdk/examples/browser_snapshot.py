"""Check a fixed local preview in an ephemeral Chromium context.

Invoke from a trusted, absolute path with python -I. The operator sets the URL
and viewport in jobs.toml. Use a disposable preview containing no credentials.
"""

import argparse
import json
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright


def interact(page, recipe):
    steps = json.loads(recipe.read_text(encoding="utf-8"))
    if not isinstance(steps, list) or len(steps) > 20:
        raise ValueError("Use a list of at most 20 interactions")
    for step in steps:
        if "click" in step:
            page.get_by_role("button", name=step["click"], exact=True).click()
        elif "fill" in step:
            page.get_by_label(step["fill"], exact=True).fill(step["value"])
        elif "expect" in step:
            page.get_by_text(step["expect"], exact=True).wait_for(state="visible")
        else:
            raise ValueError("Expected click, fill or expect")


def snapshot(url, executable, width, recipe=None, headed=False, artifacts=None):
    target = urlsplit(url)
    if (
        target.scheme != "http"
        or target.hostname != "127.0.0.1"
        or target.port is None
        or target.username
        or target.password
    ):
        raise ValueError("Expected an HTTP loopback preview with an explicit port")
    origin = f"http://127.0.0.1:{target.port}"
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=executable, headless=not headed
        )
        context = browser.new_context(
            viewport={"width": width, "height": 900},
            accept_downloads=False,
            service_workers="block",
        )
        context.route(
            "**/*",
            lambda route: (
                route.continue_()
                if route.request.url.startswith(origin + "/")
                and route.request.method in ("GET", "HEAD")
                else route.abort()
            ),
        )
        context.route_web_socket("**/*", lambda socket: socket.close())
        page = context.new_page()
        page.set_default_timeout(2500)
        response = page.goto(url, wait_until="load", timeout=10000)
        if recipe:
            interact(page, recipe)
        result = {
            "status": response.status if response else None,
            "title": page.title()[:256],
            "width": width,
            "horizontal_overflow": page.evaluate(
                "document.documentElement.scrollWidth > innerWidth"
            ),
            "snapshot": page.locator("body").aria_snapshot(timeout=3000)[:4096],
        }
        if artifacts:
            # Keep images local. Return only a generated filename to the caller.
            import tempfile

            with tempfile.NamedTemporaryFile(
                dir=artifacts, suffix=".png", prefix="preview-", delete=False
            ) as output:
                output.write(page.screenshot())
                result["artifact"] = Path(output.name).name
        browser.close()
        return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("--chromium", required=True)
    parser.add_argument("--width", type=int, default=1280, choices=(390, 768, 1280))
    parser.add_argument("--recipe", type=Path)
    parser.add_argument("--headed", action="store_true")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    for path in (args.recipe, args.artifacts):
        if path and (
            not path.is_absolute()
            or path.resolve().is_relative_to(Path.cwd().resolve())
        ):
            parser.error("Keep recipes and artifacts outside the workspace")
    print(
        json.dumps(
            snapshot(
                args.url,
                args.chromium,
                args.width,
                args.recipe,
                args.headed,
                args.artifacts,
            )
        )
    )
