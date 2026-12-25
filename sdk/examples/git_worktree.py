"""Create a new review branch and linked worktree in an operator-chosen location."""

import argparse
import json
import re
import subprocess
from pathlib import Path


def create(destination, branch):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]{0,40}", branch):
        raise ValueError("Use a short branch suffix")
    root = Path.cwd().resolve()
    outside = destination.resolve(strict=True)
    if (
        not destination.is_absolute()
        or outside.is_relative_to(root)
        or not (root / ".git").is_dir()
    ):
        raise ValueError("Choose a trusted checkout and an external parent directory")
    name = "review/" + branch
    folder = outside / branch
    if folder.exists() or folder.is_symlink():
        raise ValueError("Choose an unused worktree name")
    git = [
        "git",
        "--no-optional-locks",
        "-c",
        "core.hooksPath=",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "submodule.recurse=false",
    ]

    def output(*args):
        return subprocess.check_output([*git, *args], text=True, timeout=20).strip()

    revision = output("rev-parse", "--verify", "HEAD^{commit}")
    output("worktree", "add", "--quiet", "-b", name, str(folder), revision)
    return {"branch": name, "base": revision, "directory": branch}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("parent", type=Path)
    parser.add_argument("branch")
    args = parser.parse_args()
    print(json.dumps(create(args.parent, args.branch)))
