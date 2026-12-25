#!/bin/sh
# Install or switch user-local binaries without touching workspace state.
set -eu
umask 077

root="$HOME/.local/share/anywheremcp"
bin="$HOME/.local/bin"
mkdir -p "$root" "$bin"
link="$bin/anywheremcp"

activate() {
    target="$root/$1/anywheremcp"
    test -f "$target" && test -x "$target" || { echo "Missing installed binary" >&2; exit 1; }
    if [ -L "$link" ]; then
        old=$(readlink "$link")
        case "$old" in
            "$root"/*/anywheremcp) ;;
            *) echo "Refusing to replace an unrelated symlink" >&2; exit 1 ;;
        esac
        if [ "$old" != "$target" ]; then
            basename "$(dirname "$old")" > "$root/previous"
        fi
    elif [ -e "$link" ]; then
        echo "$link already exists. Move it manually before installing." >&2
        exit 1
    fi
    ln -s "$target" "$link.new.$$"
    mv -Tf "$link.new.$$" "$link"
    "$link" --version
}

case "${1:-install}" in
    install)
        cd "$(dirname "$0")"
        sha256sum -c SHA256SUMS
        version=$(cat VERSION)
        case "$version" in ''|*[!a-zA-Z0-9.-]*|.|..) exit 1 ;; esac
        if [ -e "$root/$version" ]; then
            cmp "$root/$version/anywheremcp" anywheremcp || exit 1
        else
            mkdir "$root/$version"
            install -m 700 anywheremcp "$root/$version/"
            cp -R LICENSE LICENSES VERSION README.md docs sdk supervisor.conf *.service SECURITY.md CONTRIBUTING.md BRANDING.md SPONSORS.md "$root/$version/"
        fi
        activate "$version"
        echo "Installed $link. The gateway has not been started."
        ;;
    rollback)
        previous=$(cat "$root/previous")
        case "$previous" in ''|*[!a-zA-Z0-9.-]*|.|..) exit 1 ;; esac
        activate "$previous"
        echo "Binary switched. Restore a compatible state backup before starting."
        ;;
    *) echo "Usage: ./install.sh [install|rollback]" >&2; exit 2 ;;
esac
