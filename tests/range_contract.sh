#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
    set -- kani verus
fi
for tool in "$@"; do
    case "$tool" in
        kani) kani examples/kani/proof.rs ;;
        verus) verus --crate-type lib examples/verus/range.rs ;;
        *) echo "Expected kani or verus" >&2; exit 2 ;;
    esac
done
