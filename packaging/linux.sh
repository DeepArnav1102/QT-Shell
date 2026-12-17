#!/bin/sh
# Run from the repository root. An explicit binary also supports custom target directories.
set -eu
binary=${1:-target/release/rust-terminal}
test -x "$binary" || { echo "Build $binary first" >&2; exit 1; }
mkdir -p target
stage=$(mktemp -d target/package.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
install -Dm755 "$binary" "$stage/bin/rust-terminal"
install -Dm644 packaging/rust-terminal.desktop "$stage/share/applications/rust-terminal.desktop"
install -Dm644 README.md DECISIONS.md -t "$stage/share/doc/rust-terminal"
archive="target/rust-terminal-linux-$(uname -m).tar.gz"
tar -czf "$archive" -C "$stage" bin share
echo "$archive"
