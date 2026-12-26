#!/bin/sh
# Regenerate the standalone proofs from the safety-tags contract database.
set -eu
cd "$(dirname "$0")"
manifest=../crates/safety-tags/Cargo.toml
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
for tool in kani verus; do
    cargo +stable run --locked -q --manifest-path "$manifest" --example "${tool}_range" > "$dir/$tool.rs"
    rustfmt +stable --edition 2024 "$dir/$tool.rs"
done
for tool in kani verus; do
    cp "$dir/$tool.rs" "$tool/index_in_bound.rs"
done
