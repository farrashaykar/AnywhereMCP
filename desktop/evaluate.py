"""Measure desktop window startup and idle memory under a Linux display.

Run under Xvfb. Uses only the Python standard library. Each trial starts the
desktop app with a disposable state directory and no gateway binary, waits for
the visible AnywhereMCP window, then samples RSS after an idle period.

  python desktop/evaluate.py BINARY --trials 3 --out report.json
"""

import argparse
import json
import math
import os
import pathlib
import platform
import signal
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone


def window_visible():
    info = subprocess.run(
        ["xwininfo", "-root", "-tree"],
        capture_output=True,
        text=True,
        timeout=5,
    )
    return "AnywhereMCP" in info.stdout


def process_table():
    rows = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            stat = pathlib.Path(f"/proc/{entry}/stat").read_text()
            rest = stat[stat.rfind(")") + 2 :].split()
            state = rest[0]
            ppid = int(rest[1])
            memory = pathlib.Path(f"/proc/{entry}/statm").read_text().split()
            rss = int(memory[1]) * os.sysconf("SC_PAGE_SIZE") // 1024
            rows[int(entry)] = {"ppid": ppid, "rss": rss, "state": state}
        except (OSError, ValueError, IndexError):
            continue
    return rows


def tree_memory(root):
    rows = process_table()
    children = {}
    for pid, info in rows.items():
        children.setdefault(info["ppid"], []).append(pid)
    total = 0
    count = 0
    stack = [root]
    while stack:
        pid = stack.pop()
        info = rows.get(pid)
        if not info:
            continue
        total += info["rss"]
        count += 1
        stack.extend(children.get(pid, []))
    main = rows.get(root, {}).get("rss", 0)
    return total, main, count


def nearest_rank(values, percentile):
    ordered = sorted(values)
    index = max(0, math.ceil(percentile / 100 * len(ordered)) - 1)
    return ordered[index]


def summary(values):
    return {
        "min": min(values),
        "p50": nearest_rank(values, 50),
        "p95": nearest_rank(values, 95),
        "p99": nearest_rank(values, 99),
        "max": max(values),
    }


def run_trial(binary, idle_seconds):
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        workspace = root / "workspace"
        state = root / "state"
        workspace.mkdir()
        state.mkdir()
        (state / "config.toml").write_text(
            f'workspace = "{workspace.as_posix()}"\nadmin_port = 18932\nmcp_port = 18931\n'
        )
        (state / "admin.key").write_text("a" * 64)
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
            start_new_session=True,
        )
        try:
            deadline = time.monotonic() + 25
            while time.monotonic() < deadline:
                code = proc.poll()
                if code is not None:
                    out = proc.stdout.read() if proc.stdout else ""
                    raise RuntimeError(f"desktop exited early with {code}: {out[-1000:]}")
                if window_visible():
                    startup_ms = (time.monotonic() - started) * 1000
                    break
                time.sleep(0.1)
            else:
                raise RuntimeError("no AnywhereMCP window appeared")
            time.sleep(idle_seconds)
            if proc.poll() is not None:
                raise RuntimeError("desktop exited during idle wait")
            tree_rss, main_rss, processes = tree_memory(proc.pid)
            time.sleep(0.2)
            if proc.poll() is not None:
                raise RuntimeError("desktop exited during memory sample")
            return {
                "startup_ms": round(startup_ms, 1),
                "idle_rss_kib": tree_rss,
                "main_rss_kib": main_rss,
                "processes": processes,
            }
        finally:
            try:
                os.killpg(proc.pid, signal.SIGTERM)
            except OSError:
                pass
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except OSError:
                    pass
                proc.wait(timeout=4)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--idle-seconds", type=float, default=3.0)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    if not sys.platform.startswith("linux"):
        raise SystemExit("desktop/evaluate.py runs on Linux with Xvfb")
    binary = pathlib.Path(args.binary).resolve()
    if not binary.is_file():
        raise SystemExit(f"desktop binary missing: {binary}")
    if not os.environ.get("DISPLAY"):
        raise SystemExit("Run under xvfb-run or set DISPLAY")
    trials = []
    for index in range(args.trials):
        result = run_trial(binary, args.idle_seconds)
        trials.append(result)
        print(
            f"trial {index + 1}/{args.trials}: startup {result['startup_ms']} ms, "
            f"idle tree RSS {result['idle_rss_kib']} KiB ({result['processes']} processes)"
        )
    report = {
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "commit": os.environ.get("GITHUB_SHA", "local"),
        "platform": platform.platform(),
        "idle_seconds": args.idle_seconds,
        "trials": trials,
        "summary": {
            "trials": len(trials),
            "startup_ms": summary([t["startup_ms"] for t in trials]),
            "idle_rss_kib": summary([t["idle_rss_kib"] for t in trials]),
            "main_rss_kib": summary([t["main_rss_kib"] for t in trials]),
        },
    }
    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
