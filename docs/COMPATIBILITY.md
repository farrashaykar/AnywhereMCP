# Compatibility

Two different claims are kept separate: **source-build compatibility** (CI
builds and runs the suite from a fresh checkout) and **binary packaging
support** (a shipped, verified executable). A CI matrix entry is a test target,
not a certification; check the linked run for a given revision.

## Source builds and tests (CI matrix)

| Target | Runner | What runs |
| --- | --- | --- |
| Linux x86-64 | ubuntu-latest | full suite incl. proxy, load, Chromium console/browser, Xvfb desktop/tray, installable, site |
| Linux ARM64 | ubuntu-24.04-arm (emulated) | full suite; the Xvfb browser journey can time out under runner load — rerun the job if it flakes |
| macOS Apple Silicon | macos-latest | build + core Python suites |
| macOS Intel | macos-15-intel | build + core Python suites |
| Windows | windows-latest | build + core Python suites; release exe uploaded as artifact |

The README Checks badge links the current workflow status, and
`docs/EVALUATION.md` records the measured run and its commit. Historical
reference: run 51841851277 (v1.0.0 tag source) passed all five targets.

## Binary packaging

| Platform | Package | Notes |
| --- | --- | --- |
| Linux x86-64 | offline tar.gz, glibc ≥ 2.39 | checksum manifest; install/rollback documented in `linux.md`; npm wrapper also available |
| Linux ARM64 | release binary from `v1.0.2` | `AnywhereMCP-1.0.2-linux-aarch64`; npm wrapper also available |
| macOS Apple Silicon | release binary from `v1.0.2` | `AnywhereMCP-1.0.2-macos-arm64`; npm wrapper also available |
| macOS Intel | release binary from `v1.0.2` | `AnywhereMCP-1.0.2-macos-x86_64`; npm wrapper also available |
| Windows x86-64 | release exe from `v1.0.2` | `AnywhereMCP-1.0.2-windows-x86_64.exe`; npm wrapper also available |

The `v1.0.2` release publishes binaries for all five targets with a single
`AnywhereMCP-1.0.2-SHA256SUMS.txt` manifest, and the npm wrapper
`anywheremcp@1.0.2` downloads and verifies the matching asset for the current
platform. The macOS Apple Silicon asset is cross-built on the Intel macOS
runner because GitHub-hosted arm64 runners can queue for a long time.

## Known platform limits

- **Docker jobs**: `src/container.rs` dials an absolute unix socket path on
  Unix and the Docker named pipe on Windows (`npipe:////./pipe/NAME`, default
  `//./pipe/docker_engine`). The job flags and `/bin/sh` entrypoint target
  Linux containers, so Windows needs a Docker daemon running Linux containers
  such as Docker Desktop in Linux container mode. The opt-in
  `tests/container_job.py` smoke test has not yet run against a Windows daemon
  in CI.
- **Process-tree termination**: Unix kills the job's process group; Windows
  spawns suspended, assigns the child to a Job Object, then resumes it, so
  timeout and emergency stop terminate the tree. A process that deliberately
  detaches into another group or job can still survive.
- **Virtual desktop / tray**: Linux + Xvfb / a desktop with a supported tray.
- **State directory permissions**: on Unix, `init` creates the state directory
  as 0700 and `config.toml` and `admin.key` as 0600; startup tightens the
  directory and those files plus `service.env` to 0700/0600. On Windows the
  operator must protect `%USERPROFILE%\.anywheremcp` with NTFS ACLs.
- **Live messaging**: Telegram verified against the real provider on
  2026-12-26 (run 51916222736); WhatsApp Business live delivery remains
  unverified (local replicas only).

## Reproducing compatibility checks

```sh
npm ci --prefix web && npm run check --prefix web && npm run build --prefix web
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python -m pip install -r tests/requirements.txt
# then the per-platform suite list in CONTRIBUTING.md and .github/workflows/checks.yml
```
