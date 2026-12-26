# One index check, three verifiers

Each example contains the same annotated function. Open the [RAPx](rapx/src/lib.rs),
[Kani](kani/range.rs) or [Verus](verus/range.rs) source to see it in context.

```rust
#[rapx::verify]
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

[The proof harness](kani/proof.rs) imports [the target function](kani/range.rs)
as a Rust module. It chooses arbitrary inputs, assumes the precondition with
`kani::assume(0 < len)`, calls the function and checks the postcondition with
`assert!(!result || *index < len)`.

```sh
kani examples/kani/proof.rs
```

## Verus

[The Verus example](verus/range.rs) attaches a native `#[verus_spec]` to the
function. Verus checks that the subtraction is safe under `requires 0 < len`
and proves `ensures !result || *index < len`.

```sh
verus --crate-type lib examples/verus/range.rs
```

## Checking consistency

Kani and Verus use their native conditions. The `safety` annotations in those
examples are inputs to a separate [integration test](../tests/range_contract/main.rs).
It checks that all three examples have the same annotated function, then uses
`Property::check_with` to compare the contract conditions with the handwritten
Kani and Verus expressions. This adapter only handles the operands used here.

```sh
cargo +stable test --locked -p safety-tags --test range_contract
```
