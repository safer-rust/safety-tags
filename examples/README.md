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

Run the commands below from the repository root. The Kani and Verus examples use `syn::parse_quote!` to pass the annotated
function to the [example adapter](common/mod.rs). It parses the two attributes and uses `Property::check_with`
to render both conditions. It supports this function's arguments and boolean
return guard. Only RAPx reads the tool attributes directly.

## RAPx

[The RAPx crate](rapx/src/lib.rs) registers the tool namespaces and marks
the function with `#[rapx::verify]`. RAPx checks the conditional postcondition on MIR.
It reports `Or | Proved` for `!result || *index < len` and `result: SOUND`.

```sh
(cd examples/rapx && cargo rapx verify --mode targeted)
```

## Kani

[The Kani generator](kani/range.rs) emits the function and a proof harness.
The harness chooses arbitrary `usize` values, calls `kani::assume(0 < len)`,
runs the function and checks `assert!(!result || *index < len)`.

```sh
cargo +stable run --locked -q --example kani_range
tests/range_contract.sh kani
```

## Verus

[The Verus generator](verus/range.rs) keeps the function body and declares
`requires 0 < len` and `ensures !result || *index < len`. Verus checks the
subtraction and proves the postcondition for every input satisfying the premise.

```sh
cargo +stable run --locked -q --example verus_range
tests/range_contract.sh verus
```

The Cargo commands print the generated proofs. The test script generates them
in a temporary directory and runs the selected verifier. Omit its argument to
run both Kani and Verus.
