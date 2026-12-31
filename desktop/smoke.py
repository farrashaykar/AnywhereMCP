"""Headless smoke check for the desktop binary: load a disposable state dir.

Uses the binary's --desktop-check mode so CI can validate config and owner-key
loading on Windows, macOS and Linux without opening a window.
"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile

binary = pathlib.Path(sys.argv[1]).resolve()
if not binary.is_file():
    raise SystemExit(f"desktop binary missing: {binary}")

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
    if os.name != "nt":
        os.chmod(state, 0o700)
        os.chmod(state / "config.toml", 0o600)
        os.chmod(state / "admin.key", 0o600)
    env = {**os.environ, "AMCP_HOME": str(state)}

    def check():
        return subprocess.run(
            [str(binary), "--desktop-check"],
            capture_output=True,
            text=True,
            env=env,
            timeout=30,
        )

    valid = check()
    assert valid.returncode == 0, valid.stderr or valid.stdout
    report = json.loads(valid.stdout)
    assert report["ready"] is True, report
    assert report["admin_port"] == 18932 and report["mcp_port"] == 18931, report
    assert pathlib.Path(report["home"]) == state, report
    assert "a" * 64 not in valid.stdout, valid.stdout
    assert "admin_key" not in valid.stdout, valid.stdout

    (state / "admin.key").write_text("not-a-valid-key")
    invalid = check()
    assert invalid.returncode != 0, invalid.stdout
    report = json.loads(invalid.stdout)
    assert report["ready"] is False, report
    assert "admin.key" in (report.get("error") or ""), report

    if os.name != "nt":
        (state / "config.toml").chmod(0o644)
        loose_config = check()
        assert loose_config.returncode != 0, loose_config.stdout
        report = json.loads(loose_config.stdout)
        assert report["ready"] is False, report
        assert "permissions" in (report.get("error") or ""), report
        (state / "config.toml").chmod(0o600)

        (state / "admin.key").write_text("a" * 64)
        os.chmod(state / "admin.key", 0o644)
        loose = check()
        assert loose.returncode != 0, loose.stdout
        report = json.loads(loose.stdout)
        assert report["ready"] is False, report
        assert "permissions" in (report.get("error") or ""), report
        os.chmod(state / "admin.key", 0o600)
        outside = root / "outside.key"
        outside.write_text("b" * 64)
        os.chmod(outside, 0o600)
        (state / "admin.key").unlink()
        (state / "admin.key").symlink_to(outside)
        linked = check()
        assert linked.returncode != 0, linked.stdout
        report = json.loads(linked.stdout)
        assert report["ready"] is False, report
        assert "regular file" in (report.get("error") or ""), report

    (state / "admin.key").unlink()
    missing = check()
    assert missing.returncode != 0, missing.stdout
    report = json.loads(missing.stdout)
    assert report["ready"] is False, report
    assert "admin.key" in (report.get("error") or ""), report

print("desktop smoke passed")
