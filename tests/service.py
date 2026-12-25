"""Exercise a user installation in a private HOME with supervisord available."""

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def check(bundle):
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        workspace = home / "checkout"
        workspace.mkdir()
        env = {k: v for k, v in os.environ.items() if not k.startswith("AMCP_")}
        env["HOME"] = tmp
        exe = home / ".local/bin/anywheremcp"
        subprocess.run(
            [bundle / "install.sh"], env=env, check=True, stdout=subprocess.DEVNULL
        )
        subprocess.run([exe, "init", workspace], env=env, check=True)

        def cli(*args):
            return json.loads(
                subprocess.check_output(
                    [exe, *args], env=env, stderr=subprocess.DEVNULL
                )
            )

        for repeat in [False, True]:
            with subprocess.Popen(
                ["supervisord", "-n", "-c", bundle / "supervisor.conf"],
                env=env,
                stdout=subprocess.DEVNULL,
            ) as proc:
                try:
                    for _ in range(60):
                        try:
                            state = cli("status")
                            break
                        except subprocess.CalledProcessError:
                            time.sleep(0.1)
                    else:
                        raise RuntimeError("Service did not start")
                    assert state["locked"] == repeat
                    if not repeat:
                        cli("kill-switch")
                    else:
                        cli("unlock")
                        assert cli("status")["paused"]
                finally:
                    proc.terminate()
                    proc.wait(timeout=12)
        print("Service start, stop, lock persistence and restart verified")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve())
