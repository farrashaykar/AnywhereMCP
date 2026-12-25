# Working on the gateway

Start with [a local request](../README.md#try-a-read-request) and the
[contribution checks](../CONTRIBUTING.md). The small interactive example
in [index.html](index.html) works offline. Open it from the extracted source
folder. A static host can serve this documentation directory without access
to the gateway. Keep the two deployments separate.

## Follow a tool call

1. `server.rs` checks Host, Origin and credentials on the MCP listener.
   An OAuth route maps an externally validated identity to a local agent.
   The loopback owner API has its own listener and key.
2. `mcp.rs` checks the schema before creating a card. `access.rs` limits
   advertising and dispatch to the token's grants. `limits.rs` reserves an
   agent slot. `policy.rs` combines tool rules with read-only restrictions.
3. `store.rs` records requests in SQLite. Approval binds agent ID, operation,
   arguments and deadline. Resume atomically changes an approved request to
   consumed before dispatch. A crash can interrupt an action after that
   point. Inspect activity and the workspace before retrying.
4. `workspace.rs` uses a directory capability. `harness.rs` chooses a fixed
   executable or a native connector. `history.rs` records outcomes, plus
   optional checkpoints for text writes. Avoid holding the database lock
   during network I/O or a long-running job.
5. `emergency.rs` persists the lock and revocations before waking cancellation
   listeners. A new execution path must subscribe before authorizing work.
   Test interrupted jobs and old grants after restart.

## Add an integration

Start with [a fixed job](workflows.md) when the agent can select an operation
by name. Keep input, credentials and host configuration out of the shared tree.
The [Rust job SDK](../sdk/README.md) and its examples show bounded responses,
browser jobs and an upstream MCP connection.

For a new native data source, add a variant to `Connector`. Validate the
destination at startup, bind it to owner consent, enforce an output limit
and timeout, and return a small typed response. Test disabled connections,
changed destinations and a token granted a different job. Only add an MCP
tool when the operation needs its own schema and policy. Add its default
rule, migrate existing databases to a denied state, check grants, and test
direct, approved and replayed calls. Preserve user settings on upgrade.

When changing the UI, edit the Svelte sources in `web/src`. Run
`npm run check --prefix web` and `npm run build --prefix web` before
rebuilding Rust. Test at 320 px, with a long workspace name and in dark mode.
The frontend never needs an owner credential at build time.

## Prepare a source and binary release

Use an unmodified checkout and the locked manifests. Bump both Cargo packages
and refresh `Cargo.lock` together. Use SemVer for public changes. Describe
migration and recovery in the changelog. Run the release test suite and
update the tested platform notes before tagging a release.

```sh
cargo build --locked --release
export AMCP_BIN="$PWD/target/release/anywheremcp"
python tests/emergency.py -v
python tests/native.py -v
python tests/oauth.py -v
python tests/webhook.py -v
python tests/site.py -v
python packaging/linux.py ../dist
git archive --prefix=AnywhereMCP/ --format=zip -o ../dist/AnywhereMCP-1.0.0.zip HEAD
```

For the upgrade test set `AMCP_PREVIOUS_BIN` to the absolute path of the
previous trusted executable and run `python tests/upgrade.py -v`. Test the
offline archive in a fresh home. Verify a second package from identical
inputs with `cmp`. The Linux packager normalizes tar metadata. Compiler,
linker and system library changes may still change the executable.
Checksum the archives and sign the manifest with the maintainer's own
release key. Publish the public key fingerprint over a trusted independent
channel. Never commit a private signing key.

## Compatibility

The core runs headless. The packaged binary targets Linux x86-64 with glibc.
The CI matrix exercises source builds on Linux x86-64 and ARM64, Windows
and macOS. A matrix entry is a test target, not a certification. Check the
actual run for a given revision. The virtual display requires Linux and Xvfb.
The tray needs a desktop with a supported system tray. Optional messaging
tests require dedicated accounts. See [the channel checklist](approvals.md).
