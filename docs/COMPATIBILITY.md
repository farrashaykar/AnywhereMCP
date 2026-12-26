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

Latest verified run for the current head is linked from the README badge and
from `docs/EVALUATION.md` once evaluations exist. Historical reference: run
51841851277 (v1.0.0 tag source) passed all five targets.

## Binary packaging

| Platform | Package | Notes |
| --- | --- | --- |
| Linux x86-64 | offline tar.gz, glibc ≥ 2.39 | signed manifest; install/rollback documented in `linux.md` |
| Windows x86-64 | CI artifact exe (per commit) | not yet a signed release package; run from source or the artifact |
| macOS / Linux ARM64 | build from source | no packaged binary yet |

## Known platform limits

- **Docker jobs**: the connector dials a unix socket path only
  (`src/container.rs`); Windows named pipes are not supported yet. Container
  isolation is therefore a Linux/macOS-with-Docker feature today.
- **Process-tree termination**: Unix kills the job's process group; Windows
  currently terminates only the direct child (roadmap P0).
- **Virtual desktop / tray**: Linux + Xvfb / a desktop with a supported tray.
- **State directory permissions**: 0700/0600 applied on Unix; on Windows the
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
