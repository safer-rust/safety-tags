# Checking a slice range with RAPx, Kani and Verus

For a half-open range `start..end`, the postcondition of
`GetDisjointMutIndex::is_in_bounds` says that a true result implies
`start <= end && end <= len`. An empty range at the end of the slice is valid.
A false result places no requirement on the endpoints.

Run each example independently from the repository root with its verifier on
`PATH`.

## RAPx

[The wrapper](rapx/src/lib.rs) asserts that the method returned true.
RAPx uses the method contract to prove `IndexInBound(index, len)` whenever the
wrapper returns normally. Use a RAPx build that recognizes both `rapx::` and
`safety::` tool attributes and a matching nightly Rust toolchain.

```sh
(cd examples/rapx && cargo rapx verify --mode targeted)
```

Look for `IndexInBound | Proved` and `result: SOUND` in the report.

## Kani

[The first proof](kani/range.rs) calls the standard library method
with arbitrary `usize` endpoints and length. The second proof checks that the
formula rejects exactly the invalid ranges for which the result is true.
Both proofs passed with Kani 0.69.0.

```sh
tests/range_contract.sh kani
```

## Verus

[The proof](verus/range.rs) checks the same formula for all endpoints,
lengths and boolean return values. It does not call the Rust method.
Verus 0.2026.12.20.7c69201 reports one verified proof.

```sh
tests/range_contract.sh verus
```

## Inspecting the generated proofs

The [shared host](common/mod.rs) reads the [contract database](../contracts/std-trait.json).
The test script generates each proof in a temporary directory and removes it
after verification. To print the generated Rust code without running a verifier,
use stable Rust from the repository root.

```sh
cargo +stable run --locked -q --example kani_range
cargo +stable run --locked -q --example verus_range
```
