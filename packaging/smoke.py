"""CI helper: stage and tamper release-layout checksums for installer smoke."""

import hashlib
import pathlib
import sys
import tomllib


def assets(directory):
    return [
        p
        for p in sorted(directory.iterdir())
        if p.name.startswith("AnywhereMCP-")
        and "SHA256SUMS" not in p.name
        and p.suffix not in (".sh", ".ps1")
    ]


mode, directory = sys.argv[1], pathlib.Path(sys.argv[2])
if mode == "sums":
    version = tomllib.load(open("Cargo.toml", "rb"))["package"]["version"]
    lines = [
        hashlib.sha256(p.read_bytes()).hexdigest() + "  " + p.name
        for p in assets(directory)
    ]
    (directory / f"AnywhereMCP-{version}-SHA256SUMS.txt").write_text(
        "\n".join(lines) + "\n", newline="\n"
    )
elif mode == "tamper":
    name = assets(directory)[0].name
    for p in directory.iterdir():
        if p.name.endswith("SHA256SUMS.txt"):
            p.write_text("0" * 64 + "  " + name + "\n")
elif mode == "missing":
    for p in directory.iterdir():
        if p.name.endswith("SHA256SUMS.txt"):
            p.write_text("0" * 64 + "  AnywhereMCP-0.0.0-unrelated\n")
else:
    raise SystemExit(f"Unknown mode {mode}")
