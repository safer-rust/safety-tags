# Safety tags reference

## Tool namespaces

RAPx accepts both `safety::` and `rapx::` for contracts, loop annotations,
trait annotations and `verify`. Register the names you use on nightly Rust.
A crate can use either name alone or mix them as shown here.

```rust
#![feature(register_tool)]
#![register_tool(rapx, safety)]

#[rapx::verify]
#[safety::requires(NonNull(p))]
unsafe fn check_pointer(p: *const u8) {}
```

Keep the registered tool names distinct from imported procedural macro names.
For example, importing a macro crate as `safety` can make `safety::requires`
ambiguous. The stable Rust parser `syntax::parse_contract_attr` accepts both
prefixes without registering a tool. Its previous name `parse_rapx_attr`
remains available.

## Contract sources

[src/spec.rs](../src/spec.rs) declares tag signatures, roles and binding rules.
[declare.rs](../src/spec/declare.rs) generates the registry and marker types.
[signature.rs](../src/spec/signature.rs) resolves overloaded calls.
[src/spec/compound.rs](../src/spec/compound.rs) declares the built-in
compound tags.

Find a primitive's Rust methods under [src/spec](../src/spec) by converting
its name to snake case, for example [InBound](../src/spec/in_bound.rs),
[Init](../src/spec/init.rs) or [Alias](../src/spec/alias.rs). The shared helper
[`PropertyKind::addr_predicate`](../src/spec/helpers.rs) maps `Align`, `Null` and
`NonNull` to address predicates.
The [logic modules](../src/logic) supply operations and evidence
types that these methods can use with concrete values or symbolic terms.
[contracts](../contracts) contains the standard library API requirements, trait contracts,
type invariants and subsumption rules.
[src/json.rs](../src/json.rs) loads those JSON databases and normalizes arguments.
[safety-tags-syntax](../syntax/src/lib.rs) provides the grammar shared by the
macros and the runtime loader. [src/syntax/compound.rs](../src/syntax/compound.rs)
loads declarations and checks for cycles across registered definitions.
[src/syntax/expression.rs](../src/syntax/expression.rs) reads numeric operations, comparisons and
intervals directly from Rust syntax trees. For example,
`ValidNum(n, "[min(a, b), limit)")` means `min(a, b) <= n && n < limit`.

## From a declaration to a proof obligation

1. [syntax](../src/syntax.rs) and [loops](../src/syntax/loops.rs) read attributes. JSON
   entries use the same tags and expression syntax.
2. [bind](../src/bind.rs) matches arguments to signatures and builds conditions.
   [expand](../src/bind/expand.rs) expands compound tags and applies one-way implications
   such as `Init(p, T, n)` implying `Typed(p, T)`.
3. [ir](../src/ir.rs) represents the resulting places, expressions, properties
   and clauses. In `Property<T, D, R>`, the host supplies handles for types,
   definitions and regions. [invariants](../src/bind/invariants.rs) applies invariant
   templates to these handles.
4. RAPx supplies rustc name resolution, MIR locations, concrete types and
   lifetimes. For example, RAPx locates a loop and resolves its locals.
   [BindLoop](../src/bind/loops.rs) turns the resolved operands into properties.
   The verifier obtains memory facts from the VM and checks the obligations.
5. The [report renderer](../src/ir/render.rs) formats these properties. RAPx
   implements `ir::Names` to supply local, field and method names.

To combine existing tags, see [Defining a compound predicate](#defining-a-compound-predicate). For a new
primitive, start with a signature in [spec](../src/spec.rs). Map address checks in
`PropertyKind::addr_predicate`. For other primitives, implement the rule in Rust
in the appropriate [spec module](../src/spec) and connect the verifier's
operands through `native_check`.

Run `cargo +stable test -p safety-tags -p safety-tags-macros -p safety-tags-syntax` from the workspace
root. [The IR tests](../tests/ir.rs) use simple handles and need no rustc internals.

## Tags and value operations

A tag such as `NonNull(p)` is a predicate and can stand alone in a contract.
Value operations use lowercase names. A read such as `mem(slot)` must appear
inside a predicate, for example `NonNull(mem(slot))`. Other projections
include `unwrap_if_some(x)` and `iter(xs)`. The compound tag `Deref(p, T)`
asserts allocation and bounds.

Function attributes accept these equivalent forms. Address checks against
zero use the declared predicates. Ordered comparisons of addresses and
allocation bounds use the `ValidNum` binder.

| Tag | Inline predicate |
| --- | --- |
| `Null(p)` | `addr(p) == 0` |
| `NonNull(p)` | `addr(p) != 0` |
| `Align(p, T)` | `addr(p) % align_of(T) == 0` |
| `Size(T, n)` | `size_of(T) == n` |
| `ValidNum(n <= len)` | `n <= len` |

Tags and inline comparisons can also be mixed in a disjunction, for example
`#[rapx::requires::any(addr(p) == 0, Align(p, u32))]`. An unconstrained
pointer alone does not prove `Null(p)`. The address must equal zero on
every path reaching the check.

Snapshot comparisons have specific scopes. An inherited method can promise
`return = mem(self)@fn_entry`. A loop invariant can compare a current range
with its entry contents using `mem(x, 0..i) == mem(y, 0..i)@loop_entry`.
The range bounds and pointer types must match.
The verifier calls native Rust methods internally. Attributes can use
the public tag names and supported expression operators.

## Where to add a tag

Edit the `define_properties!` invocation in [src/spec.rs](../src/spec.rs).
Each signature names the entry point a verifier uses after binding.

```rust,ignore
NonNull(p: Target): Precond => predicate(NonNullArgs::check);
Allocated(p: Target, T: Ty, n: Expr = 1): Precond => intrinsic(AllocatedElementsArgs::check);
Typed(p: Target): Precond => check(TypedPointerEvidence<'_, T>);
```

- `predicate` evaluates resolved operands using a Rust predicate.
- `intrinsic` queries the verifier's memory, lifetime, type or resource model.
- `check` takes structured evidence for a semantic rule such as type validity.

Inspect `PropertySpec::checks` to see the category for each signature.
After binding, `NamedPropertyArgs::check_kind()` returns the selected
[`CheckKind`](../src/spec/signature.rs). A tool can support individual
signatures without implementing a global host interface.

Every overload shares the roles after the signature. The first role is the
default. For example, `Init` declares `Precond | Hazard | Option`.
Each signature ends with a semicolon. Implement the rule on the tag and
bind its operands in the corresponding `Args::check`. CI checks links to
these methods and compiles the adapters and integration tests. For example, [Init](../src/spec/init.rs)
combines integer bounds with evidence about writes.

| Attribute | Meaning |
| --- | --- |
| `#[rapx::requires(Init(p, T))]` | The caller must establish initialization. |
| `#[rapx::hazard(ValidString(bytes))]` | Subsequent mutation could invalidate UTF-8. |
| `#[rapx::ensures(Init(p, T))]` | The function promises initialization on return. |

Use `Option` only inside `any` alongside at least one other alternative.
For example, the following contract requires a successful alias check
when the verifier cannot prove that `T` implements `Copy`.

```rust,ignore
#[rapx::requires::any(Alias(src): Hazard, Trait(T, Copy): Option)]
```

In JSON, put `"kind": "option"` on the corresponding branch of `"any"`.
Both forms reject standalone options. All alternatives may be optional.

```rust,ignore
#[rapx::requires::any(Size(T, 0): Option, Trait(T, Copy): Option)]
```

Either property suffices. If neither can be proved, the group yields
`UNKNOWN` because these conditions need not cover every safe case.
A failed mandatory alternative can still produce `UNSOUND` in a mixed group.

An explicit role must be supported by every primitive it applies to.
Omitting the role preserves mixed roles within a compound tag.
An `ensures` clause separately promotes its guarantees to postconditions.
RAPx reports `UNKNOWN` for `Init` and `ValidString` hazards until it can prove
the required property at subsequent uses.

A function can then use `#[rapx::requires(Align(ptr, u32))]`. The declaration
generates a `PropertyKind` and its argument forms. The Rust method
`PropertyKind::addr_predicate` selects an [address comparison](../src/logic/predicate.rs)
for `Align`, `Null` and `NonNull`. RAPx uses the same comparison when assuming
and checking a contract. No runtime call is inserted.

RAPx checks at compile time that each declared tag has exactly one verification
path, either an address predicate or a native checker. The lookup functions still
recognize `TobeSpecified` in the standard library data. It maps to the internal
`PropertyKind::Unknown` and has no entry in `SPECS`.

## Overloading a tag

Write each overload as a complete declaration in `spec.rs`. Group the
signatures under one doc comment. Repeat the tag name and roles in the
same order. The macro groups signatures by the name of their argument
view or evidence type.

```rust,ignore
InBound(p: Target): Precond => intrinsic(InBoundPointerArgs::check);
InBound(slice: Target, index: Expr): Precond [index_access] => predicate(InBoundSliceArgs::check);
InBound(p: Target, T: Ty, count: Expr = 1): Precond => intrinsic(InBoundTypedPointerArgs::check);
```

Use `<Tag><Variant>Args::check` for direct methods. For example,
`InBoundSliceArgs::check` selects `InBoundArgs::Slice`. For evidence-based
rules use `<Tag><Variant>Evidence`. A Rust alias lets two forms share an
evidence layout while retaining distinct argument types.

After overload resolution, [InBound](../src/spec/in_bound.rs) treats the
`(Target, Expr)` form as a slice access, including range selections.
[SubsliceTransmute](../src/spec/subslice_transmute.rs) accepts two `Ty` operands
and resolves the element type of each slice.

Omitting the pointer count selects one
element. An explicit zero remains zero. A signature can declare one integer or boolean
default, including before a named allocator in `Allocated`.

| Call | Selected interpretation |
| --- | --- |
| `InBound(ptr, u32)` | Pointer bounds for the type `u32` |
| `InBound(slice, i)` | Slice bounds for the index value `i` |
| `InBound(ptr, u32, n)` | Pointer bounds for `n` elements |
| `Size(T, sized)` | Keyword form |
| `Size(T, n)` | Byte count expression |

`PropertySpec::select_form` matches arity and the argument roles supplied by
the caller. `select_call` handles keywords and named allocators and consults
the host for type and value names. Multiple matches are ambiguous regardless
of declaration order. RAPx checks the selected operands during binding.
Two signatures with identical roles cannot dispatch on distinct concrete
Rust types such as `u8` and `u32`.

A trailing `, ...` repeats the preceding parameter one or more times.
For example, `ContainNoType(T: Ty, excluded: Ident, ...)` requires a type
and at least one excluded name. `ValidNum(condition: Expr, ...)` requires
at least one condition. `ValidNum(a < b, b < c, c < d)` checks all three
comparisons. The interval spelling `ValidNum(n, "[0,len)")` is still accepted.
`ContainNoType(T, Rc, Cell)` checks each excluded type. The selected form
describes the minimum signature. Use `spec.roles(form, args.len())` to
iterate over the actual arguments, including the repeated ones.

## Bounds and allocation

[src/spec.rs](../src/spec.rs) lists the public signatures for
`InBound` and `Allocated`. [in_bound.rs](../src/spec/in_bound.rs) selects a rule for
each index shape and pointer direction. [allocated.rs](../src/spec/allocated.rs)
handles concrete offsets and checks coverage for subranges.
`Allocated(p, T, allocator = A)` inserts a count of one before `A`.

[Property::memory_access](../src/ir.rs) binds the element type and count for
`Allocated`, `Init`, `Typed` and pointer forms of `InBound`. Omitting the count
means one element. An explicit zero stays zero. If a supplied count cannot be
resolved, the access has no known extent. The caller and callee supply their
own operand resolution.

RAPx reads a scalar or range from MIR and supplies a `SliceSelection` to
`InBound::check_slice`. An element at `len` is out of bounds. A range starting at
`len` with no explicit end selects an empty slice. Inclusive ends are converted
to exclusive ends before the check. An exhausted inclusive iterator selects
`end + 1..end + 1`.

| Bound operands | Method | Condition |
| --- | --- | --- |
| Slice access | `InBound::check_slice` | Apply the same rule to a caller obligation and a callee assumption. |
| Unsigned index | `InBound::check_index` | `i < len` |
| Half-open range | `InBound::check_range` | `start <= end && end <= len` |
| Nonempty span with exclusive end | `InBound::check_nonempty_range` | `start < end && end <= len` |
| Prefix | `InBound::check_prefix` | `end <= len` |
| Forward movement | `InBound::check_forward` | `base <= p && p + extent <= limit` |
| Backward movement | `InBound::check_backward` | `base <= p - extent && p <= limit` |
| Known range and requested subrange | `Allocated::check_subrange` | The access fits within the supplied range in the same units. |
| Concrete unsigned offset | `Allocated::check_offset_range` | Adding the extent to the offset succeeds and the end fits. |

RAPx supplies the direction, element layout, pointer provenance and allocation
liveness. It handles zero-sized accesses and missing allocation facts before
requesting a coverage proof. Both the checker and the VM use the shared
methods for symbolic bounds.

### Querying the host memory model

The [`MemoryLogic` trait](../src/logic/formula.rs) extends `Logic` with the
operations used by built-in predicates. RAPx implements it on `VmExecutor`.
The host resolves a pointer once it has selected the relevant MIR value.

| Operation | Result |
| --- | --- |
| `d.allocation(p)` | An allocation identifier from pointer provenance, if available. |
| `d.addr(p)` | The address term, even when provenance is missing. |
| `d.alive(a)` | Whether the storage and its enclosing allocations are still live in the VM. |
| `d.base(a)` | The allocation's first byte address. |
| `d.size(a)` | Its byte extent, or `None` when unknown. |
| `d.end(a)` | The exclusive endpoint `base + size`, or `None` when unknown. |

`Allocated::check_subrange` checks spatial coverage after RAPx resolves the allocation
and storage evidence. `InBound::check_between` checks forward or backward movement
independently of storage lifetime. The separate `Alive` tag also checks
lifetime requirements such as outliving a return value.

Source contracts and [crate-local predicates](#crate-local-predicates) can
query the same facts. For example, `#[rapx::requires(size(allocation(ptr)) >= 2)]`
requires a total allocation size of at least two bytes. The remaining space
at an interior pointer can be smaller.

### Reading a built-in formula

[Allocated::check_interval](../src/spec/allocated.rs) checks a resolved
access against an allocation with an exclusive limit.

```rust
use safety_tags::spec::Allocated;

// Twelve bytes fit exactly in the last part of the allocation.
assert!(Allocated::check_interval(100, 104, 116, 116));
assert!(!Allocated::check_interval(100, 104, 117, 116));
```

For `Allocated(p, u32, 3)`, RAPx resolves the type, count and slice metadata
to get a twelve-byte access. `Allocated::check_subrange` computes the two
endpoints using mathematical integers and calls the generated
`Allocated::check_interval_with`. A Rust host with an offset and length can
use `Allocated::check_offset_range` to reject addition overflow.

### Checking a property

Use `Property::check` to check an expanded tree with ordinary Rust predicates.
The closure receives the selected signature and its bound operands.

```rust,ignore
let verdict = property.check(|request| match request {
    CheckRequest::NonNull(args) => args.check(address),
    CheckRequest::Allocated(AllocatedArgs::Elements(args)) =>
        args.check(size_of, eval_count, allocation),
    CheckRequest::NoPadding(args) => args.check_evidence(layout(args.t)?),
    _ => None,
});
```

For `Allocated(p, T, n)`, the library passes `T` to `size_of`, the
explicit count expression to `eval_count`, and `p` to `allocation`.
An omitted count uses the declared default. An unresolved count stays
unknown. The allocator overload also passes its allocator name to the
query. See [the reference adapter](../tests/check_requests.rs).

Return `None` for missing facts and unsupported forms. Any unresolved atom
makes the entire tree unresolved, even in a disjunction. The library handles
`Unreachable()` as false. Use `Property::conjunction` to combine a list of
properties or `CheckRequest::from_property` to inspect a single atom.

When migrating from 0.9, replace `property.check_with(logic, host)` with
`property.check_using(|| logic.truth(), callback)`. Move the relevant
`CheckHost` methods into the callback or call them as local helpers. Match
the signature before resolving its evidence. Use `TypedEvidence` in place
of the old `TypedFacts` alias.

For symbolic terms, use `Property::check_using`. Supply a true term and a
closure that builds the condition for each supported request. The library
combines these conditions using `&`, `|` and `!`. The verifier proves the
result under the entry premises and path constraints.

```rust,ignore
let condition = property.check_using(|| logic.truth(), |request| match request {
    CheckRequest::InBound(InBoundArgs::Slice(args)) => {
        Some(InBound::check_slice(logic, &selection(args.index)?, &slice_len(args.slice)?))
    }
    _ => None,
});
```

The `[index_access]` lowering recovers the slice and index from a combined
IR expression. Use a tag's symbolic formula for solver terms. For
evidence-based checks, `args.check_symbolic(logic, evidence)` lifts a known
verdict into the solver's boolean algebra.

In [`Logic`](../src/logic/formula.rs), `Int` denotes the verifier's integer term.
`Align` needs `Logic::remainder` and `ValidString` needs `Logic::utf8_valid`.
Both default to `None`. `T`, `D` and `R` identify types, definitions and regions.
An ambiguous signature, `TobeSpecified` or a verifier-internal obligation
has no public check request.

#### Symbolic storage conditions

For symbolic storage, call `AllocatedEvidence::check_symbolic` or
`InitEvidence::check_symbolic` with the verifier's logic.
Use `bool` for known storage facts. When storage depends on the execution
path, use `EvidenceBool<L::Bool>` as the evidence parameter `B`.
Supply `EvidenceBool::Symbolic(condition)` for a pending proof or
`EvidenceBool::Known(value)` for an established fact. Return `None` when
the host cannot determine the fact or build a condition.

- `AllocatedEvidence::storage_accepted` must hold together with byte coverage.
- `InitEvidence::live` must hold unless the slot is `MaybeUninit`. The
  initialized prefix must cover the access in either case.

The host supplies allocation identity and storage evidence. The Kani and
Verus index examples only resolve `ValidNum` and `IndexInBound`.
A memory adapter must also preserve mathematical range arithmetic when
translating the generated conditions to machine integers.

#### Checking the same function with three verifiers

The [RAPx](../demo/rapx/src/lib.rs), [Kani](../demo/kani/range.rs) and
[Verus](../demo/verus/range.rs) examples each declare both
`#[safety::requires(ValidNum(len > 0))]` and
`#[safety::ensures(IndexInBound(index, len) if return)]`.
RAPx reads these attributes directly. The [Kani harness](../demo/kani/proof.rs)
calls `ValidNum::check` and `IndexInBound::check_index` explicitly. Changes to
the annotations require a corresponding change to the harness. The
[Verus adapter](../demo/verus/adapter/lib.rs) inserts the expression from
`IndexInBound::index_expr` into a native specification. The separate
[Kani harnesses](../demo/kani/proof.rs) and [Verus proofs](../demo/verus/memory.rs)
check memory predicates with explicitly supplied operands.

#### Checks by declaration

| Declaration | Method or evidence type | Required inputs |
| --- | --- | --- |
| `Alias(p)` | `AliasEvidence` | Read, copy, ownership transfer or live borrow evidence |
| `Align(p, T)` | `AlignArgs::check` | Address of `args.p` and positive alignment of `args.t` |
| `Alive(p)` | `AliveStorageArgs::check` | Dangling and storage facts for `args.p` |
| `Alive(p, lifetime)` | `AliveLifetimeArgs::check` | Storage facts and whether the source outlives the requested lifetime |
| `Allocated(p)` | `AllocatedPointerArgs::check` | Inferred access size in bytes and a provenance-aware `Allocation` query |
| `Allocated(p, T[, n])` | `AllocatedElementsArgs::check` | Element size, explicit count evaluator and allocation query |
| `Allocated(p, T[, n], allocator)` | `AllocatedAllocatorArgs::check` | Same inputs with an allocation query that checks the named allocator |
| `AtomicUpdate(T)` | `AtomicUpdateArgs::check` | Unsynchronized fields, atomic updates and plain writes |
| `ContainNoType(T, excluded, ...)` | `ContainNoTypeArgs::check` | Whether any excluded type occurs, including nested fields |
| `InBound(p)` | `InBoundPointerArgs::check` | Allocation size, pointer offset, byte extent and direction |
| `InBound(p, T[, count])` | `InBoundTypedPointerArgs::check` | Same region facts, with extent computed from the type and count |
| `InBound(slice, index)` | `InBoundSliceArgs::check` | Element or range selection and slice length |
| `IndexInBound(index, len)` | `IndexInBoundArgs::check` | Element or normalized half-open range and length |
| `IndicesDisjoint(left, right)` | `IndicesDisjointArgs::check` | Two ranges in the same index domain, with exclusive ends |
| `IndicesInBound(indices, len)` | `IndicesInBoundArgs::check` | Every selection in the array and the indexed slice length |
| `Init(p)` | `InitPointerArgs::check` | Liveness, slot kind, initialized prefix, offset and inferred count in the same unit |
| `Init(p, T[, n])` | `InitElementsArgs::check` | Prefix valid for `T` and the requested element range |
| `NoInternalMut(T)` | `NoInternalMutArgs::check` | Plain writes and atomic updates |
| `NoPadding(T)` | `NoPaddingEvidence` | Scalar, field layout or array element facts |
| `NoRawPtr(T)` | `NoRawPtrArgs::check` | Whether the type contains a raw pointer |
| `NonNull(p)` | `NonNullArgs::check` | Address of `args.p` |
| `NonOverlap(indices)` | `NonOverlapIndicesArgs::check` | All index ranges or all reference ranges as (address, byte length) pairs |
| `NonOverlap(left, right)` | `NonOverlapPointersArgs::check` | Both addresses and their inferred byte extents |
| `NonOverlap(left, right, T)` | `NonOverlapTypedPointersArgs::check` | Both addresses and the size of `T` |
| `NonOverlap(left, right, T, n)` | `NonOverlapElementsArgs::check` | Both addresses, the size of `T` and the element count |
| `NonVolatile(p[, T, n])` | `NonVolatileArgs::check` | Volatility of the requested range |
| `Null(p)` | `NullArgs::check` | Address of `args.p` |
| `Opened(fd)` | `OpenedArgs::check` | Descriptor sign and known open state |
| `Owning(p)` | `OwningPointerEvidence` | Storage, origin and competing owners |
| `Owning(p, T)` | `OwningTypedPointerEvidence` | Ownership facts for the specified pointee type |
| `Owning(p, T, n)` | `OwningElementsEvidence` | Ownership facts for the requested elements |
| `Pinned(p, lifetime)` | `PinnedArgs::check` | Nullness and address stability for the requested lifetime |
| `PtrFrom(p, T)` | `PtrFromEvidence` | Matching transfer shares and whether the operation reconstructs an owner |
| `RefSend(T)` | `RefSendArgs::check` | Whether any shared mutation is unsynchronized |
| `Size(T, sizedness)` | `SizeSizednessArgs::check` | Known byte size and whether the type is dynamically sized |
| `Size(T, bytes)` | `SizeBytesArgs::check` | Actual and expected byte counts |
| `SliceOffset(result, slice, index)` | `SliceOffsetArgs::check` | Addresses in the same allocation, normalized start, element stride and result shape |
| `SubsliceTransmute(From, To)` | `SubsliceTransmuteEvidence` | Element types, licensed destination, SIMD relation, layouts and bit validity |
| `Trait(T, bound)` | `TraitEvidence` | Copy, Sized and declared bound facts |
| `Typed(p)` | `TypedPointerEvidence` | [TypedEvidence](../src/spec/typed.rs) for the inferred pointee |
| `Typed(p, T[, n])` | `TypedElementsEvidence` | Type evidence for the requested elements of `T` |
| `UniInternalMut(T)` | `UniInternalMutEvidence` | Plain writes, atomic updates and clonability |
| `Unreachable()` | `UnreachableArgs::check` | No operands. The property tree supplies false automatically. |
| `Unwrap(value, variant)` | `UnwrapArgs::check` | Actual discriminant of `args.value` and expected discriminant of `args.variant` |
| `ValidCString(p)` | `ValidCStringScanArgs::check` | Readable prefix through the first NUL |
| `ValidCString(p, n[, with_nul])` | `ValidCStringBytesArgs::check` | Complete requested byte sequence |
| `ValidNum(condition, ...)` | `ValidNumArgs::check` | A resolver for each lowered comparison in declaration order |
| `ValidString(p)` | `ValidStringIteratorArgs::check` | Complete byte sequence in iterator order |
| `ValidString(p, T, n)` | `ValidStringBytesArgs::check` | Complete byte sequence in address order |
| `ValidTransmute(From, To)` | `ValidTransmuteEvidence` | Type identity, layouts and allowed bit patterns |

Normalize inclusive ranges before using `IndexInBoundArgs::check`. If a range must
advance, use `IndexInBound::check_nonempty_range` on the normalized endpoints.

The [incomplete checks](../src/spec/todo.rs) depend on the host's evidence.
RAPx currently assumes `NonVolatile`. The `NonVolatileArgs::check` method
returns `None` when the access's volatility is unknown.

For `ValidNum`, evaluate each side with the
source type's arithmetic semantics. Set `ComparisonOperands::exclusive_end`
only when the left operand represents a range's exclusive end. In that
case `index < len` checks `end <= len`.
For strings, supply exactly the requested bytes, returning `None` if a
length or a required byte cannot be resolved.

For array checks, return `None` when any selection is unresolved. Only an
empty array can supply an empty list. A missing `IndexRange::end` denotes
the end of the slice. Use `IndicesDisjoint::check_opaque` directly when
the host models overlap in both directions without concrete ranges.

For `SliceOffset`, return `None` if a common allocation cannot be established.
Use `SliceShape::Thin` only for a known thin result. A slice requires both
the actual and expected lengths. Bounds are checked separately.

`AliveLifetimeArgs::lifetime` is a `LifetimeArg::Region` or
`LifetimeArg::Named`. If its relation
to the source is unknown, return `None` from the outlives query. Live storage alone cannot
establish the requested lifetime.

The verifier handles zero-sized accesses, concrete offsets, typed storage
and recorded subranges separately. A known dead allocation fails the rule
even if its size is unknown. A live allocation with an unknown extent
needs independent evidence of coverage.

The [index predicates](../src/spec/index_in_bound.rs) define the concrete
and symbolic comparisons together. For `InBound(slice, i)`, both the caller
and callee pass a `SliceSelection` to `InBound::check_slice`. It chooses
`check_index`, `check_range` or `check_prefix` for the selected shape. For
pointer movement, `InBound::check_within` and `InBound::check_between` use the same
directional rules. The limit is the exclusive allocation endpoint.

Use [`Logic`](../src/logic/formula.rs) operations for comparisons and arithmetic.
Combine `D::Bool` terms with `&` and `|`. Rust control flow can select a
branch when the verifier already has a concrete fact.
The RAPx VM builds Z3 expressions. A concrete
`alive(a)` guard can decide the result before the endpoint is queried.

`Allocated::check_subrange` checks
`range_start <= access_start && access_start <= access_end && access_end <= range_end`.
The middle comparison rejects a negative access length.
When the allocation size is unknown, RAPx looks for a recorded subrange.
Without sufficient evidence, the range check returns `UNKNOWN`.
For a crate-local predicate, use `pred!` and call `Allocated` or `InBound`
to obtain the corresponding checks.

## Slice index contracts

A third-party backend can implement [`SliceLogic`](../src/logic/slice.rs) over
its concrete values or symbolic terms. Supply mathematical integers so that
an inclusive end at `usize::MAX` can advance by one without wrapping.
`slice::normalize` reads the operands listed by `SliceIndexKind` and returns
a scalar index or a half-open range. For example, the operands of `2..=4`
are `[2, 4]`, and the resulting selection starts at 2 and has length 3.

Use `InBound::check_slice` to check that selection and `slice::output_len` to
compute its expected metadata. A missing operand makes normalization
unresolved. An explicitly open end such as `2..` needs the input length
only when computing the output length. A missing length cannot justify
treating a slice result as a thin pointer.

For an iterator-backed inclusive range, pass its exhaustion flag as the
third operand. An exhausted iterator selects an empty tail for access.
`slice::stored_bounds` ignores that flag when comparing stored indices for
disjointness.

`IndexInBound::check_range` checks a normalized span. An exclusive range can be
empty at the end of the slice. Scalars and inclusive ranges must advance.
`IndicesInBound::check_prefix` checks the prefix against the array capacity and
`IndicesInBound::check_member` bounds each quantified position. RAPx expands small
arrays or quantifies the element checks. `IndicesDisjoint::check_ranges` uses the
same index overlap rule as `NonOverlap`. For opaque indices, both
orientations of the overlap relation must be false.

[`InBound::check_slice_span`](../src/spec/in_bound.rs) checks that a selection fits in the input
slice. It measures `offset`, `count` and `slice_len` in elements, even for
zero-sized types. At `offset = slice_len = 4`, `count = Some(0)` selects a
valid empty slice. The same offset is invalid for `count = None`, which
selects one element.

`SliceOffset::check_condition` requires evidence that the returned pointer and the
input share an allocation. The expected address is the input address plus
the start index times the element size. A slice result also carries the
normalized range length in elements, even when the stride is zero. Unknown
provenance or missing slice metadata leaves the proof unresolved. Only
`SliceResult::Thin` uses the address-only comparison. Index validity is
a separate `InBound` obligation.

RAPx uses the same element address and range length formulas to model
calls and to check implementations. At a return, it checks the actual
result against the formula without applying the postcondition first.

A result of length zero matches an empty range but fails for `1..3`.
To check such a counterexample, RAPx fixes the selected start, selected
length, input length and available generic element size. It checks that
the input is feasible and asks whether any matching result remains possible
on this path. The returned address and length stay free of model bindings.
An unresolved result can therefore remain `UNKNOWN`.

## Using the rules in another verifier

The verifier resolves operands, collects facts from its execution state and
proves symbolic expressions. The property implementation decides how facts
combine, which evidence takes precedence and when to query more facts.

If your tool already knows the operands, call the Rust predicates directly.
These examples need no implementation of `Logic`.

```rust
use safety_tags::spec::{IndexInBound, Init, NonOverlap};

assert!(IndexInBound::check_index(3, 4));
assert!(Init::check_elements(4, 2, 2)); // [2, 4) in a known initialized prefix
assert!(NonOverlap::check_bytes(100, 4, 104, 8));
```

For `Allocated::check_bytes(pointer, bytes, lookup)`, the verifier supplies
a lookup from the pointer to [allocation information](../src/intrinsic.rs).
Preserve provenance and any allocator constraint. For `Init`, establish
storage validity and the element type before checking prefix coverage.
A byte interval of length zero cannot overlap another byte interval.
For slice indices use `NonOverlap::indices_overlap` instead. An empty index
range strictly inside another index range still intersects it.

For symbolic operands, use the corresponding formula builders or generate
Rust expressions for a specification backend. Supply side-effect-free
operands with the correct integer domain. The [order predicates](../src/spec/helpers.rs)
generate all three forms from the same comparisons. For a whole property
tree, use [the dispatcher](#checking-a-property).

Use `check` for a primary verdict and `check_*` for a specific obligation.
Formula builders and operand resolvers have descriptive names such as
`InBound::check_range` and `ValidStringArgs::input`.

Concrete checks that return `Option<bool>` use `Some(true)` for a
successful check, `Some(false)` for a failed check and `None` for missing
evidence. For a partial check, continue with the remaining obligations.
A successful storage check alone does not establish bounds or initialization.

| Operation | Rule | Evidence supplied by the verifier |
| --- | --- | --- |
| Access tracked storage | `Allocated::check_storage`, `Init::check_storage` | Storage liveness, slot type and parameter origin where applicable |
| Check current storage liveness | `Alive::check` | Dangling flag and storage liveness evidence |
| Check an explicit or return lifetime | `Alive::check_lifetime` | Source region lookup, required region and outlives relation |
| Access a typed value | `Typed::check` | `TypedEvidence` with the requested type, element count, byte extent and queries for storage, fields, alignment and sizes |
| Inspect slot initialization | `Init::check_maybe_uninit` | Complete byte writes and unwritten origins |
| Validate a byte range | `ValidString::check_range`, `ValidCString::check_range` | Liveness, byte order for UTF-8 or recorded contracts for C strings |
| Reduce a SIMD mask | `ValidNum::mask_lane` | Lane value and the all-ones value in its integer representation |

Formula builders use the caller's `Logic` implementation. For example,
`ValidNum::mask_lane` yields a boolean for concrete integers or a constraint
for symbolic integers. The host decides how to prove the constraint.

## Typed ranges

For `Typed(p, T, n)`, classify `n` using constants and facts proved on the
current path. Use `ElementCount::Zero` for an empty selection, `One` for a
single element, `Many` for at least two elements, and `Unknown` if the path
does not determine a category. A zero byte length alone cannot establish an
empty selection because `T` may have zero size.

Keep any exact count proved on the path when computing the byte extent.
For a tracked range with multiple or an unknown number of elements, supply
`symbolic_range` when the extent or offset is symbolic. Return `Some(true)`
if the range always fits, `Some(false)` if it always exceeds the bounds, and
`None` if coverage is unresolved.

The `fields` query supplies a direct projection or the declared field types,
wrapper identities and byte offsets of a struct. `Typed::check_fields` uses
storage initialization for a single `ManuallyDrop<T>` or `UnsafeCell<T>`
payload. For several elements, `Typed::check_field_range` requires a direct
type match at each offset without gaps. Union offsets alone cannot establish
which field is initialized.

## Ownership evidence

[Owning::check](../src/spec/owning.rs) rejects dead allocations
before consulting a container's element ownership contract. For ordinary
live allocations its final callback supplies `(Ownership, competing_owner)`.
A competing owner overrides a declaration. Without a competing owner or
evidence of ownership, the result is `None`.

A Rust method can query a solver through a callback. For example, RAPx
supplies the overlap check to `Alias::check_borrow`, which combines the result
with borrow evidence.

## Initialization, type evidence and disjointness

[Init::check_established_prefix](../src/spec/init.rs) requires a nonnegative
count and uses the same upper bounds as the concrete Rust predicate.
An absent prefix supplies zero initialized elements for this check.

```rust
use safety_tags::spec::Init;

assert!(Init::check_prefix_bounds(8, 3, 3));
assert!(!Init::check_prefix_bounds(8, 4, 3));
```

Here the presence of a prefix is known at verification time. Its length
can be symbolic. For example, a buffer of length eight with three elements
known initialized permits a request for three elements. With no prefix
evidence, this rule can prove only a request for zero elements.

- `Init::check_prefix` checks that the requested elements fit in an initialized
  prefix. `Init::check_at_byte` also requires a whole-element offset. Loop
  assumptions use `Init::check_prefix_len`. Proof obligations use
  `Init::check_established_prefix` to require a matching typed prefix for a
  nonempty request.
- `Typed::check` checks the concrete extent before consulting recorded facts.
  A matching field with known initialization decides the check before any
  reinterpretation. Equal sizes alone cannot establish type validity.
  Unknown sizes remain unresolved. A mismatch of nonzero sizes can refute a
  tracked access. A wrapper size alone cannot refute an untracked pointer.
  Use `Typed::check_maybe_uninit` for the payload obligation alone.
- `NonOverlap::check_distinct_roots` requires two known and different allocation
  roots. Otherwise `NonOverlap::check_regions` and `NonOverlap::check_elements` check
  memory ranges. Empty memory regions are disjoint. For slice indices,
  `NonOverlap::check_index_overlap` counts an empty range strictly inside another
  range as an intersection.

RAPx tracks writes, resolves types and projections, and constructs the pairs
to check. [src/logic/formula.rs](../src/logic/formula.rs) supplies the shared arithmetic
interface and conversion from elements to bytes.

## Numeric and layout rules

[Size::bytes](../src/spec/size.rs) compares an exact layout with the requested byte count.
`Size::check_fields` rejects counts smaller than any known field.
The historical `Size(T, sized)` spelling requires a known nonzero size.
A zero-sized type can implement Rust's `Sized` trait. Missing layout information
does not establish either zero size or dynamic sizing.

[ValidNum](../src/spec/valid_num.rs) uses [numeric](../src/logic/numeric.rs), which defines the six `ValidNum` relations and
their spelling. When the left operand is a range represented by its exclusive
end, `index < capacity` becomes `end <= capacity`.

`NoPadding::check_fields` and `NoPadding::check_array` check layouts supplied recursively
by RAPx. [src/logic/layout.rs](../src/logic/layout.rs) defines the representation evidence. An empty array contains no padding bytes.
`ValidTransmute(T, U)` requires equal sizes and every valid representation of a
single `T` to be valid for `U`. For example,
every valid `bool` fits in a `u8`, while a `u8` can contain an invalid `bool`.
Unknown layouts and unsupported representations can leave the result
undecided. Identity conversions need no concrete layout.

`SubsliceTransmute([T], [U])` checks the validity of chunks of `size_of::<U>()`
bytes from a source slice. The element sizes may differ. For example,
`align_to` can group four `u32` elements into a `Simd<u32, 4>` value.
Alignment and the handling of prefix and suffix elements are separate obligations.
`SubsliceTransmute::check` recognizes a matching allocation contract, equal
element types and matching SIMD lanes. Its general rule requires nonzero
element sizes and a destination that accepts every bit pattern.

## Types and control flow

[Trait::check](../src/spec/trait.rs) uses compiler evidence for `Copy`, `Sized` and declared bounds.
`ContainNoType`, `NoRawPtr` and `RefSend` use three possible structural
findings. An unresolved generic component keeps the result unknown unless
a forbidden component has already been found. `NoInternalMut`,
`UniInternalMut` and `AtomicUpdate` combine evidence about writes, atomic
operations, synchronization and cloning.

`Unwrap(value, Some)` compares the enum discriminant with the value rustc
assigns to the named variant. `Unreachable()` requires an infeasible path.
`ValidNum::all` combines comparisons and rejects empty input.

## Byte strings

[src/spec.rs](../src/spec.rs) declares the input forms.
[ValidCString](../src/spec/valid_c_string.rs) and [ValidString](../src/spec/valid_string.rs) check ranges and select the evidence to reuse. [src/logic/strings.rs](../src/logic/strings.rs) implements
UTF-8 decoding and C string termination for concrete bytes and symbolic terms.

Implement `Logic::utf8_valid` with a native predicate over the entire sequence,
including the last byte, or delegate to the reference decoder as RAPx does.
The decoder requires `ByteLogic` and cloneable, negatable boolean terms.

```rust,ignore
fn utf8_valid(&self, bytes: &[Self::Int]) -> Option<Self::Bool> {
    Some(safety_tags::strings::valid_utf8(self, bytes))
}
```

The checker and VM use `ValidCStringArgs::input` for the termination mode and
`ValidStringArgs::input` for iterator or byte-count selection.
An unresolved length leaves the obligation open.

| Contract | Required bytes |
| --- | --- |
| `ValidString(iter)` | Bytes in iteration order form a complete UTF-8 sequence. |
| `ValidString(p, u8, n)` | The selected bytes form complete UTF-8 sequences. |
| `ValidCString(p)` | Scanning from `p` reaches a NUL. Bytes after it are irrelevant. |
| `ValidCString(p, n)` | The range contains exactly one NUL at offset `n - 1`. |
| `ValidCString(p, n, with_nul = false)` | None of the selected bytes are NUL. An empty payload is allowed. |

With a length, omitting `with_nul` is equivalent to writing
`ValidCString(p, n, with_nul = true)`. A positional boolean literal is
also accepted. Existing `ValidCStr` annotations remain valid.

Use `with_nul = false` for `CString::from_vec_unchecked`, which appends
a terminator. Use `with_nul = true` for `CString::from_vec_with_nul_unchecked`,
which expects an existing terminator.

A C string can contain non-UTF-8 bytes. An empty UTF-8 range is valid.
An exact C string needs at least one byte for its terminator. RAPx tracks
the start and length of trusted ranges and clears that evidence on writes.

For example, `ValidCString(p, 3)` proves that the first two bytes contain
no NUL. Starting at the second byte gives an exact two-byte string with
the same terminator. A pointer scan alone supplies no exact length.
A UTF-8 subrange can cut through a character, so `ValidString` reuses
evidence only for the same forward byte range.

## Lifetime and ownership rules

[src/spec.rs](../src/spec.rs) declares the ownership tags.
[Owning](../src/spec/owning.rs) evaluates ownership evidence, while RAPx identifies competing owners.
[PtrFrom](../src/spec/ptr_from.rs) matches transfer records.
[src/logic/ownership.rs](../src/logic/ownership.rs) defines the evidence types.

- [Alive](../src/spec/alive.rs) checks liveness. `Alive(p, 'a)` also requires the source lifetime
  to cover `'a`. The lifetime is independent of a value parameter named `a`.
- `Owning::check` uses ownership evidence, including whether RAPx found another
  live owner of the same allocation.
- `PtrFrom::matching_shares` matches the allocation root and owner type.
  `PtrFrom::check` checks transfer evidence for owner reconstruction.
- `Alias(p)` names the source of an aliasing hazard. For example, use
  `Alias(src)` for `dst.copy_from(src, count)` and `Alias(self)` for
  `self.copy_to(dst, count)`. RAPx uses the operation and live references
  to check the hazard. [`Alias::check_borrow`](../src/spec/alias.rs) compares the new
  [`ReferenceView`](../src/spec/alias.rs) with each live view. Different
  allocations, two shared views, disjoint ranges, and proven compatible
  reborrows yield `AliasResult::NoConflict`. An incompatible pair that
  can overlap yields `Conflict`. Insufficient evidence yields `Unknown`.
  A conflict takes precedence over an unknown result for another pair.
  For a read, call `Alias::check_read` with a lazy `ReadEffect` query.
  For a memory copy, call `Alias::check_copy`. Both accept a declared
  source hazard or a `Copy` pointee. Otherwise a read consults its effect
  and a copy yields `Unknown`.
  For ownership reconstruction, pass a `TransferEffect` to
  `Alias::check_ownership_transfer`. A pre-existing view, later raw access
  or passing the old pointer to another call yields `Conflict`. Use
  `Unknown` when the source cannot be tracked.

RAPx identifies live references and owners in MIR, resolves lifetime bounds
with rustc and queries byte overlap only when the rule needs it.

## Resources and write permissions

- `Opened(fd)` rejects a provably negative signed Unix descriptor.
  The VM has no descriptor table, so a nonnegative number leaves the
  open state unknown.
- `Pinned(p, 'a)` rejects a provably null raw pointer. The VM lacks
  movement history for the lifetime, so a non-null address alone leaves
  the result unknown.
- `NonVolatile::check_nothing()` always returns `true`. RAPx uses this
  placeholder until it can track volatile accesses. A passing result for
  this property represents an assumption.
- RAPx synthesizes `WriteAccess` internally. A nonempty write requires a
  writable pointer and permission from every enclosing shared borrow.
  A definite denial overrides an unresolved scope.

## Defining a compound predicate

Both `define_compounds!` and `pred!` accept tag calls, inline comparisons and
nested `&&` and `||` expressions. For example, the predicate catalog maps
`addr(p) != 0` to `NonNull(p)` and `addr(p) % align_of(T) == 0` to `Align(p, T)`.
Parameter roles are optional. When specified, use `Ptr`, `Ty`, `Expr` or `Ident`.
Within one block, tag names must be unique and required parameters must
precede optional ones. The return type is always boolean. You may omit
`-> bool` for compatibility with earlier declarations.

Use `?` to omit an argument from nested calls, or `= 1` to supply a value.
Only trailing `Expr` parameters accept defaults, which must be unsuffixed
nonnegative integer literals. An explicit zero overrides the default.
If every leaf in a group is omitted, the group disappears from both the
obligations and the report. A leaf that reaches the binder must produce at
least one property. An empty binding returns an error.

A body may start with immutable `let` bindings followed by one boolean
expression. Each binding can use parameters and earlier bindings. Names
cannot be reused. The parser substitutes these expressions before expanding
tags, so only operations supported by the contract language are available.

### Built-in tags

Add a declaration to `define_compounds!` in
[src/spec/compound.rs](../src/spec/compound.rs). For example, `ValidPtr(src, T)`
expands to `NonNull(src) && (Size(T, 0) || Deref(src, T, 1))`.
With `ValidPtr(src)`, the omitted type leaves a gap before the count.
Expansion keeps the shorter form `NonNull(src) && Deref(src)`.

```rust,ignore
ValidPtr(p: Ptr, T: Ty?, n: Expr = 1) -> bool {
    NonNull(p) && (Size(T, 0) || Deref(p, T, n))
}
```

The macro builds the boolean tree and records positional parameter references
at compile time. The registry loads those definitions directly. Expressions
inside arguments, such as `layout.size()`, are parsed and bound when the
compound expands. RAPx uses `spec.expand(args, bind, warn, display)` to bind
the leaves and retain the original call for reporting. Default arguments
are inserted during binding and omitted from the displayed call.
The public `compound::STD_PROPERTIES` constant exposes the
generated source text for tooling.

Both the macro and the runtime parser store the resolved declaration in
`CompoundSpec(Declaration<String>)`. Field reads such as `spec.params` and
calls to `spec.expand` work directly on the wrapper. Callers upgrading from
0.8.82 pass a fourth argument, `display(role, expr)`, to format each supplied
operand. The returned properties already carry their origin.
Use `property.contract_call(names)` for the call with contract roles.
Reports no longer generate separate explanations or store them in
`PropertySpec` or `ContractOrigin`. If you previously
constructed or destructured `CompoundSpec { ... }`, use
`CompoundSpec(Declaration { ... })` with both names imported from
`safety_tags::compound`. Set `defaults: vec![]` for declarations
without defaults. Use `spec.0` to mutate or move declaration fields.

### Crate-local predicates

For a definition local to a crate, depend on `safety-tags` alone. An unqualified
`pred!(Readable(...))` emits `rapx::def_property`. With only `safety` registered,
write `pred!(safety::Readable(...))` to emit `safety::def_property`. The predicate
name in contracts remains `Readable` in either case.

```rust
#![feature(register_tool)]
#![register_tool(rapx)]

use safety_tags::pred;

pred!(Readable(p: Ptr, T: Ty, n: Expr = 1) -> bool {
    let a = addr(p);
    a != 0 && a % align_of(T) == 0 && Allocated(p, T, n) && Init(p, T, n)
});
```

Use `#[rapx::requires(Readable(ptr, u8))]` for one byte or
`#[rapx::requires(Readable(ptr, u8, len))]` for an explicit count.
The macro checks the declaration syntax at compile time. RAPx resolves the
predicate names and expands the definition during analysis.

For a sized element type and an unsigned count, a predicate can query
allocation metadata directly.

```rust,ignore
pred!(Covered(p: Ptr, T: Ty, n: Expr = 1) -> bool {
    let a = allocation(p);
    alive(a) && base(a) <= addr(p) && addr(p) + size_of(T) * n <= end(a)
});
```

`Covered(ptr, u8, 3)` checks whether three bytes starting at `ptr` fit in
live storage. The exclusive end is `base(a) + size(a)`. RAPx obtains the
allocation from pointer provenance. Missing provenance or an unknown
endpoint can leave the obligation `UNKNOWN`. The boolean query `alive(a)`
checks storage liveness at this point. The tag `Alive` supports additional
lifetime requirements.

This example requires a live allocation even for zero bytes. Use the
built-in `Allocated` tag for its zero-size rules, dynamically sized objects,
allocator selection and recorded subrange evidence.

## Parsing attributes

- [src/syntax.rs](../src/syntax.rs) parses property calls, conditional postconditions
  and inherited method snapshots.
- [src/syntax/loops.rs](../src/syntax/loops.rs) parses loop clauses and `@loop_entry` snapshots.

From the workspace root, run `cargo +stable test -p safety-tags` to exercise
the public API or `cargo +stable doc -p safety-tags --no-deps` to build its reference.
