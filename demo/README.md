# One index check, three verifiers

Each example contains the same annotated function. Open the [RAPx](rapx/src/lib.rs),
[Kani](kani/range.rs) or [Verus](verus/range.rs) source to see it in context.

```rust
#[safety::requires(ValidNum(len > 0))]
#[safety::ensures(IndexInBound(index, len) if return)]
pub fn is_in_bounds(index: &usize, len: usize) -> bool {
    *index <= len - 1
}
```

The caller must provide a nonzero length so that `len - 1` cannot underflow.
A true return value guarantees `*index < len`. A false return value makes no
promise. For example, with `len = 4`, returning true for index 4 violates the
postcondition.

Run the commands from the repository root with the corresponding verifier on
`PATH`. Each verifier runs directly on its own source files.

## RAPx

[RAPx](rapx/src/lib.rs) reads the `safety` attributes and checks the conditional
postcondition on MIR. It reports `Or | Proved` for `!result || *index < len`
and `result: SOUND`.

```sh
(cd demo/rapx && cargo rapx verify --mode targeted)
```

## Kani

The [proof harness](kani/proof.rs) calls the Rust predicates directly.

```rust
kani::assume(ValidNum::check(RelOp::Gt, len, 0));
let result = is_in_bounds(index, len);
assert!(!result || IndexInBound::check_index(*index, len));
```

Kani treats the [function's annotations](kani/range.rs) as tool attributes.
When changing the contract, update the harness to match.

- `check_index_predicate` checks the conditional assertion against
  `!result || index < len` for all inputs.
- `check_allocation_extent` supplies a symbolic allocation size and byte offset
  to `Allocated::check_bytes` and proves the range check without wrapping.
- `check_element_extent` checks that a `u32` count fits in the remaining
  bytes, including counts whose byte size would overflow.
- `check_initialized_prefix` checks the requested count against both the
  slice length and the known initialized prefix, including subrange offsets.
- `check_non_overlap` compares byte ranges using distances between addresses
  so the reference calculation never overflows.

These allocation proofs assume accepted storage. A verifier must resolve
provenance and storage before checking the interval. It returns
`Some(Allocation::Rejected)` for known invalid storage and `None` when unknown.

```sh
(cd demo/kani && cargo kani)
```

## Verus

[`#[safety_tags_verus::contract]`](verus/adapter/lib.rs) translates the [same tags](verus/range.rs)
into a native `#[verus_spec]`. Verus uses `requires len > 0` to prove the
subtraction safe and proves `ensures !result || *index < len`.

The [memory proofs](verus/memory.rs) use mathematical integers to check
allocation bounds, initialized prefixes and disjointness. Empty byte regions
never overlap. An empty slice index range strictly inside another range
still intersects it under the slice index contract.

The Linux script builds the macro with Rust 1.100.1 to match the Verus
release pinned in [CI](../.github/workflows/contracts.yml).

```sh
tests/range_contract.sh verus
```

The [Verus adapter](verus/adapter/contract.rs) supports the two scalar predicates in this example.
The [index predicate](../src/spec/index_in_bound.rs) supplies a Rust function
for Kani, an expression for Verus and a symbolic comparison for RAPx.

To see the effect of a tag, change `if return` to
`if !return` in the RAPx or Verus example and rerun its verifier. With `index = len = 4`,
the function returns false and the changed contract requires `4 < 4`.
