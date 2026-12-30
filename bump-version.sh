#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
CARGO_TOML="$ROOT/Cargo.toml"
PACKAGE_JSON="$ROOT/extension/package.json"

current="$(grep -m1 '^version = "' "$CARGO_TOML" | sed -E 's/version = "([^"]+)"/\1/')"
new="$(printf '%s' "$current" | awk -F. '{printf "%d.%d.%d", $1, $2, $3+1}')"

echo "Bumping version: $current -> $new"

sed -i -E "0,/^version = \"[^\"]+\"/s//version = \"$new\"/" "$CARGO_TOML"
sed -i -E "0,/\"version\": \"[^\"]+\"/s//\"version\": \"$new\"/" "$PACKAGE_JSON"

cd "$ROOT"
cargo build
cargo test
