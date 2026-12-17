#!/bin/sh
# Run from the repository root. An explicit binary also supports custom target directories.
set -eu
binary=${1:-target/release/qt-shell}
test -x "$binary" || { echo "Build $binary first" >&2; exit 1; }
mkdir -p target
stage=$(mktemp -d target/package.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
install -Dm755 "$binary" "$stage/bin/qt-shell"
install -Dm644 packaging/qt-shell.desktop "$stage/share/applications/qt-shell.desktop"
install -Dm644 README.md DECISIONS.md LICENSE -t "$stage/share/doc/qt-shell"
archive="target/qt-shell-linux-$(uname -m).tar.gz"
tar -czf "$archive" -C "$stage" bin share
echo "$archive"
