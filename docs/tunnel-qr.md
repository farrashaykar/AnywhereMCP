# Tunnel pairing QR design note

Status: design decision for v2.1.0 T1 (issue #13). QR rendering is deliberately
not implemented in this version. The strict pairing invite payload and its CLI
consumer are implemented so a future scanner or deep-link handler has a safe
format to target.

## Decision

No terminal or console QR is rendered for the built-in reverse tunnel in
v2.1.0. `anywheremcp tunnel serve` prints the one-time 64-hex pairing code and a
matching `anywheremcp://tunnel?...` pairing invite as text.
`anywheremcp tunnel connect --invite <uri>` accepts that invite.

## Why no QR yet

The real pairing flow is:

1. The relay operator runs `anywheremcp tunnel serve` on the VPS. It prints a
   fresh one-time 64-hex pairing code (and its invite) once.
2. The gateway operator pastes the invite in **Connections -> Connect AI web ->
   Advanced options**, enters the server URL, public hostname and code under the
   advanced **Built-in reverse tunnel** panel, or runs `anywheremcp tunnel connect`.

The desktop app has no camera scanner, no URL-scheme deep-link handler, and no
web console is served (the owner API stays on loopback). A QR shown on the VPS
terminal could only be read by a phone or another machine, and the result would
be a text URI that still has to be moved into the desktop app by hand. That
adds no capability over the printed text code and invite, while painting the
one-time secret more prominently into terminal scrollback, screenshots and
captured serve output. A "scan" control with nothing to scan would be fake UX.

## Implemented payload and CLI helper

The format is exact and versionless; future incompatible formats should use a
new scheme or path and keep this parser strict:

```text
anywheremcp://tunnel?server=<percent-encoded wss URL>&host=<hostname>&code=<64 hex>
```

- `server` must pass the existing `wss://host[:port]/tunnel` validation.
- `host` must be a public hostname accepted by `parse_host_name`; it is
  normalized to lowercase.
- `code` must be 64 ASCII hex characters.
- Missing, duplicate or unknown query keys, userinfo, ports, extra paths,
  fragments and inputs over 2048 bytes are rejected.
- Errors are static messages and never echo the invite or pairing code.
- The `Debug` implementation of `PairingInvite` redacts the code.

`anywheremcp tunnel serve` writes the code and invite once to stdout, flushes,
then drops both plaintext strings; only the pairing digest stays in memory. The
invite carries the same secret as the code and follows the same rule: it is
never written to `tunnel.toml`, `tunnel-server.json`, owner snapshots, audit
events, application logs or files.

`anywheremcp tunnel connect --invite <uri>` parses and validates the invite
locally, then sends only the existing `server`, `host` and `code` fields to the
additive `tunnel_connect` owner operation. The Connect AI web panel sends the
pasted invite as the additive `{invite}` field, which the owner operation
parses with the same rules and rejects when mixed with `server`, `host` or
`code`. The CLI `--invite` flag likewise cannot be combined with `--server`,
`--host` or `--code`. Shell history and process-argument exposure for
`--invite` is the same as for the existing `--code` flag.

## What would make QR real

Revisit when at least one real consumer exists:

- A camera scanner in the desktop app, or a future console, that scans the
  invite, validates it with the same rules, shows the server and hostname for
  confirmation and keeps the code in a password field before calling
  `tunnel_connect`; or
- An OS deep-link handler for `anywheremcp://tunnel` that opens the console
  pre-filled with the invite and requires explicit owner confirmation.

The renderer can then encode exactly the `pairing_invite` payload above using a
small internal encoder or a justified dependency, keep the text code printed as
a fallback, and keep the QR out of files and logs. Until then, no QR is shipped
and no scanner affordance is shown.
