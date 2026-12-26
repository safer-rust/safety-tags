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
            cargo +1.100.1 build --locked -p safety-tags-adapter --target-dir target
            verus --edition=2021 --crate-type lib \
                --extern safety_tags_adapter=target/debug/libsafety_tags_adapter.so \
                examples/verus/range.rs ;;
        *) echo "Expected kani or verus" >&2; exit 2 ;;
    esac
done
