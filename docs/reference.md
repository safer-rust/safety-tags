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
[The declaration macro](../macros/src/check_requests.rs) generates the registry, marker types and typed check requests.
[signature.rs](../src/spec/signature.rs) resolves overloaded calls.
[src/spec/compound.rs](../src/spec/compound.rs) declares the built-in
compound tags.

Follow each signature’s check method link in the generated API documentation
to find its implementation. Most tags have a dedicated [module](../src/spec).
[Address checks](../src/spec/address.rs) group `Align`, `Null` and `NonNull`.
[Type containment](../src/spec/contain_no_type.rs) covers `ContainNoType` and
`NoRawPtr`. [Incomplete checks](../src/spec/todo.rs) share a separate module.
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
   such as `Init::<T>(p, n)` implying `Typed::<T>(p, n)`.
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

To combine existing tags, see [Defining a compound predicate](#defining-a-compound-predicate). For a new primitive,
see [Where to add a tag](#where-to-add-a-tag).

Run `cargo +stable test -p safety-tags -p safety-tags-macros -p safety-tags-syntax` from the workspace
root. [The IR tests](../tests/ir.rs) use simple handles and need no rustc internals.

## Tags and value operations

A tag such as `NonNull(p)` is a predicate and can stand alone in a contract.
Value operations use lowercase names. A read such as `mem(slot)` must appear
inside a predicate, for example `NonNull(mem(slot))`. Other projections
include `iter(xs)`, `x.unwrap_if_some()` for `Option`, and `x.unwrap_if_ok()`
for `Result`. These last two operations select the value in `Some` or `Ok`.
For example, `NonNull(return.unwrap_if_ok())` requires a non-null pointer on
success. The property holds vacuously on `Err`. Similarly,
`Align(head.unwrap_if_some())` applies only when `head` is `Some`.
Neither projection calls Rust's `unwrap()`.

An `ensures` condition can use `is_some()`, `is_none()`, `is_ok()`, or `is_err()`.
For example, `#[rapx::ensures(NonNull(p) if return.is_ok())]` constrains
`p` only on success. A guard on an argument such as `if x.result.is_err()`
uses its entry value. A guard on `return` uses the result at function exit.

The compound tag `Deref::<T>(p)`
asserts allocation and bounds.

Function attributes accept these equivalent forms. Address checks against
zero use the declared predicates. Ordered comparisons of addresses and
allocation bounds use the `ValidNum` binder.

| Tag | Inline predicate |
| --- | --- |
| `Null(p)` | `p.addr() == 0` |
| `NonNull(p)` | `p.addr() != 0` |
| `Align::<T>(p)` | `p.addr() % align_of(T) == 0` |
| `Align(p, layout.align())` | `p.addr() % layout.align() == 0` |
| `Size::<T>(n)` | `size_of(T) == n` |
| `ValidNum(n <= len)` | `n <= len` |

In function contracts, `Align(p)` infers the pointee type. A type argument
such as `Align::<u32>(p)` selects that type’s alignment. A numeric argument
specifies a byte alignment. For example, `Align(return.unwrap_if_ok(), layout.align())`
checks the requested alignment on successful allocation. The divisor must
be provably nonzero.

Tags and inline comparisons can also be mixed in a disjunction, for example
`#[rapx::requires::any(p.addr() == 0, Align::<u32>(p))]`. An unconstrained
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
Declare the operands, roles and any binding rules. The macro links each
signature to `Tag::check` by convention in the generated documentation.
The verifier gathers evidence and calls the method directly.

```rust,ignore
Alias(p: Target): Hazard;
Align<T = pointee(p)>(p: Target): Precond;
NonNull(p: Target): Precond;
Allocated<T = pointee(p)>(p: Target, n: Expr = 1): Precond;
Typed(p: Target): Precond;
```

Each check method signature specifies the inputs required for that form.
For example, `NonNull::check` takes a pointer,
`Allocated::check` takes an allocation, element size and count,
and `Typed::check` takes `TypedEvidence`. A tool can support
individual signatures without implementing a global host interface.

Every overload shares the roles after the signature. The first role is the
default. For example, `Init` declares `Precond | Hazard | Option`.
Each signature ends with a semicolon. Implement the rule on the tag.
The verifier resolves bound operands before calling a concrete predicate. CI checks links to
these methods and runs the integration tests. For example, [Init](../src/spec/init.rs)
combines integer bounds with evidence about writes.

| Attribute | Meaning |
| --- | --- |
| `#[rapx::requires(Init::<T>(p))]` | The caller must establish initialization. |
| `#[rapx::hazard(Uninit::<T>())]` | The operation produces an uninitialized value of type `T`. The type must permit this at the call site. A later write cannot repair an invalid value. |
| `#[rapx::hazard(ValidString(bytes))]` | Subsequent mutation could invalidate UTF-8. |
| `#[rapx::ensures(Init::<T>(p))]` | The function promises initialization on return. |

Use `Option` only inside `any` alongside at least one other alternative.
For example, the following contract requires a successful alias check
when the verifier cannot prove that `T` implements `Copy`.

```rust,ignore
#[rapx::requires::any(Alias(src): Hazard, T: Copy: Option)]
```

In JSON, put `"kind": "option"` on the corresponding branch of `"any"`.
Both forms reject standalone options. All alternatives may be optional.

```rust,ignore
#[rapx::requires::any(Size::<T>(0): Option, T: Copy: Option)]
```

Either property suffices. If neither can be proved, the group yields
`UNKNOWN` because these conditions need not cover every safe case.
A failed mandatory alternative can still produce `UNSOUND` in a mixed group.

An explicit role must be supported by every primitive it applies to.
Omitting the role preserves mixed roles within a compound tag.
An `ensures` clause separately promotes its guarantees to postconditions.
RAPx reports `UNKNOWN` for `Init` and `ValidString` hazards until it can prove
the required property at subsequent uses.

A function can then use `#[rapx::requires(Align::<u32>(ptr))]`. The declaration
generates a `PropertyKind` and its argument forms. The Rust method
`PropertyKind::addr_predicate` selects an [address comparison](../src/logic/predicate.rs)
for `Align`, `Null` and `NonNull`. RAPx uses the same comparison when assuming
and checking a contract. No runtime call is inserted.

RAPx checks at compile time that each declared tag has exactly one verification
path, either an address predicate or a native checker. In the standard library
data, an empty requirements list (`[]`) means no preconditions have been
specified. RAPx reports the call as unknown.

## Overloading a tag

Write each overload as a complete declaration in `spec.rs`. Group the
signatures under one doc comment. Repeat the tag name and roles in the
same order. The [macro](../macros/src/check_requests.rs) groups signatures
by their ordered target names and how the targets are bound. Within each
group, operands missing from shorter signatures become optional.

```rust,ignore
InBound(p: Target): Precond;
InBound(slice: Target, index: Expr): Precond;
InBound<T = pointee(p)>(p: Target, count: Expr = 1): Precond;
```

The two forms targeting `p` share `InBoundArgs::Pointer`. The slice form binds the slice and index in `InBoundArgs::Slice`.
For `NonOverlap`, `indices` selects `Indices` and `left, right` select
`Pointers`. A single group produces a struct directly, as in `WritableArgs`.

After overload resolution, [InBound](../src/spec/in_bound.rs) treats the
`(Target, Expr)` form as a slice access, including range selections.
[SubsliceTransmute](../src/spec/subslice_transmute.rs) accepts two `Ty` operands
and resolves the element type of each slice.

For `InBound::<T>(p, count)`, resolve `p` to an `Allocation`, `T` to its size in
bytes and `count` to a magnitude. Supply the movement direction separately.
Pass `InBoundInput::Pointer { region, element_size, count, backward }` to `InBound::check`.
For a slice, pass `InBoundInput::Slice { selection, len }` instead.
An unresolved operand leaves the result unknown. Byte count overflow fails the check.

Declare `<T = pointee(p)>` to infer the type from the first target `p`. The signature binder resolves the type before selecting an overload.
An explicit type takes precedence. In `Allocated(p, n)` the host resolves
`n` as a count and infers the element type from `p`. Use `InBound::<_>(p, n)`
for pointer bounds with an inferred type. The two-value form
`InBound(slice, index)` selects a slice element or range.
A missing pointee is a binding error.

A signature can also declare one integer or boolean default, including before
a named allocator in `Allocated`. Omitting the count selects one element.
An explicit zero remains zero.

| Call | Selected interpretation |
| --- | --- |
| `InBound::<u32>(ptr)` | Pointer bounds for the type `u32` |
| `InBound(slice, i)` | Slice bounds for the index value `i` |
| `InBound::<u32>(ptr, n)` | Pointer bounds for `n` elements |
| `Size::<T>(n)` | Byte count expression |

`PropertySpec::select_form` matches arity and the argument roles supplied by
the caller. `select_call` handles named allocators and consults
the host for type and value names. Multiple matches are ambiguous regardless
of declaration order. RAPx checks the selected operands during binding.
Two signatures with identical roles cannot dispatch on distinct concrete
Rust types such as `u8` and `u32`.

A trailing `, ...` repeats the preceding parameter one or more times.
For example, `ContainNoType<T>(excluded: Ident, ...)` requires a type
and at least one excluded name. `ValidNum(condition: Expr, ...)` requires
at least one condition. `ValidNum(a < b, b < c, c < d)` checks all three
comparisons. Within one argument, comparisons can be grouped with `&&`,
`||` and parentheses. For example, `ValidNum(i <= 0x10FFFF && (i < 0xD800 || i > 0xDFFF))`
checks a Unicode scalar value for a `u32` input. Kani evaluates the Rust
expression directly. The verifier binds the boolean operators to `And` and
`Or` properties with numeric comparisons at the leaves.
The interval spelling `ValidNum(n, "[0,len)")` is still accepted.
`ContainNoType::<T>(Rc, Cell)` checks each excluded type. The selected form
describes the minimum signature. Use `spec.roles(form, args.len())` to
iterate over the actual arguments, including the repeated ones.

## Bounds and allocation

[src/spec.rs](../src/spec.rs) lists the public signatures for
`InBound` and `Allocated`. [in_bound.rs](../src/spec/in_bound.rs) selects a rule for
each index shape and pointer direction. [allocated.rs](../src/spec/allocated.rs)
handles concrete offsets and checks coverage for subranges.
`Allocated::<T>(p, allocator = A)` inserts a count of one before `A`.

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

For `Allocated::<u32>(p, 3)`, RAPx resolves the type, count and slice metadata
to get a twelve-byte access. `Allocated::check_subrange` computes the two
endpoints using mathematical integers and calls the generated
`Allocated::check_interval_with`. A Rust host with an offset and length can
use `Allocated::check_offset_range` to reject addition overflow.

## Using the rules in another verifier

Choose the entry point based on what your verifier already has.

| Input | Entry point |
| --- | --- |
| Resolved values | Call a Rust predicate directly, such as `IndexInBound::check_index`. |
| A bound property with concrete operands | Use `Property::check` and match each `CheckRequest` to its [check method](#checks-by-declaration). |
| A bound property with symbolic operands | Use `Property::check_using` to build a condition for your solver. |

### Checking resolved values

```rust
use safety_tags::spec::{IndexInBound, Init, NonOverlap};

assert!(IndexInBound::check_index(3, 4));
assert!(Init::check_elements(4, 2, 2)); // Elements 2 and 3 are in the initialized prefix.
assert!(NonOverlap::check_bytes(100, 4, 104, 8));
```

Each predicate checks only the facts its operands describe. For example,
`Init::check_elements` checks prefix coverage. The verifier must first
establish that the storage is valid and the prefix holds initialized
elements of the requested type.

The verifier checks pointer provenance and any named allocator before
calling `Allocated::check_bytes(region, bytes)`. Pass
[`Allocation::Region { size_bytes, offset_bytes }`](../src/intrinsic.rs)
for accepted storage and `Allocation::Rejected` for known invalid storage.
Missing evidence leaves the result unknown, even for a zero-byte access.

### Checking a property

For one known tag, use `Tag::from_property(&property)` to bind its operands.
Resolve the fields of the returned view and call `Tag::check`. The incomplete tags in `todo.rs` still accept bound views.

Use `Property::check` to check an expanded tree with ordinary Rust predicates.
The closure receives the selected signature and its bound operands.

```rust,ignore
let verdict = property.check(|request| match request {
    CheckRequest::NonNull(args) => pointer(args.p).map(NonNull::check),
    CheckRequest::Allocated(args) => {
        let count = match args.n {
            Some(expr) => eval_count(expr)?,
            None => args.n_default,
        };
        let region = allocation_for(args.p, args.allocator)?;
        let ty = args.t.or_else(|| pointee_type(args.p))?;
        Some(Allocated::check(region, size_of(ty)?, count))
    }
    CheckRequest::NoPadding(args) => NoPadding::check(layout(args.t)?),
    _ => None,
});
```

An omitted count uses the declared default. An unresolved explicit count
stays unknown. For the allocator overload, include `args.allocator` in
the lookup and pass the resulting region to the same predicate.
See [the integration tests](../tests/check_requests.rs).

Return `None` for missing facts and unsupported forms. Any unresolved atom
makes the entire tree unresolved, even in a disjunction. The library handles
`Unreachable()` as false. Use `Property::conjunction` to combine a list of
properties or `CheckRequest::from_property` to inspect a single atom.

### Building a symbolic condition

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

The binder recognizes `InBound(slice, index)` by its operand types and
recovers both operands from the combined `IndexAccess` expression. Use a tag's symbolic formula for solver terms. For
concrete evidence, the verifier can lift a known verdict into its logic.
Keep unresolved evidence as `None`.

In [`Logic`](../src/logic/formula.rs), `Int` denotes the verifier's integer term.
`ValidString` needs `Logic::utf8_valid`. RAPx translates `AddressPredicate` into
address comparisons and alignment remainders.
`T`, `D` and `R` identify types, definitions and regions.
An ambiguous signature or a verifier-internal obligation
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

The host supplies allocation identity and storage evidence. A memory adapter
must preserve mathematical range arithmetic when translating the generated
conditions to machine integers.

### Checking a trait method with RAPx

The [RAPx example](../demo/rapx/src/lib.rs) declares a contract on the safe
`is_in_bounds` method of the unsafe trait `SliceIndex`. RAPx checks that the
`usize` implementation returns true only for an index below the length.

### Checks by declaration

For `Align::<T>(p)`, call `Align::check::<T>(p)` directly in Rust. The type
argument selects the required alignment independently of the pointer type.

| Declaration | Method | Required inputs |
| --- | --- | --- |
| `Alias(p)` | `Alias::check` | Initial state and a trace beginning with `Borrow`, `Drop` or `Duplicate` |
| `Align::<T>(p)` | `Align::check::<T>` | Pointer and requested type `T` |
| `Alive(p)` | `Alive::check` | Current storage liveness for `args.p` |
| `Alive::<'a, T>(p, n)` | `Alive::check` | An empty range needs no live storage. Nonempty ranges require both storage and lifetime evidence. |
| `Alive::<'a>(p)` | `Alive::check` | Count of one, storage facts and whether the source outlives the requested lifetime |
| `Allocated(p)` | `Allocated::check` | Resolved allocation, inferred pointee size and a count of one |
| `Allocated::<T>(p[, n])` | `Allocated::check` | Resolved allocation, element size and count |
| `Allocated::<T>(p[, n], allocator)` | `Allocated::check` | Same inputs after checking the named allocator |
| `AtomicUpdate::<T>()` | `AtomicUpdate::check` | Unsynchronized fields, atomic updates and plain writes |
| `ContainNoType::<T>(excluded, ...)` | `ContainNoType::check` | Whether any excluded type occurs, including nested fields |
| `InBound(p)` | `InBound::check` | Allocation, inferred element size, count of one and direction |
| `InBound::<T>(p[, count])` | `InBound::check` | Allocation, element size, count and direction |
| `InBound(slice, index)` | `InBound::check` | Element or range selection and slice length |
| `IndexInBound(index, len)` | `IndexInBound::check` | Element or normalized half-open range and length |
| `IndicesDisjoint(left, right)` | `IndicesDisjoint::check` | Two ranges in the same index domain, with exclusive or open ends |
| `IndicesInBound(indices, len)` | `IndicesInBound::check` | Every selection in the array and the indexed slice length |
| `Init(p)` | `Init::check` | Liveness, slot kind, initialized prefix, offset and inferred count in the same unit |
| `Init::<T>(p[, n])` | `Init::check` | Prefix valid for `T` and the requested element range |
| `NoInternalMut::<T>()` | `NoInternalMut::check` | Plain writes and atomic updates |
| `NoPadding::<T>()` | `NoPadding::check` | Scalar, field layout or array element facts |
| `NoRawPtr::<T>()` | `NoRawPtr::check` | Whether the type contains a raw pointer |
| `NonNull(p)` | `NonNull::check` | Pointer resolved from `args.p` |
| `NonOverlap(indices)` | `NonOverlap::check` | All index ranges or all reference ranges as (address, byte length) pairs |
| `NonOverlap(left, right)` | `NonOverlap::check` | Both addresses and their inferred byte extents |
| `NonOverlap::<T>(left, right)` | `NonOverlap::check` | Both addresses, the size of `T` and a count of one |
| `NonOverlap::<T>(left, right, n)` | `NonOverlap::check` | Both addresses, the size of `T` and the element count |
| `NonVolatile(p)`, `NonVolatile::<T>(p[, n])` | `NonVolatile::check` | Volatility of the requested range |
| `Null(p)` | `Null::check` | Pointer resolved from `args.p` |
| `Opened(fd)` | `Opened::check` | Descriptor sign and known open state |
| `Owning(p)` | `Owning::check` | Storage, origin and competing owners |
| `Owning::<T>(p)` | `Owning::check` | Ownership facts for the specified pointee type |
| `Owning::<T>(p, n)` | `Owning::check` | Ownership facts for the requested elements |
| `Pinned::<'a>(p)` | `Pinned::check` | Nullness and address stability for the requested lifetime |
| `PtrFrom::<T>(p)` | `PtrFrom::check` | Matching transfer shares and whether the operation reconstructs an owner |
| `RefSend::<T>()` | `RefSend::check` | Whether any shared mutation is unsynchronized |
| `Size::<T>(bytes)` | `Size::check` | Rust type `T` and the expected byte count |
| `SliceOffset(result, slice, index)` | `SliceOffset::check` | Addresses in the same allocation, normalized start, element stride and result shape |
| `SubsliceTransmute::<From, To>()` | `SubsliceTransmute::check` | Element types, licensed destination, SIMD relation, layouts and bit validity |
| `T: bound` | `Trait::check` | Copy, Sized and declared bound facts |
| `Typed(p)` | `Typed::check` | [TypedEvidence](../src/spec/typed.rs) for the inferred pointee |
| `Typed::<T>(p[, n])` | `Typed::check` | Type evidence for the requested elements of `T` |
| `UniInternalMut::<T>()` | `UniInternalMut::check` | Plain writes, atomic updates and clonability |
| `Uninit::<T>()` | `Uninit::check` | Result of the verifier’s uninitialized type validity query |
| `Unreachable()` | `Unreachable::check` | No operands. The property tree supplies false automatically. |
| `Unwrap(value, variant)` | `Unwrap::check` | Actual discriminant of `args.value` and expected discriminant of `args.variant` |
| `ValidCString(p)` | `ValidCString::check` | Readable prefix through the first NUL |
| `ValidCString(p, n[, with_nul])` | `ValidCString::check` | Resolved C string mode, length and readable bytes |
| `ValidSimdMask(mask)` | `ValidSimdMask::check` | Integer lanes of the mask |
| `ValidNum(condition, ...)` | `ValidNum::check` | Operator and resolved operands for each comparison in declaration order |
| `ValidString(p)` | `ValidString::check` | Complete byte sequence in iterator order |
| `ValidString::<T>(p, n)` | `ValidString::check` | Bytes in address order and resolved length |
| `ValidTransmute::<From, To>()` | `ValidTransmute::check` | Type identity, layouts and allowed bit patterns |
| `Writable(p[, n])`, `Writable::<T>(p[, n])` | `Writable::check` | Whether the write is empty, read-only status and borrow restrictions |

Normalize inclusive ranges before using `IndexInBound::check`. If a range must
advance, use `IndexInBound::check_nonempty_range` on the normalized endpoints.

Pass `NonOverlapEvidence::Indices` for normalized indices or
`NonOverlapEvidence::References` for address and byte-length pairs.
For two arrays with a common count, use `NonOverlapEvidence::Arrays`.
An overflowing byte count leaves the result unknown.

The [incomplete checks](../src/spec/todo.rs) depend on the host's evidence.
RAPx currently assumes `NonVolatile`. The `NonVolatile::check` method
returns `None` when the access's volatility is unknown.

For `ValidNum`, the host evaluates each side using the source type's arithmetic
semantics. Use `ValidNum::compare` for a single concrete comparison or
`ValidNum::check` for a list of resolved comparisons.
Set `ComparisonOperands::exclusive_end`
only when the left operand represents a range's exclusive end. In that
case `index < len` checks `end <= len`.

For symbolic operands, RAPx uses `RelOp::for_lhs` and `RelOp::compare` with
its own equality and ordering operations. RAPx builds and solves the formula.
The Kani macro emits a Rust expression in `kani::requires`.

For strings, supply exactly the requested bytes, returning `None` if a
length or a required byte cannot be resolved.

For array checks, return `None` when any selection is unresolved. Only an
empty array can supply an empty list. A missing `IndexRange::end` denotes
the end of the slice. Use `IndicesDisjoint::check_opaque` directly when
the host models overlap in both directions without concrete ranges.

For `SliceOffset`, return `None` if a common allocation cannot be established.
Use `SliceShape::Thin` only for a known thin result. A slice requires both
the actual and expected lengths. Bounds are checked separately.

`AliveArgs` provides `p`, an optional `lifetime` and, for ranges, element type `t` and count `n`.
Call `Alive::check(live, outlives, empty)` with three optional facts.

- `live` says whether the storage is live at the access. A dangling pointer gives `Some(false)`.
- `outlives` says whether the source lifetime covers all required lifetimes,
  including those imposed by returned references. Pass `Some(true)` if none
  are required. Any failed bound takes precedence over missing evidence.
- `empty` says whether the range spans zero bytes. For a typed range, check
  `n == 0 || size_of(T) == 0`. For the two forms without a range, pass `Some(false)`.

Use `None` for an unresolved fact. Empty ranges always pass. A violation
requires a known nonempty range.

The verifier handles zero-sized accesses, concrete offsets, typed storage
and recorded subranges separately. A known dead allocation fails the rule
even if its size is unknown. A live allocation with an unknown extent
needs independent evidence of coverage.

The [index predicates](../src/spec/index_in_bound.rs) define the concrete
and symbolic comparisons together. For `InBound(slice, i)`, both the caller
and callee pass a `SliceSelection` to `InBound::check_slice`. It chooses
`check_index`, `check_range` or `check_prefix` for the selected shape. For
pointer movement, `InBound::check_between` selects the direction. The limit is the exclusive allocation endpoint.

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
For a crate-local tag, use `tag!` and call `Allocated` or `InBound`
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

## Typed ranges

For `Typed::<T>(p, n)`, classify `n` using constants and facts proved on the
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
wrapper identities and byte offsets of a struct. `Typed::check` uses
storage initialization for a single `ManuallyDrop<T>` or `UnsafeCell<T>`
payload. For several elements, it requires a direct
type match at each offset without gaps. Union offsets alone cannot establish
which field is initialized.

## Ownership evidence

[Owning::check](../src/spec/owning.rs) rejects dead allocations
before consulting a container's element ownership contract. For ordinary
live allocations its final callback supplies `(Ownership, competing_owner)`.
A competing owner overrides a declaration. Without a competing owner or
evidence of ownership, the result is `None`.

RAPx excludes distinct allocation roots and passes symbolic overlap
conditions for the remaining pairs to `Alias::check`.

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
- `NonOverlap::check_distinct_roots` requires two known and different allocation
  roots. Otherwise `NonOverlap::check_regions` and `NonOverlap::check_elements` check
  memory ranges. Empty memory regions are disjoint. For slice indices,
  `NonOverlap::check_index_overlap` counts an empty range strictly inside another
  range as an intersection.

RAPx tracks writes, resolves types and projections, and constructs the pairs
to check. [src/logic/formula.rs](../src/logic/formula.rs) supplies the shared arithmetic
interface and conversion from elements to bytes.

## Numeric and layout rules

[Size::check_bytes](../src/spec/size.rs) compares an exact layout with the requested byte count.
`Size::check_fields` rejects counts smaller than any known field.
`NonZST::<T>()` expands to `ValidNum(size_of(T) != 0)`.
A zero-sized type can implement Rust's `Sized` trait. Missing layout information
does not establish either zero size or dynamic sizing.

[ValidNum](../src/spec/valid_num.rs) uses [numeric](../src/logic/numeric.rs), which defines the six `ValidNum` relations and
their spelling. When the left operand is a range represented by its exclusive
end, `index < capacity` becomes `end <= capacity`.

`NoPadding::check_fields` and `NoPadding::check_array` check layouts supplied recursively
by RAPx. [src/logic/layout.rs](../src/logic/layout.rs) defines the representation evidence. An empty array contains no padding bytes.
`ValidTransmute::<T, U>()` requires equal sizes and every valid representation of a
single `T` to be valid for `U`. For example,
every valid `bool` fits in a `u8`, while a `u8` can contain an invalid `bool`.
Unknown layouts and unsupported representations can leave the result
undecided. Identity conversions need no concrete layout. A `MaybeUninit<U>`
value that holds a valid `U` can also be converted to `U`.

`SubsliceTransmute::<[T], [U]>()` checks the validity of chunks of `size_of::<U>()`
bytes from a source slice. The element sizes may differ. For example,
`align_to` can group four `u32` elements into a `Simd<u32, 4>` value.
Alignment and the handling of prefix and suffix elements are separate obligations.
`SubsliceTransmute::check` recognizes a matching allocation contract, equal
element types and matching SIMD lanes. Its general rule requires nonzero
element sizes and a destination that accepts every bit pattern.

## Types and control flow

Write trait requirements as `#[rapx::requires(T: Copy)]`. Use
`#[rapx::requires::any(T: Copy, T: TrivialClone)]` when either bound suffices.
In `T: Copy: Option`, the final `: Option` marks the role of the alternative.

[Trait::check](../src/spec/trait.rs) uses compiler evidence for `Copy`, `Sized` and declared bounds.
`ContainNoType`, `NoRawPtr` and `RefSend` use three possible structural
findings. An unresolved generic component keeps the result unknown unless
a forbidden component has already been found. `NoInternalMut`,
`UniInternalMut` and `AtomicUpdate` combine evidence about writes, atomic
operations, synchronization and cloning.

`Unwrap(value, Some)` compares the enum discriminant with the value rustc
assigns to the named variant. `Unreachable()` requires an infeasible path.
`ValidNum::all` combines comparisons and rejects empty input.
For user preconditions, RAPx uses the resolved integer width for addition,
subtraction, multiplication and negation, matching Rust's default release
wrapping behavior. For example, at `n = u8::MAX`, `n + 1 == 0` holds and
`n + 1 > n` fails. The standard library's numeric specifications use
mathematical integers to state bounds on machine results.

`ValidSimdMask(mask)` requires every lane to equal zero or the lane type's
all-ones value. For example, the latter is `-1` for `i8` and `255` for
`u8`. Both `simd_reduce_all` and `simd_reduce_any` require this condition.
Missing lane values leave the symbolic check unresolved.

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
| `ValidString::<u8>(p, n)` | The selected bytes form complete UTF-8 sequences. |
| `ValidCString(p)` | Scanning from `p` reaches a NUL. Bytes after it are irrelevant. |
| `ValidCString(p, n)` | The range contains exactly one NUL at offset `n - 1`. |
| `ValidCString(p, n, with_nul = false)` | None of the selected bytes are NUL. An empty payload is allowed. |

With a length, omitting `with_nul` is equivalent to writing
`ValidCString(p, n, with_nul = true)`. A positional boolean literal is
also accepted.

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

- [Alive](../src/spec/alive.rs) checks liveness. `Alive::<'a>(p)` also requires the source lifetime
  to cover `'a`. Use `Alive::<'static>(p)` for static storage and `Alive::<'a, T>(p, n)`
  for a range. Omitting the lifetime in `Alive(p)` checks only the current storage.
  The lifetime is independent of a value parameter named `a`.
- `Owning::check` uses ownership evidence, including whether RAPx found another
  live owner of the same allocation.
- `PtrFrom::matching_shares` matches the allocation root and owner type.
  `PtrFrom::check` checks transfer evidence for owner reconstruction.
- `Alias(p)` names the source of an aliasing hazard. Both `Ptr2Ref::<T>(p)` and
  `Ptr2RefUninit::<T>(p)` include this hazard, even for opaque foreign calls.
  RAPx also infers missing hazards from recognized borrows, ownership transfers
  and value reads. For example, use
  `Alias(src)` for `dst.copy_from(src, count)` and `Alias(self)` for
  `self.copy_to(dst, count)`. At each checkpoint, collect the facts about existing aliases
  and explore later accesses on each continuation. Call `Alias::check(state, events)`.
  Begin the sequence with `AccessEvent::Borrow(Access::Shared)` for `&T`,
  `AccessEvent::Borrow(Access::Exclusive)` for `&mut T` or ownership
  reconstruction, `AccessEvent::Drop` for a manual drop, or
  `AccessEvent::Duplicate` for a bitwise read or copy. An empty sequence
  or a misplaced checkpoint leaves the check unresolved.

  For example, creating a mutable byte slice while an overlapping shared slice remains
  live already conflicts, even without any later access.

  ```rust
  use safety_tags::spec::{Access, AccessEvent, Alias, AliasState, NonOverlap};

  let state = AliasState {
      pointer_access: Some(Access::Exclusive),
      other_aliases: vec![(Access::Shared, !NonOverlap::check_bytes(0, 4, 2, 4))],
  };
  let events = [AccessEvent::Borrow(Access::Exclusive)];
  let result = Alias::check(state, events);
  assert_eq!(result.is_safe(), Some(false));
  ```

  `AliasState::pointer_access` records the most restrictive permission granted by
  source references. A shared source cannot grant exclusive access. Use
  `None` when no source reference applies. The host marks missing evidence
  separately, including an escape without a delegated caller obligation.

  Each entry in `other_aliases` is an `(access, condition)` pair. Use
  `is_live && overlaps && !exempt` as the condition, or `true` for an
  unconditional overlapping access with no special exemption. In the
  example, `[0, 4)` and `[2, 6)` share two bytes. For symbolic ranges,
  negate `NonOverlap::check_regions`.

  When overlap is unknown, use `requested.compatible_with(other)` to
  skip compatible pairs. For an incompatible pair, the host adds the
  paths where the alias is live and potentially nonexempt to its unresolved
  conditions.
  Confirmed conflicts take priority.

  Append `Read`, `Write`, `Reinitialize`, `Invalidate` or `Escape` for
  independent operations. Pass the condition under which the operation
  affects the target while the view is live. For example, use
  `AccessEvent::Write(guard & overlaps)` for a conditional write or
  `AccessEvent::Read(true)` for an unconditional read of the same bytes.
  Exclude accesses authorized by the view. Shared views allow independent
  reads and privately retained aliases.

  `Alias::check` returns an `AliasResult` for one trace. For concrete
  booleans, `result.is_safe()` returns `Some(true)`, `Some(false)` or `None`.
  For symbolic checks, ignore `Safe`, record the path guard for `Conflict`
  and mark the path unresolved for `Unknown`. For `ConflictIf(predicate)`,
  conjoin the path guard with the predicate. A malformed trace yields
  `Unknown` even when its prefix contains a conflict. The host tracks
  incomplete exploration separately.

  Check the combined conflicts under the checkpoint constraints first.
  Only after ruling them out, check whether any unresolved path is
  feasible. A solver timeout leaves the result unresolved.

  For `ManuallyDrop::drop`, follow `AccessEvent::Drop` with one ordered path.
  A read or another drop before full replacement conflicts. Use
  `AccessEvent::Reinitialize` only for whole-value replacement. A partial
  write does not restore the value. A later drop starts a new check.

  For `ptr::read` start with `Duplicate { is_copy, count: Some(1) }`.
  For `ptr::copy` pass the element count or `None` if unknown. Set
  `is_copy` from the pointee's `Copy` implementation. Use the default
  alias state and check each path separately under its guard.

  ```rust
  use safety_tags::spec::{AccessEvent::*, Alias, AliasState};

  let events = [
      Duplicate { is_copy: false, count: Some(1) },
      SourceDropped,
      ResultDropped,
  ];
  let result = Alias::check(AliasState::<bool>::default(), events);
  assert_eq!(result.is_safe(), Some(false));
  ```

  For one non-`Copy` element, `ResultReturned` or both drops on one path
  indicate a conflict. Drops on mutually exclusive paths cannot establish
  a double drop. In the absence of a conflict, report `ResultLocal` or
  `SourceAbandoned` when established. Without either observation the
  path remains unresolved. A zero count or a `Copy` pointee creates no
  duplicate owner. A larger or unknown count for non-`Copy` elements
  remains unresolved. The host handles caller delegation before checking.

  For ownership reconstruction, pass overlapping pre-existing views as initial state. Record later raw
  accesses and escapes through the old pointer. Stop tracking that pointer
  when the owner hands its allocation back without dropping it.

RAPx identifies live references and owners in MIR, resolves lifetime bounds
with rustc and queries byte overlap only when the rule needs it.

## Resources and write permissions

- `Opened(fd)` rejects a provably negative signed Unix descriptor.
  The VM has no descriptor table, so a nonnegative number leaves the
  open state unknown.
- `Pinned::<'a>(p)` rejects a provably null raw pointer. The VM lacks
  movement history for the lifetime, so a non-null address alone leaves
  the result unknown.
- `NonVolatile::check` returns `None` when volatility is unknown.
  RAPx currently assumes nonvolatile memory.
- `#[safety::requires(Writable::<T>(p, n))]` checks permission to write `n`
  elements of type `T`. The default count is one. Use `Writable(p)` or
  `Writable(p, _, n)` to infer the element type. RAPx checks this precondition
  at each inferred write site. Zero-byte writes pass. Other writes fail if the
  pointer is read-only or any recorded shared borrow forbids the range. An unresolved scope yields an unknown
  result unless another scope forbids the write. With no recorded restrictions,
  the check passes even if the origin is unknown. `Alias` checks live conflicts
  separately.

## Defining a Rust predicate for a struct invariant

Use a concrete Rust type and an explicit boolean return type to give a
project tag a Rust body. Declare the tag in the struct’s module or its
inherent impl. RAPx reads the generated private function’s MIR.

```rust
#![feature(register_tool)]
#![register_tool(rapx)]
use safety_tags::tag;

tag!(Fits(count: usize, capacity: usize) -> bool { count <= capacity });

#[rapx::invariant(Fits(count, capacity))]
struct Batch {
    count: usize,
    capacity: usize,
}
```

The tag name starts with an uppercase letter. Pass one or more scalar or raw
pointer fields by value in parameter order. Alternatively, use `&self` alone
inside an inherent impl and apply the tag to `self`. A module-level predicate
can declare type parameters inferred from its fields. For example, apply
`tag!(BothNull<T>(a: *mut T, b: *mut T) -> bool { a.is_null() && b.is_null() });`
as `#[rapx::invariant(BothNull(head, tail))]`. Both pointers must have the same
pointee type. Explicit lifetime and const parameters are unsupported.
The roles `Ptr`, `Expr` and `Ident` select the compound grammar below.

Rust bodies can contain local mutation and loops. RAPx can report `UNKNOWN`
when it cannot resolve a memory access, model an operation, or finish a
traversal within its verification budget. The predicate must be read-only
with respect to the object being checked.

## Defining a compound predicate

Both `define_compounds!` and `tag!` accept tag calls, inline comparisons and
nested `&&` and `||` expressions. For example, the predicate catalog maps
`p.addr() != 0` to `NonNull(p)` and `p.addr() % align_of(T) == 0` to `Align::<T>(p)`.
Declare types in angle brackets, as in `Readable<T>(p: Ptr)`. Value parameters can specify `Ptr`, `Expr` or `Ident`.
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
[src/spec/compound.rs](../src/spec/compound.rs).

```rust,ignore
ZST<T>() -> bool {
    Size::<T>(0)
}

NonZST<T>() -> bool {
    ValidNum(size_of(T) != 0)
}

ValidPtr<T = pointee(p)>(p: Ptr, n: Expr = 1) -> bool {
    NonNull(p) && (ZST::<T>() || ValidNum(n == 0) || Deref::<T>(p, n))
}
```

For `src: *const T` or `src: *mut T`, the [contract binder](../src/bind.rs)
infers the pointee type before compound expansion. The element count defaults
to `1`. If the binder cannot infer the type, supply it explicitly.

The following forms are equivalent when `T` is the pointee type of `src`.

- `ValidPtr(src)`
- `ValidPtr::<T>(src)`
- `ValidPtr::<T>(src, 1)`

All three expand to `NonNull(src) && (ZST::<T>() || Deref::<T>(src, 1))`.
`ZST::<T>()` expands to `Size::<T>(0)`. For a zero-sized type this satisfies the
disjunction. A zero element count also satisfies it. The pointer must still be non-null.

The macro builds the boolean tree and records positional parameter references
at compile time. The registry loads those definitions directly. Expressions
inside arguments, such as `layout.size()`, are parsed and bound when the
compound expands. RAPx uses `spec.expand(args, bind, warn, display)` to bind
the leaves and retain the original call for reporting. Default arguments
are inserted during binding and omitted from the displayed call.
The public `compound::STD_PROPERTIES` constant exposes the
generated source text for tooling.

[`CompoundSpec`](../src/syntax/compound.rs) wraps a `Declaration<String>`.
Read parameters through `spec.params`. The `display(role, expr)` callback
formats each supplied operand for `property.contract_call(names)`.

[`CompoundSpec::expand`](../src/bind/expand.rs) does not infer pointee types.
If you call it directly, resolve omitted types before expansion. Passing only
`src` to the `ValidPtr` expander skips the `ZST::<T>()` branch and yields
`NonNull(src) && Deref(src)`.

### Crate-local predicates

For a definition local to a crate, depend on `safety-tags` alone. An unqualified
`tag!(Readable(...))` emits `rapx::def_property`. With only `safety` registered,
write `tag!(safety::Readable(...))` to emit `safety::def_property`. The predicate
name in contracts remains `Readable` in either case.

```rust
#![feature(register_tool)]
#![register_tool(rapx)]

use safety_tags::tag;

tag!(Readable<T>(p: Ptr, n: Expr = 1) -> bool {
    let a = p.addr();
    a != 0 && a % align_of(T) == 0 && Allocated::<T>(p, n) && Init::<T>(p, n)
});
```

Use `#[rapx::requires(Readable::<u8>(ptr))]` for one byte or
`#[rapx::requires(Readable::<u8>(ptr, len))]` for an explicit count.
The macro checks the declaration syntax at compile time. RAPx resolves the
predicate names and expands the definition during analysis.

For a sized element type and an unsigned count, a predicate can query
allocation metadata directly.

```rust,ignore
tag!(Covered<T>(p: Ptr, n: Expr = 1) -> bool {
    let a = allocation(p);
    alive(a) && base(a) <= p.addr() && p.addr() + size_of(T) * n <= end(a)
});
```

`Covered::<u8>(ptr, 3)` checks whether three bytes starting at `ptr` fit in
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
