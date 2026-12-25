"""Bundle a release build and its license texts for offline installation."""

import gzip
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def licenses(source, destination):
    texts = [
        p
        for p in source.iterdir()
        if p.is_file()
        and p.name.lower().startswith(
            ("license", "licence", "copying", "copyright", "unlicense", "notice")
        )
    ]
    if not texts:
        raise ValueError(f"Missing license files in {source.name}")
    destination.mkdir(parents=True)
    for path in texts:
        shutil.copyfile(path, destination / path.name)


def build(output):
    if sys.platform != "linux" or platform.machine() != "x86_64":
        raise SystemExit("Build on x86-64 Linux")
    os.chdir(ROOT)
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--filter-platform",
                "x86_64-unknown-linux-gnu",
            ]
        )
    )
    binary = Path(metadata["target_directory"]) / "release" / "anywheremcp"
    if (
        subprocess.check_output([binary, "--version"], text=True).strip()
        != f"anywheremcp {version}"
    ):
        raise SystemExit("Build the matching release before packaging")
    stem = f"AnywhereMCP-{version}-linux-x86_64"
    output.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as directory:
        bundle = Path(directory) / stem
        bundle.mkdir()
        for file in (
            "LICENSE",
            "README.md",
            "SECURITY.md",
            "BRANDING.md",
            "CONTRIBUTING.md",
            "SPONSORS.md",
            "packaging/install.sh",
            "packaging/anywheremcp.service",
            "packaging/supervisor.conf",
            binary,
        ):
            shutil.copy(file, bundle)
        (bundle / "VERSION").write_text(version + "\n")
        shutil.copytree("docs", bundle / "docs")
        (bundle / "sdk").mkdir()
        shutil.copy("sdk/README.md", bundle / "sdk")
        shutil.copy("sdk/LICENSE", bundle / "sdk")
        shutil.copytree(
            "sdk/examples",
            bundle / "sdk/examples",
            ignore=shutil.ignore_patterns("__pycache__"),
        )
        for pkg in metadata["packages"]:
            if pkg["source"]:
                licenses(
                    Path(pkg["manifest_path"]).parent,
                    bundle / "LICENSES" / (pkg["name"] + "-" + pkg["version"]),
                )
        for package in (
            "@lucide/svelte",
            "@fontsource-variable/geist",
            "svelte",
            "esm-env",
            "devalue",
        ):
            licenses(
                Path("web/node_modules") / package,
                bundle / "LICENSES" / package.replace("/", "-"),
            )
        files = sorted(p for p in bundle.rglob("*") if p.is_file())
        with (bundle / "SHA256SUMS").open("w") as sums:
            for p in files:
                sums.write(
                    hashlib.sha256(p.read_bytes()).hexdigest()
                    + "  "
                    + str(p.relative_to(bundle))
                    + "\n"
                )

        def normalize(entry):
            entry.uid = entry.gid = 0
            entry.uname = entry.gname = ""
            entry.mtime = 0
            entry.mode = (
                0o755
                if entry.isdir() or entry.name.endswith(("/anywheremcp", "/install.sh"))
                else 0o644
            )
            return entry

        with (
            (output / (stem + ".tar.gz")).open("wb") as out,
            gzip.GzipFile(filename="", mode="wb", fileobj=out, mtime=0) as compressed,
            tarfile.open(fileobj=compressed, mode="w") as tar,
        ):
            tar.add(bundle, arcname=stem, filter=normalize)


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve())
