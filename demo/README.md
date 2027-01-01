# Safety tag examples

## Kani

Each [example](kani/proof.rs) uses one `#[safety_tags::requires(...)]`
attribute and one `#[kani::proof_for_contract(...)]` harness.

| Tag | Harness | What it checks |
| --- | --- | --- |
| `Align(p, u32)` | `verify_align` | The byte pointer is aligned for `u32`. It may be null. |
| `NonNull(p)` | `verify_non_null` | The address is nonzero. It may be misaligned for `u32`. |
| `Null(p)` | `verify_null` | The address is zero. |
| `Size(u32, bytes)` | `verify_size` | The byte count must be four. |
| `ZST(T)` | `verify_zst` | An array of eight zero-sized elements occupies zero bytes. |
| `NonZST(T)` | `verify_non_zst` | The element size can be used as a divisor. |
| `ValidNum(0 < n, n <= 8)` | `verify_valid_num` | Subtracting one produces a valid index into eight elements. |
| `ValidSimdMask(mask)` | `verify_valid_simd_mask` | Each byte lane clears or preserves every bit. |

Run all eight examples from the repository root, or select one with
`--harness verify_align`.

```sh
(cd demo/kani && cargo kani -Z function-contracts)
```

The [Kani regression tests](../tests/kani/proof.rs) run separately.

```sh
(cd tests/kani && cargo kani -Z function-contracts)
```

## RAPx

In the [RAPx demo](rapx/src/lib.rs), `aligned_word` must establish both
`Align(p, u32)` and `NonNull(p)` before calling [word_address](address.rs).
The `SliceIndex` implementation must guarantee that a true result from
`is_in_bounds` implies `*self < len`.

```sh
(cd demo/rapx && cargo rapx verify --mode targeted)
```
