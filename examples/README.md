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
(cd examples/rapx && cargo rapx verify --mode targeted)
```

## Kani

[`#[safety_tags_kani::contract]`](kani/adapter/lib.rs) turns the [function’s safety tags](kani/range.rs)
into two Rust predicates. The [proof harness](kani/proof.rs) chooses arbitrary
inputs, assumes `is_in_bounds::requires(index, len)`, calls the function and
asserts `is_in_bounds::ensures(index, len, result)`.

```sh
(cd examples/kani && cargo kani)
```

## Verus

[`#[safety_tags_verus::contract]`](verus/adapter/lib.rs) translates the [same tags](verus/range.rs)
into a native `#[verus_spec]`. Verus uses `requires 0 < len` to prove the
subtraction safe and proves `ensures !result || *index < len`.

The Linux script builds the macro with Rust 1.100.1 to match the Verus
release pinned in [CI](../.github/workflows/contracts.yml).

```sh
tests/range_contract.sh verus
```

Both macros use the [shared contract code](common/contract.rs) to bind the tags
and call `Property::check_with` at compile time. It supports only the operands
used in this example. To see the effect of a tag, change `if return` to
`if !return` in either target and rerun its verifier. With `index = len = 4`,
the function returns false and the changed contract requires `4 < 4`.
