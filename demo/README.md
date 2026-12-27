# Checking the same contract with RAPx and Kani

[RAPx](rapx/src/lib.rs) and [Kani](kani/proof.rs) check the same
safe method of an unsafe trait.

```rust
/// # Safety
/// For nonzero lengths, returning true must guarantee a valid index.
pub unsafe trait SliceIndex {
    #[safety::requires(ValidNum(len > 0))]
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: For nonzero lengths, len - 1 is the last valid index.
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self <= len - 1
    }
}
```

The caller must provide a nonzero length so that `len - 1` cannot underflow.
A true return value guarantees `*self < len`. A false return value makes no
promise. For example, with `len = 4`, returning true for index 4 violates the
postcondition.

Run the commands from the repository root with the corresponding verifier on
`PATH`. Each verifier runs directly on its own source files.

## RAPx

[RAPx](rapx/src/lib.rs) marks the `unsafe impl` with `#[rapx::verify]`.
RAPx checks the trait method’s postcondition against the implementation’s MIR.
It reports `Or | Proved` for `!result || *self < len`
and `result: SOUND`.

```sh
(cd demo/rapx && cargo rapx verify --mode targeted)
```

## Kani

The [proof harness](kani/proof.rs) calls the Rust predicates directly.

```rust
kani::assume(ValidNum::check(RelOp::Gt, len, 0));
let result = index.is_in_bounds(len);
assert!(!result || IndexInBound::check_index(index, len));
```

Kani treats the [trait method's annotations](kani/proof.rs) as tool attributes.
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

To see the effect of the guard, change `if return` to `if !return` in the
RAPx example and rerun the verifier. With `index = len = 4`, the method
returns false and the changed contract requires `4 < 4`.
