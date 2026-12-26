# Release signing key

Releases after v1.0.0 sign their SHA-256 manifest with the project's maintained
Ed25519 key. The public half is in this directory as `release-key.pem`.
Version 1.0.0 itself was signed with a one-time handoff build key; see the
notes attached to that release.

Fingerprint, SHA-256 of the DER SPKI public key:

```
0b52541a298ba2a05f776ca9efa5f07758441f27701a5a8a113945112a1fcba0
```

Compare this fingerprint with a copy obtained independently of the release
download, such as the maintainer's public gist
(<https://gist.github.com/farrashaykar/eb90edca0c7de467ffa7f1c8b2f795c6>)
or another channel you trust.
A key delivered together with the files can check consistency only; it cannot
establish who produced them.

Verify a signed manifest with OpenSSL 3 from the download directory:

```sh
openssl pkeyutl -verify -rawin -pubin -inkey release-key.pem \
  -in AnywhereMCP-VERSION-SHA256SUMS.txt -sigfile AnywhereMCP-VERSION-SHA256SUMS.sig
sha256sum -c AnywhereMCP-VERSION-SHA256SUMS.txt
```

The private key stays offline with the maintainer and is never committed to
this repository. If the key is ever rotated, the new fingerprint is published
here and through the same independent channels before the first release signed
with it.
