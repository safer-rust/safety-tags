//! Built-in safety properties and their verification rules.
//!
//! Match a [`CheckRequest`] to obtain the operands for the selected signature.
//! Each declaration links to its `Args::check` method. The method signature
//! specifies what the verifier must supply.
//!
//! - [`NonNullArgs::check`] resolves the address of a pointer.
//! - [`AllocatedElementsArgs::check`] uses an element size, a count evaluator
//!   and a provenance-aware [allocation query](crate::intrinsic::Allocation).
//! - [`TypedPointerArgs::check`] accepts [`TypedEvidence`] for the access.
//!
//! Use `check_symbolic` where available to build a condition for a solver.

mod address;
mod alias;
mod alive;
mod allocated;
pub(crate) mod compound;
mod contain_no_type;
mod declare;
mod helpers;
mod in_bound;
mod index_in_bound;
mod indices_disjoint;
mod indices_in_bound;
mod init;
mod no_padding;
mod non_overlap;
mod owning;
mod ptr_from;
mod ref_send;
mod signature;
mod size;
mod slice_offset;
mod subslice_transmute;
mod todo;
mod r#trait;
mod typed;
mod uni_internal_mut;
mod uninit;
mod unreachable;
mod unwrap;
mod valid_c_string;
mod valid_num;
mod valid_simd_mask;
mod valid_string;
mod valid_transmute;
mod write_access;

pub use crate::logic::Contains;
pub use alias::AliasEvidence;
pub use alias::{Access, AliasResult, BorrowFacts, ReadEffect, ReferenceView, TransferEffect};
pub use alive::{AliveLifetimeEvidence, AliveStorageEvidence, StorageEvidence};
pub use allocated::AllocatedEvidence;
use declare::define_properties;
pub use helpers::EvidenceBool;
pub use in_bound::SliceSelection;
pub use indices_disjoint::IndexRange;
pub use init::InitEvidence;
pub use no_padding::NoPaddingEvidence;
pub use non_overlap::{NonOverlapIndicesEvidence, PointerOperands};
pub use owning::OwningEvidence;
pub use ptr_from::PtrFromEvidence;
pub(crate) use signature::DefaultArg;
pub use signature::{
    ArgKind, ContractKind, FormError, FormLowering, LifetimeArg, NamedPropertyArgs, PropertySpec,
    bool_arg, find_spec, tag_name_for_kind,
};
pub use size::{NonZST, ZST};
pub use slice_offset::{SliceOffsetEvidence, SliceResult, SliceShape};
pub use subslice_transmute::SubsliceTransmuteEvidence;
pub use r#trait::TraitEvidence;
pub use typed::{
    ElementCount, FieldWrapper, PayloadAccess, StoredType, StructField, StructFields, TypedEvidence,
};
pub use uni_internal_mut::UniInternalMutEvidence;
pub use valid_num::ComparisonOperands;
pub use valid_transmute::ValidTransmuteEvidence;

impl PropertyKind {
    /// Compatibility with RAPx versions that use the original write obligation.
    #[allow(non_upper_case_globals)]
    pub const WriteAccess: Self = Self::Writable;
}

// Keep declarations in alphabetical order by Rust identifier.
define_properties! {
    /// Aliasing hazard originating at `p`. See [live reference conflicts](Alias::check_borrow).
    Alias(p: Target): Hazard => AliasArgs::check;

    /// The address of `p` satisfies the alignment of `T`. See [`Align::check`].
    Align[pointee](p: Target, T: Ty): Precond => AlignArgs::check;

    /// The pointee's storage [is live](Alive::check) at the point of use.
    /// With a lifetime argument, the source must also [outlive it](Alive::check_lifetime).
    Alive(p: Target): Precond => AliveStorageArgs::check;
    Alive(p: Target, lifetime: Lifetime): Precond => AliveLifetimeArgs::check;
    Alive(p: Target, lifetime: Lifetime, n: Expr): Precond => AliveLifetimeArgs::check;

    /// A [live allocation](Allocated::check_subrange) covers the requested elements at `p`. A named allocator can be specified with `allocator = name`.
    /// See [byte](Allocated::check_bytes) and [element](Allocated::check_elements) checks for Rust hosts.
    Allocated[pointee](p: Target): Precond => AllocatedPointerArgs::check;
    Allocated(p: Target, T: Ty, n: Expr = 1): Precond => AllocatedElementsArgs::check;
    Allocated(p: Target, T: Ty, n: Expr = 1, allocator: Ident): Precond => AllocatedAllocatorArgs::check;

    /// Raw pointer updates are synchronized or atomic.
    AtomicUpdate(T: Ty): Precond => AtomicUpdateArgs::check;

    /// The type structurally excludes the named types. More than one exclusion is allowed.
    ContainNoType(T: Ty, excluded: Ident, ...): Precond => ContainNoTypeArgs::check;

    /// A [pointer movement](InBound::check_within) stays within its allocation,
    /// or a slice [index](InBound::check_index) or [range](InBound::check_range) fits.
    InBound[pointee](p: Target): Precond => InBoundPointerArgs::check;
    InBound(slice: Target, index: Expr): Precond [index_access] => InBoundSliceArgs::check;
    InBound(p: Target, T: Ty, count: Expr = 1): Precond => InBoundTypedPointerArgs::check;

    /// The index selects a valid element or range for a slice of this length.
    /// Rust hosts can check an [index](IndexInBound::check_index) or [half-open range](IndexInBound::check_half_open) directly.
    IndexInBound(index: Target, len: Expr): Postcond => IndexInBoundArgs::check;

    /// The two indices select disjoint elements.
    IndicesDisjoint(left: Target, right: Target): Postcond => IndicesDisjointArgs::check;

    /// Every index selects a valid element or range for this length.
    IndicesInBound(indices: Target, len: Expr): Precond => IndicesInBoundArgs::check;

    /// The selected elements are initialized and satisfy the type invariant of `T`. See [prefix coverage](Init::check_prefix) and [concrete accesses](Init::check_elements).
    Init[pointee](p: Target): Precond | Hazard | Option => InitPointerArgs::check;
    Init(p: Target, T: Ty, n: Expr = 1): Precond | Hazard | Option => InitElementsArgs::check;

    /// The type contains no interior mutability.
    NoInternalMut(T: Ty): Precond => NoInternalMutArgs::check;

    /// The type has [no internal or trailing padding](NoPadding::check_fields).
    NoPadding(T: Ty): Precond => NoPaddingArgs::check;

    /// The type contains no raw pointers.
    NoRawPtr(T: Ty): Precond => NoRawPtrArgs::check;

    /// The address of `p` is nonzero.
    NonNull(p: Target): Precond => NonNullArgs::check;

    /// The selected [memory ranges](NonOverlap::check_bytes) or
    /// [index ranges](NonOverlap::check_index_overlap) are pairwise disjoint.
    NonOverlap(indices: Target): Precond => NonOverlapIndicesArgs::check;
    NonOverlap(left: Target, right: Target): Precond => NonOverlapPointersArgs::check;
    NonOverlap(left: Target, right: Target, T: Ty): Precond => NonOverlapTypedPointersArgs::check;
    NonOverlap(left: Target, right: Target, T: Ty, n: Expr): Precond => NonOverlapElementsArgs::check;

    /// The memory is nonvolatile. See [the evidence check](NonVolatileArgs::check).
    NonVolatile(p: Target): Precond => NonVolatileArgs::check;
    NonVolatile(p: Target, T: Ty): Precond => NonVolatileArgs::check;
    NonVolatile(p: Target, T: Ty, n: Expr): Precond => NonVolatileArgs::check;

    /// The address of `p` is zero.
    Null(p: Target): Precond => NullArgs::check;

    /// The descriptor is open. Nonnegative numbers alone do not establish this.
    Opened(fd: Target): Precond => OpenedArgs::check;

    /// The pointee has [no other live owner](Owning::check).
    Owning(p: Target): Precond => OwningPointerArgs::check;
    Owning(p: Target, T: Ty): Precond => OwningTypedPointerArgs::check;
    Owning(p: Target, T: Ty, n: Expr): Precond => OwningElementsArgs::check;

    /// The pointee stays at its address for the required lifetime.
    Pinned(p: Target, lifetime: Lifetime): Precond | Hazard => PinnedArgs::check;

    /// The pointer came from [a matching transfer](PtrFrom::check) via `T::into_raw` on this path.
    PtrFrom(p: Target, T: Ty): Precond => PtrFromArgs::check;

    /// Shared mutations through `&T` are synchronized.
    RefSend(T: Ty): Precond => RefSendArgs::check;

    /// The type has the specified [size in bytes](Size::check_bytes).
    Size(T: Ty, bytes: Expr): Precond | Option => SizeArgs::check;

    /// The result retains the slice's allocation and starts at its address plus
    /// the selected element offset times the element size (zero for ZSTs).
    /// A single index selects one element. A slice selected by a normalized
    /// range retains its length in elements, including for empty ranges.
    /// [InBound] separately specifies whether the selection is valid.
    SliceOffset(result: Target, slice: Target, index: Target): Postcond => SliceOffsetArgs::check;

    /// Each destination-sized chunk of the source is a valid destination value.
    SubsliceTransmute(From: Ty, To: Ty): Precond => SubsliceTransmuteArgs::check;

    /// The type implements the named trait.
    Trait(T: Ty, bound: Ident): Precond | Option => TraitArgs::check;

    /// Each selected value satisfies the type invariant of `T`. See [type checks](Typed::check).
    Typed[pointee](p: Target): Precond => TypedPointerArgs::check;
    Typed(p: Target, T: Ty, n: Expr = 1): Precond => TypedElementsArgs::check;

    /// Interior mutation is exclusive to a unique owner.
    UniInternalMut(T: Ty): Precond => UniInternalMutArgs::check;

    /// Producing an uninitialized value requires a type that permits it immediately.
    Uninit(T: Ty): Hazard => UninitArgs::check;

    /// Execution cannot reach this point.
    Unreachable(): Precond => UnreachableArgs::check;

    /// The discriminant equals that of the requested variant.
    Unwrap(value: Target, variant: Ident): Precond => UnwrapArgs::check;

    /// Scan to the first NUL, or check a [bounded string](crate::strings::CStrMode).
    /// With a length, `with_nul` defaults to true.
    ValidCString(p: Target): Precond => ValidCStringScanArgs::check;
    ValidCString(p: Target, n: Expr, with_nul: Bool = true): Precond => ValidCStringBytesArgs::check;

    /// All supplied [numeric comparisons](crate::numeric::RelOp) hold, for example `ValidNum(i <= n)`.
    ValidNum(condition: Expr, ...): Precond => ValidNumArgs::check;

    /// Every integer lane is zero or has every bit set.
    ValidSimdMask(mask: Target): Precond => ValidSimdMaskArgs::check;

    /// The selected bytes form [valid UTF-8](crate::strings::valid_utf8).
    ValidString(p: Target, T: Ty, n: Expr): Precond | Hazard => ValidStringBytesArgs::check;
    ValidString(p: Target): Precond | Hazard => ValidStringIteratorArgs::check;

    /// Every valid source representation is [valid for the destination](ValidTransmute::check).
    ValidTransmute(From: Ty, To: Ty): Precond => ValidTransmuteArgs::check;

    /// The requested write respects read-only origins and active shared borrows.
    /// This does not establish alignment, pointer validity or ownership.
    Writable[pointee](p: Target): Precond | Hazard => WritableArgs::check;
    Writable(p: Target, n: Expr): Precond | Hazard => WritableArgs::check;
    Writable(p: Target, T: Ty, n: Expr = 1): Precond | Hazard => WritableArgs::check;
}
