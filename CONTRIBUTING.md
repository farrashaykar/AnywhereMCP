# Contributing to AnywhereMCP

Anyone can open an issue or submit a pull request. The project maintainer
reviews changes and decides what to merge. For a new tool, start with an issue
describing the task, the smallest permission it needs and what should happen
when the user declines.

1. Fork the repository and create a topic branch.
2. Follow the [build instructions](README.md#build-from-source).
3. Include a test for the change. For access checks, cover denial and expiry
   as well as the successful request.
4. Run the checks below. Record which operating system and client you used.
5. Open a PR with a short reproduction or example. Keep credentials and real
   customer data out of screenshots, logs and test fixtures.

## Local checks

Use a Python 3.12 virtual environment for client tests. The browser test
uses a system Chromium if available. Install the Playwright browser with
`python -m playwright install chromium` if needed. The registered browser
job test specifically needs a `chromium` executable on PATH.

```sh
npm run check --prefix web
npm run build --prefix web
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked
python -m pip install -r tests/requirements.txt
python tests/integration.py -v
python tests/limits.py -v
python tests/clients.py -v
python tests/models.py -v
python tests/console.py -v
python tests/connectors.py -v
python tests/workflows.py -v
python tests/proxy.py -v
python tests/browser.py -v
python tests/load.py -v
```

If you set `CARGO_TARGET_DIR`, set `AMCP_BIN` to the path of your debug
executable before running the Python tests. The tests create temporary
state directories and use loopback ports.

## Contribution terms

Submit only work you have the right to share. By contributing, you agree
to license your contribution under the same [MIT license](LICENSE) as the
project. You retain copyright in your work. Preserve third-party notices
and identify the origin and license of any code or assets you include.

See [Security](SECURITY.md) before reporting sensitive issues.

The optional Docker test uses an existing local BusyBox image. Set
`AMCP_TEST_BUSYBOX` to its full local image ID and run
`python tests/container_job.py -v`. The browser journey tests need
system Chromium. Install Xvfb for the virtual-display case. Provider
contract tests use local fixtures. To verify real models, follow
[the local retrieval exercise](docs/models.md) with synthetic entries.

## Additional checks for release changes

See [the developer guide](docs/development.md). Run `tests/native.py`,
`tests/oauth.py`, `tests/emergency.py`, `tests/webhook.py` and `tests/site.py`
with Python. For Linux desktop changes install Xvfb, xauth and xmessage.
Run `python tests/desktop.py`, `python tests/installable.py` and
`xvfb-run -a python tests/tray.py`. Never run the tray test on your normal
desktop. For a user-local distribution, run `python tests/service.py PATH`
with Supervisor on PATH and the extracted bundle directory as PATH.
Real messaging tests are opt-in and require a dedicated test account.
