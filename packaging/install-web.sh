#!/bin/sh
# One-line install: curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
# rollback: sh install-web.sh rollback
set -eu
repo="farrashaykar/AnywhereMCP"
base="${AMCP_RELEASE_BASE:-https://github.com/$repo/releases/latest/download}"
root="$HOME/.local/share/anywheremcp"
bin="$HOME/.local/bin"

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum -c -; else shasum -a 256 -c -; fi
}

if [ "${1:-install}" = "rollback" ]; then
  if [ -f "$root/anywheremcp.previous" ]; then
    install -m 700 "$root/anywheremcp.previous" "$bin/anywheremcp"
    "$bin/anywheremcp" --version
  elif [ -L "$bin/anywheremcp" ]; then
    sh "$(dirname "$(readlink "$bin/anywheremcp")")/install.sh" rollback
  else
    echo "Nothing to roll back." >&2
    exit 1
  fi
  exit 0
fi

version="${AMCP_VERSION:-}"
if [ -z "$version" ]; then
  version=$(curl -fsSL "https://api.github.com/repos/$repo/releases/latest" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\([^"]*\)".*/\1/p')
fi
[ -n "$version" ] || { echo "Cannot resolve latest release version." >&2; exit 1; }
os=$(uname -s); arch=$(uname -m)
case "$os/$arch" in
  Linux/x86_64) kind=bundle; asset="AnywhereMCP-$version-linux-x86_64.tar.gz" ;;
  Linux/aarch64) kind=raw; asset="AnywhereMCP-$version-linux-aarch64" ;;
  Darwin/arm64) kind=raw; asset="AnywhereMCP-$version-macos-arm64" ;;
  Darwin/x86_64) kind=raw; asset="AnywhereMCP-$version-macos-x86_64" ;;
  *) echo "No packaged binary for $os/$arch. Windows: use install-web.ps1. Others: build from source (README)." >&2; exit 1 ;;
esac
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$base/$asset" -o "$tmp/$asset"
curl -fsSL "$base/AnywhereMCP-$version-SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt"
(cd "$tmp" && grep "  $asset\$" SHA256SUMS.txt | checksum) || { echo "Checksum verification failed." >&2; exit 1; }
if [ "$kind" = bundle ]; then
  tar -xzf "$tmp/$asset" -C "$tmp"
  sh "$tmp/AnywhereMCP-$version-linux-x86_64/install.sh" install
else
  mkdir -p "$bin" "$root"
  if [ -e "$bin/anywheremcp" ] && [ ! -f "$root/raw-version" ]; then
    echo "$bin/anywheremcp exists and was not installed by this script. Move it manually." >&2
    exit 1
  fi
  if [ -f "$bin/anywheremcp" ]; then
    cp "$bin/anywheremcp" "$root/anywheremcp.previous"
  fi
  install -m 700 "$tmp/$asset" "$bin/anywheremcp"
  echo "$version" > "$root/raw-version"
  "$bin/anywheremcp" --version
fi
