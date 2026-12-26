# anywheremcp (npm installer wrapper)

This package installs the verified release binary of
[AnywhereMCP](https://github.com/farrashaykar/AnywhereMCP), a lightweight
self-hosted MCP gateway built in Rust. The wrapper itself contains no gateway
code; `postinstall` downloads the release asset for your platform and verifies
its SHA-256 against the published `SHA256SUMS.txt` before activating it.

```sh
npm i -g anywheremcp
anywheremcp start --init
```

Supported: Linux x86-64/ARM64, macOS Apple Silicon/Intel, Windows x86-64.
Node.js >= 18 is required only for this installer; the gateway is a native
binary with no Node.js runtime dependency.

MIT licensed, same as the gateway. No telemetry.
