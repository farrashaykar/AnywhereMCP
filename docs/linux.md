# Install on Linux x86-64

The offline package requires glibc 2.39 or newer on x86-64 Linux. Release
`v1.0.2` embeds the browser console; v2.0.0 removes it and serves only the MCP
and loopback owner APIs. Model servers, Git, Docker and browser dependencies
are separate optional programs. Compile from source on other platforms.

## Install the latest release

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

The script resolves the latest release from the GitHub redirect, downloads the
Linux x86-64 bundle and its SHA-256 manifest, verifies the bundle and runs its
`install.sh`. To switch back after a later update, run the same script with
`rollback`:

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh -s rollback
```

## Make or install the bundle

To create a bundle from source, build the web assets, run
`cargo build --locked --release`, then run
`python3 packaging/linux.py /tmp/anywheremcp-dist` with Python 3.12.
The packager uses the release executable and dependency licenses available
on the build machine. Build from a clean, trusted checkout.

Verify the archive checksum against a trusted manifest. See the signature
instructions below. Extract it, enter the directory and run
`./install.sh` as a regular user. The script checks internal hashes,
installs into `~/.local/share/anywheremcp` and links
`~/.local/bin/anywheremcp`. Add `~/.local/bin` to PATH if necessary.
No service starts automatically.

```sh
mkdir -p "$HOME/anywheremcp-trial"
anywheremcp init "$HOME/anywheremcp-trial"
anywheremcp doctor
anywheremcp start
```

The default state is `~/.anywheremcp`. On Unix, `init` creates the state
directory as 0700 and writes `config.toml` and `admin.key` as 0600; startup
tightens the directory and those files plus `service.env`. Fetch the owner
credential in a second terminal with `anywheremcp admin-key`. Follow the
[connection guide](access.md). Stop the foreground process before using a
user service.

## Optional systemd user service

From the unpacked bundle, use a machine running systemd with a user manager.

```sh
mkdir -p "$HOME/.config/systemd/user"
install -m 600 anywheremcp.service "$HOME/.config/systemd/user/"
systemctl --user daemon-reload
systemctl --user enable --now anywheremcp.service
systemctl --user status anywheremcp.service
```

Put optional environment settings in `~/.anywheremcp/service.env` (mode 0600;
startup tightens it), or run `anywheremcp secret set NAME` to store a value
with a hidden prompt. A foreground `start` reads the same file, so the helper
works without systemd. Restart the service after changes. Use
`systemctl --user disable --now anywheremcp.service` to stop it.
A user service may stop when you sign out, depending on host configuration.

## Replace or roll back a binary

Stop the gateway and back up the entire private state directory before
updating. Keep that backup out of source control. Extract a new version
and run its installer. Run `doctor`, start the gateway and verify the
workspace, token scopes, jobs and approval channels.

To switch to the previous installed binary, stop the gateway and run
`./install.sh rollback` from an unpacked bundle. Restore the matching
state backup before restarting. Switching a binary does not rewind SQLite
or workspace files. Restoring old state may also restore revoked tokens
and older policy settings. Keep the remote route closed until you have
reviewed those credentials and rules.

## Verify a signed download

Obtain the expected public key fingerprint separately from the person
distributing the build. A key delivered with the files can check consistency
but cannot independently establish who produced them. Version 1.0.0 uses a
one-time handoff key; later releases use the maintained key in
[release-key.md](release-key.md). Run from the download directory with OpenSSL
3 and the listed files present.

```sh
openssl pkeyutl -verify -rawin -pubin -inkey AnywhereMCP-1.0.0-public.pem \
  -in AnywhereMCP-1.0.0-SHA256SUMS.txt -sigfile AnywhereMCP-1.0.0-SHA256SUMS.sig
sha256sum -c AnywhereMCP-1.0.0-SHA256SUMS.txt
```

## Supervisor

If the host uses Supervisor, run `supervisord -n -c "$PWD/supervisor.conf"`
from the bundle as the unprivileged account after installation and init.
This example uses the default state directory. Keep it private and stop any
other instance first. Supervisor restarts unexpected exits. Send SIGTERM to
the supervisor to stop the service. Optional helpers, model runtimes, Python
packages and Supervisor itself are separate from the offline core package.
