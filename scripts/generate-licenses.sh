#!/bin/sh
# Regenerate src/features/terms/licenses.json for the iOS binary.
# Requires cargo-about: cargo install cargo-about --locked
set -eu
cd "$(dirname "$0")/.."
if ! command -v cargo-about >/dev/null 2>&1; then
  echo "cargo-about is missing. Install it with: cargo install cargo-about --locked" >&2
  exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cargo about generate --manifest-path src/Cargo.toml --target aarch64-apple-ios --format json > "$tmp/rust-licenses.json"
bun run xtask licenses "$tmp/rust-licenses.json"