#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
    set -- kani verus
fi
for tool in "$@"; do
    case "$tool" in
        kani) (cd examples/kani && cargo kani) ;;
        verus)
            cargo +1.100.1 build --locked -p safety-tags-verus --target-dir target
            for example in range memory; do
                verus --edition=2021 --crate-type lib \
                    --extern safety_tags_verus=target/debug/libsafety_tags_verus.so \
                    "examples/verus/$example.rs"
            done ;;
        *) echo "Expected kani or verus" >&2; exit 2 ;;
    esac
done
