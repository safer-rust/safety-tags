<p align="left"><img src="https://raw.githubusercontent.com/safer-rust/safety-tags/main/logo.png" alt="safety-tags" width="60%"></p>

[![license: MPL 2.0](https://img.shields.io/badge/license-MPL%202.0-brightgreen)](./LICENSE-MPL) [![crates.io](https://img.shields.io/badge/crates.io-latest-orange)](https://crates.io/crates/safety-tags) [![docs.rs](https://img.shields.io/badge/docs-docs.rs-blue)](https://docs.rs/safety-tags)

## Project background

**safety-tags (formerly tag-std)** aims to provide an annotation-based approach to managing safety-related comments in unsafe Rust code. It has three main objectives:
- The annotation system should be user-friendly and compatible with existing developer workflows.
- The annotations should be syntactically checkable by the compiler, thereby enabling standardized usage.
- If sufficiently precise, the annotations could also support formal verification, for example by being extended into contracts. However, this is not required for general projects.

See the [RFC](https://github.com/rust-lang/rfcs/pull/3842), [pre-RFC](docs/pre-RFC.md) and [Rust Internals discussion](https://internals.rust-lang.org/t/pre-rfc-safety-property-system/23252) for more details.

The project began as an effort to standardize safety annotations for unsafe APIs in Rust’s `core` and `std` libraries. We have already defined a set of [primitive safety properties](docs/primitive-sp.md) to describe the safety concerns associated with unsafe APIs in the standard library. For more details, please refer to our paper:
- "[Annotating and Auditing the Safety Properties of Unsafe Rust](https://arxiv.org/abs/2504.21312)", Zihao Rao, Hongliang Tian, Xin Wang, **Hui Xu**, _arXiv:2504.21312_, 2025.

## Getting started

The safe method `SliceIndex::is_in_bounds` accepts any length.
Implementors of this unsafe trait must guarantee that a `true` result
means the index is less than `len`.

```rust
#![feature(register_tool)]
#![register_tool(rapx, safety)]

/// # Safety
/// Returning true must guarantee a valid index for the given length.
pub unsafe trait SliceIndex {
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: The comparison excludes the upper bound, including when len is zero.
#[rapx::verify]
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self < len
    }
}
```

See how [RAPx](demo/README.md#rapx) verifies this contract.
Run the workspace tests with `cargo +stable test --workspace --locked`.

## Shared preconditions

Use `#[safety_tags::requires(...)]` to share a precondition with
RAPx and Kani. The [RAPx example](demo/address.rs) uses both tags on the
same function.

```rust,ignore
#[safety_tags::requires(Align::<u32>(p))]
#[safety_tags::requires(NonNull(p))]
pub unsafe fn word_address(p: *const u8) -> usize {
    p.addr()
}
```

The macro accepts one condition per attribute. `Align(p)` uses the pointer's
pointee type. `Null(p)` and `NonNull(p)` inspect only the data pointer.

`Size::<T>(bytes)` compares the type size with a `usize` expression. `ZST::<T>()`
means `Size::<T>(0)`. `NonZST::<T>()` requires a nonzero byte count. All three
checks require a statically sized type in Kani. A type such as `()` implements
Rust's `Sized` but fails `NonZST`.

In RAPx and `#[safety_tags::requires(...)]`, you can omit `ValidNum` around
comparisons, including `0 < n, n <= limit` and `n == 0 || 8 / n <= 8`.
Keep the explicit tag for interval syntax.

`ValidNum(0 < n, n <= limit)` requires both comparisons to hold.
`ValidNum(0 < n && n <= limit)` also works. Combine comparisons with `&&`,
`||` and parentheses using Rust precedence. The interval
form `ValidNum(n, "(0,limit]")` expresses the same condition. Use Rust
expressions for operands in Kani builds.

`ValidSimdMask(mask)` checks that every integer lane is zero or all ones.
Kani takes an array of lanes. RAPx reads the lanes of the SIMD operand at
the reduction call.

Other tags are currently rejected by this macro. In Kani builds
it emits `#[kani::requires(...)]`. Other builds use the nightly
`#![feature(register_tool)]` and `#![register_tool(safety)]` setup above.
See the [demo](demo/README.md) for commands and harnesses.

## Checking a known tag

Use `Align::check::<u32>(p)` for a concrete pointer. For an IR property,
`Align::from_property(&property)` binds the pointer operand to `args.p` and the
requested type to `args.t`. The verifier resolves both before checking alignment.
See the [reference](docs/reference.md#checking-a-property) for dynamic dispatch
and overloaded tags.

### Migrating from 0.12.11

Pass checkpoint facts and later events to
`Alias::check_accesses(logic, facts, view, events)`. For ownership transfer,
use `Access::Exclusive`. All four checks return `AliasConstraints`.
Solve the returned conflict and unknown predicates
under the checkpoint path constraints.
See the [alias rules](docs/reference.md#lifetime-and-ownership-rules).

### Migrating from 0.12.10

Call `Alias::check_copy(logic, is_copy, count, paths)` or
`Alias::check_read(logic, is_copy, paths)`. Each path pairs its guard
with its own `ReadEvent` sequence.
For a `Copy` pointee, pass an empty sequence. The verifier handles delegated hazards.

### Migrating from 0.12.9

Supply an `AliasFact` for each live reference. Keep overlap and containment
symbolic until the host solves the combined constraints.
See the [borrow rules](docs/reference.md#lifetime-and-ownership-rules) for the evidence required.

### Migrating from 0.12.8

Write lifetime arguments as `Alive::<'a>(p)`, `Alive::<'a>(p, n)` or `Pinned::<'a>(p)`.
`Alive(p)` still checks storage at the point of use.

The verifier now selects `Alias::check_drop`, `Alias::check_read`,
`Alias::check_copy` or `Alias::check_accesses` directly.
The shared `AliasEvidence` and `Alias::check` entry point have been removed.

### Migrating from 0.12.7

Replace `Trait::<T>(Copy)` with `T: Copy` in contract attributes. Use
`#[rapx::requires::any(T: Copy, T: TrivialClone)]` when either bound suffices.
An optional role follows the bound, as in `T: Copy: Option` inside `any(...)`.
The internal `Trait` property and its checks are unchanged.

### Migrating from 0.12.6

Move explicit types into angle brackets in tag declarations and calls.
For example, declare `Align<T = pointee(p)>(p: Target)` and write
`Align::<u32>(p)` in contracts. Use `Align(p)` to infer the pointee type.
Write `Size::<T>(bytes)` and `NonZST::<T>()` for layout checks.
For a pointer count, use `InBound::<_>(p, n)` to distinguish it from
the slice form `InBound(slice, index)`.

### Migrating from 0.12.5

Version 0.12.6 changes the public checking API. Keep using `Tag::from_property`
to bind operands. For implemented tags, replace `check_bound` calls with the
[listed predicate](docs/reference.md#checks-by-declaration) on resolved values.
For example, replace `NonNull::check_bound(&args, ...)` with
`pointer(args.p).map(NonNull::check)`. Propagate missing evidence as
`None`. When a concrete verdict is needed in a solver, convert it to the
solver's boolean type after checking the evidence.

### Migrating from 0.12.4

Replace `TagArgs::from_property(property)` with `Tag::from_property(property)`.
Follow the method listed for the selected signature. For example, resolve
the allocation, element size and count before calling
`Allocated::check_elements(region, element_size, count)`.
The old `PropertyKind::WriteAccess` alias is removed.
Use `PropertyKind::Writable`.

## Reference

- [Origin of safety properties](docs/sp-origin.md)
- [Primitive safety properties](docs/primitive-sp.md)
- [Standard library contract files](contracts/)
- [Tag definitions and verification rules](docs/reference.md)
- [Integrating another verifier](docs/reference.md#using-the-rules-in-another-verifier)

## Inferring pointer types

A verifier using `bind::Signature::call` can infer the pointee type for
`Align`, `Allocated`, `InBound`, `Init`, `Typed`, `Writable`, `Deref`, `ValidPtr`, `Ptr2Ref`, `Ptr2RefUninit` and `Drop`.
For a parameter `p: *const u32`, `Align(p)` means `Align::<u32>(p)`.
Use `Allocated(p, n)` to supply a count while inferring the element type.
An explicit type takes precedence, so `Align::<u64>(p)` requests the alignment
of `u64`. If the host cannot determine the pointee, binding fails.
Use `InBound::<_>(p, n)` for a pointer with an inferred element type.
`InBound(slice, index)` selects a slice element or range.

With a raw pointer in Rust, use `safety_tags::spec::Align::check::<u64>(p)`
to check `Align::<u64>(p)` even when `p` points to another type.

## Loop alternatives

A loop invariant can hold through different alternatives on different visits.
Each tuple groups predicates that must hold together. For a nullable cursor,
write the following before the loop.

```rust,ignore
#[rapx::loops::invariant::any(
    Null(current),
    (Align(current), ValidPtr(current), Typed(current), Owning(current))
)]
while !current.is_null() { /* advance current */ }
```

The equivalent inline form is `#[rapx::loops::invariant(any(...))]`.
Both forms require at least two alternatives.
