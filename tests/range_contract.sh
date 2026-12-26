#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
# Compare the annotated functions without the RAPx-only marker or macro indentation.
extract_contract() {
    sed -n '/^[[:space:]]*#\[safety::requires/,/^[[:space:]]*}$/p' "$1" | sed 's/^[[:space:]]*//'
}
extract_contract examples/rapx/src/lib.rs > "$dir/rapx.rs"
test -s "$dir/rapx.rs"
if [ "$#" -eq 0 ]; then
    set -- kani verus
fi
for tool in "$@"; do
    case "$tool" in
        kani|verus) ;;
        *) echo "Expected kani or verus" >&2; exit 2 ;;
    esac
    extract_contract "examples/$tool/range.rs" > "$dir/$tool.rs"
    diff -u "$dir/rapx.rs" "$dir/$tool.rs"
    cargo +stable run --locked -q -p safety-tags --example "${tool}_range" > "$dir/check_$tool.rs"
    "$tool" "$dir/check_$tool.rs"
done
