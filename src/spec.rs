//! Built-in safety predicates, their call forms and verification rules.
//! `check` and `check_*` methods interpret supplied evidence. Formula builders
//! use the host's logic. The host resolves types and proves symbolic conditions.
//! `Pinned` and `Opened` require evidence beyond the numeric pointer or descriptor.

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
mod unreachable;
mod unwrap;
mod valid_c_string;
mod valid_num;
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
pub use owning::OwningEvidence as OwningElementsEvidence;
pub use owning::OwningEvidence as OwningPointerEvidence;
pub use owning::OwningEvidence as OwningTypedPointerEvidence;
pub use owning::OwningEvidence;
pub use ptr_from::PtrFromEvidence;
pub(crate) use signature::DefaultArg;
pub use signature::{
    ArgKind, CheckKind, ContractKind, FormError, FormLowering, LifetimeArg, NamedPropertyArgs,
    PropertySpec, bool_arg, find_spec, tag_name_for_kind,
};
pub use slice_offset::{SliceOffsetEvidence, SliceResult, SliceShape};
pub use subslice_transmute::SubsliceTransmuteEvidence;
pub use r#trait::TraitEvidence;
pub use typed::TypedEvidence as TypedElementsEvidence;
pub use typed::TypedEvidence as TypedPointerEvidence;
pub use typed::{
    ElementCount, FieldWrapper, PayloadAccess, StoredType, StructField, StructFields, TypedEvidence,
};
pub use uni_internal_mut::UniInternalMutEvidence;
pub use valid_num::ComparisonOperands;
pub use valid_transmute::ValidTransmuteEvidence;
pub use write_access::WriteAccess;

// Keep declarations in alphabetical order by Rust identifier.
define_properties! {
    /// Aliasing hazard originating at `p`. See [live reference conflicts](Alias::check_borrow).
    Alias(p: Target): Hazard => check(AliasEvidence<'_>);

    /// The address of `p` is a multiple of the alignment of `T`.
    Align(p: Target, T: Ty): Precond => predicate(AlignArgs::check);

    /// The pointee's storage [is live](Alive::check) at the point of use.
    /// With a lifetime argument, the source must also [outlive it](Alive::check_lifetime).
    Alive(p: Target): Precond => intrinsic(AliveStorageArgs::check);
    Alive(p: Target, lifetime: Lifetime): Precond => intrinsic(AliveLifetimeArgs::check);

    /// A [live allocation](Allocated::check_subrange) covers the requested elements at `p`. A named allocator can be specified with `allocator = name`.
    /// See [byte](Allocated::check_bytes) and [element](Allocated::check_elements) checks for Rust hosts.
    Allocated(p: Target): Precond => intrinsic(AllocatedPointerArgs::check);
    Allocated(p: Target, T: Ty, n: Expr = 1): Precond => intrinsic(AllocatedElementsArgs::check);
    Allocated(p: Target, T: Ty, n: Expr = 1, allocator: Ident): Precond => intrinsic(AllocatedAllocatorArgs::check);

    /// Raw pointer updates are synchronized or atomic.
    AtomicUpdate(T: Ty): Precond => predicate(AtomicUpdateArgs::check);

    /// The type structurally excludes the named types. More than one exclusion is allowed.
    ContainNoType(T: Ty, excluded: Ident, ...): Precond => intrinsic(ContainNoTypeArgs::check);

    /// A [pointer movement](InBound::check_within) stays within its allocation,
    /// or a slice [index](InBound::check_index) or [range](InBound::check_range) fits.
    InBound(p: Target): Precond => intrinsic(InBoundPointerArgs::check);
    InBound(slice: Target, index: Expr): Precond [index_access] => predicate(InBoundSliceArgs::check);
    InBound(p: Target, T: Ty, count: Expr = 1): Precond => intrinsic(InBoundTypedPointerArgs::check);

    /// The index selects a valid element or range for a slice of this length.
    /// Rust hosts can check an [index](IndexInBound::check_index) or [half-open range](IndexInBound::check_half_open) directly.
    IndexInBound(index: Target, len: Expr): Postcond => predicate(IndexInBoundArgs::check);

    /// The two indices select disjoint elements.
    IndicesDisjoint(left: Target, right: Target): Postcond => predicate(IndicesDisjointArgs::check);

    /// Every index selects a valid element or range for this length.
    IndicesInBound(indices: Target, len: Expr): Precond => predicate(IndicesInBoundArgs::check);

    /// The selected elements are initialized and satisfy the type invariant of `T`. See [prefix coverage](Init::check_prefix) and [concrete accesses](Init::check_elements).
    Init(p: Target): Precond | Hazard | Option => intrinsic(InitPointerArgs::check);
    Init(p: Target, T: Ty, n: Expr = 1): Precond | Hazard | Option => intrinsic(InitElementsArgs::check);

    /// The type contains no interior mutability.
    NoInternalMut(T: Ty): Precond => predicate(NoInternalMutArgs::check);

    /// The type has [no internal or trailing padding](NoPadding::check_fields).
    NoPadding(T: Ty): Precond => check(NoPaddingEvidence);

    /// The type contains no raw pointers.
    NoRawPtr(T: Ty): Precond => intrinsic(NoRawPtrArgs::check);

    /// The address of `p` is nonzero.
    NonNull(p: Target): Precond => predicate(NonNullArgs::check);

    /// The selected [memory ranges](NonOverlap::check_bytes) or
    /// [index ranges](NonOverlap::check_index_overlap) are pairwise disjoint.
    NonOverlap(indices: Target): Precond => predicate(NonOverlapIndicesArgs::check);
    NonOverlap(left: Target, right: Target): Precond => predicate(NonOverlapPointersArgs::check);
    NonOverlap(left: Target, right: Target, T: Ty): Precond => predicate(NonOverlapTypedPointersArgs::check);
    NonOverlap(left: Target, right: Target, T: Ty, n: Expr): Precond => predicate(NonOverlapElementsArgs::check);

    /// The memory is nonvolatile. [The placeholder](NonVolatile::check_nothing) assumes this.
    NonVolatile(p: Target): Precond => intrinsic(NonVolatileArgs::check);
    NonVolatile(p: Target, T: Ty): Precond => intrinsic(NonVolatileArgs::check);
    NonVolatile(p: Target, T: Ty, n: Expr): Precond => intrinsic(NonVolatileArgs::check);

    /// The address of `p` is zero.
    Null(p: Target): Precond => predicate(NullArgs::check);

    /// The descriptor is open. Nonnegative numbers alone do not establish this.
    Opened(fd: Target): Precond => intrinsic(OpenedArgs::check);

    /// The pointee has [no other live owner](Owning::check).
    Owning(p: Target): Precond => check(OwningPointerEvidence);
    Owning(p: Target, T: Ty): Precond => check(OwningTypedPointerEvidence);
    Owning(p: Target, T: Ty, n: Expr): Precond => check(OwningElementsEvidence);

    /// The pointee stays at its address for the required lifetime.
    Pinned(p: Target, lifetime: Lifetime): Precond | Hazard => intrinsic(PinnedArgs::check);

    /// The pointer came from [a matching transfer](PtrFrom::check) via `T::into_raw` on this path.
    PtrFrom(p: Target, T: Ty): Precond => check(PtrFromEvidence);

    /// Shared mutations through `&T` are synchronized.
    RefSend(T: Ty): Precond => intrinsic(RefSendArgs::check);

    /// The type has the specified [size in bytes](Size::bytes) or the indicated sizedness.
    Size(T: Ty, sizedness: Ident): Precond | Option => predicate(SizeSizednessArgs::check);
    Size(T: Ty, bytes: Expr): Precond | Option => predicate(SizeBytesArgs::check);

    /// The result retains the slice's allocation and starts at its address plus
    /// the selected element offset times the element size (zero for ZSTs).
    /// A single index selects one element. A slice selected by a normalized
    /// range retains its length in elements, including for empty ranges.
    /// [InBound] separately specifies whether the selection is valid.
    SliceOffset(result: Target, slice: Target, index: Target): Postcond => intrinsic(SliceOffsetArgs::check);

    /// Each destination-sized chunk of the source is a valid destination value.
    SubsliceTransmute(From: Ty, To: Ty): Precond => check(SubsliceTransmuteEvidence<T>);

    /// The type implements the named trait.
    Trait(T: Ty, bound: Ident): Precond | Option => check(TraitEvidence);

    /// Each selected value satisfies the type invariant of `T`. See [type checks](Typed::check).
    Typed(p: Target): Precond => check(TypedPointerEvidence<'_, T>);
    Typed(p: Target, T: Ty, n: Expr = 1): Precond => check(TypedElementsEvidence<'_, T>);

    /// Interior mutation is exclusive to a unique owner.
    UniInternalMut(T: Ty): Precond => check(UniInternalMutEvidence);

    /// Execution cannot reach this point.
    Unreachable(): Precond => predicate(UnreachableArgs::check);

    /// The discriminant equals that of the requested variant.
    Unwrap(value: Target, variant: Ident): Precond => predicate(UnwrapArgs::check);

    /// Scan to the first NUL, or check a [bounded string](crate::strings::CStrMode).
    /// With a length, `with_nul` defaults to true.
    ValidCString(p: Target): Precond => intrinsic(ValidCStringScanArgs::check);
    ValidCString(p: Target, n: Expr, with_nul: Bool = true): Precond => intrinsic(ValidCStringBytesArgs::check);

    /// All supplied [numeric comparisons](crate::numeric::RelOp) hold, for example `ValidNum(i <= n)`.
    ValidNum(condition: Expr, ...): Precond => predicate(ValidNumArgs::check);

    /// The selected bytes form [valid UTF-8](crate::strings::valid_utf8).
    ValidString(p: Target, T: Ty, n: Expr): Precond | Hazard => intrinsic(ValidStringBytesArgs::check);
    ValidString(p: Target): Precond | Hazard => intrinsic(ValidStringIteratorArgs::check);

    /// Every valid source representation is [valid for the destination](ValidTransmute::check).
    ValidTransmute(From: Ty, To: Ty): Precond => check(ValidTransmuteEvidence);
}
