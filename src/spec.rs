//! Built-in safety properties and their verification rules.
//!
//! Use a tag directly for concrete values, for example [`Align::check`].
//! Bind a property with [`Align::from_property`] or match a [`CheckRequest`].
//! Resolve its operands before calling the check.
//!
//! - [`NonNull::check`] checks a pointer without dereferencing it.
//! - [`Allocated::check_elements`] takes a resolved [allocation](crate::intrinsic::Allocation),
//!   element size and count.
//! - [`Typed::check`] accepts [`TypedEvidence`] for the access.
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

// Keep declarations in alphabetical order by Rust identifier.
define_properties! {
    /// Aliasing hazard originating at `p`. See [live reference conflicts](Alias::check_borrow).
    Alias(p: Target): Hazard => Alias::check;

    /// The address of `p` satisfies the alignment of `T`. See [`Align::check`].
    Align(p: Target, T: Ty = pointee(p)): Precond => Align::check;

    /// The pointee's storage [is live](Alive::check) at the point of use.
    /// With a lifetime argument, the source must also [outlive it](Alive::check_lifetime).
    Alive(p: Target): Precond => Alive::check as Storage;
    Alive(p: Target, lifetime: Lifetime): Precond => Alive::check_range as Lifetime;
    Alive(p: Target, lifetime: Lifetime, n: Expr): Precond => Alive::check_range as Lifetime;

    /// A [live allocation](Allocated::check_subrange) covers the requested elements at `p`. A named allocator can be specified with `allocator = name`.
    /// See [byte](Allocated::check_bytes) and [element](Allocated::check_elements) checks for Rust hosts.
    Allocated(p: Target): Precond => Allocated::check_bytes as Pointer;
    Allocated(p: Target, T: Ty = pointee(p), n: Expr = 1): Precond => Allocated::check_elements as Elements;
    Allocated(p: Target, T: Ty = pointee(p), n: Expr = 1, allocator: Ident): Precond => Allocated::check_elements as Allocator;

    /// Raw pointer updates are synchronized or atomic.
    AtomicUpdate(T: Ty): Precond => AtomicUpdate::check_bound;

    /// The type structurally excludes the named types. More than one exclusion is allowed.
    ContainNoType(T: Ty, excluded: Ident, ...): Precond => ContainNoType::check;

    /// A [pointer movement](InBound::check_within) stays within its allocation,
    /// or a slice [index](InBound::check_index) or [range](InBound::check_range) fits.
    InBound(p: Target): Precond => InBound::check_pointer as Pointer;
    InBound(slice: Target, index: Expr): Precond [index_access] => InBound::check_selection as Slice;
    InBound(p: Target, T: Ty = pointee(p), count: Expr = 1): Precond => InBound::check_typed_pointer as TypedPointer;

    /// The index selects a valid element or range for a slice of this length.
    /// Rust hosts can check an [index](IndexInBound::check_index) or [half-open range](IndexInBound::check_half_open) directly.
    IndexInBound(index: Target, len: Expr): Postcond => IndexInBound::check;

    /// The two indices select disjoint elements.
    IndicesDisjoint(left: Target, right: Target): Postcond => IndicesDisjoint::check;

    /// Every index selects a valid element or range for this length.
    IndicesInBound(indices: Target, len: Expr): Precond => IndicesInBound::check;

    /// The selected elements are initialized and satisfy the type invariant of `T`. See [prefix coverage](Init::check_prefix) and [concrete accesses](Init::check_elements).
    Init(p: Target): Precond | Hazard | Option => Init::check as Pointer;
    Init(p: Target, T: Ty = pointee(p), n: Expr = 1): Precond | Hazard | Option => Init::check as Elements;

    /// The type contains no interior mutability.
    NoInternalMut(T: Ty): Precond => NoInternalMut::check_bound;

    /// The type has [no internal or trailing padding](NoPadding::check_fields).
    NoPadding(T: Ty): Precond => NoPadding::check;

    /// The type contains no raw pointers.
    NoRawPtr(T: Ty): Precond => NoRawPtr::check;

    /// The address of `p` is nonzero.
    NonNull(p: Target): Precond => NonNull::check;

    /// The selected [memory ranges](NonOverlap::check_bytes) or
    /// [index ranges](NonOverlap::check_index_overlap) are pairwise disjoint.
    NonOverlap(indices: Target): Precond => NonOverlap::check_indices as Indices;
    NonOverlap(left: Target, right: Target): Precond => NonOverlap::check_bytes as Pointers;
    NonOverlap(left: Target, right: Target, T: Ty): Precond => NonOverlap::check_arrays as TypedPointers;
    NonOverlap(left: Target, right: Target, T: Ty, n: Expr): Precond => NonOverlap::check_arrays as Elements;

    /// The memory is nonvolatile. See [the evidence check](NonVolatile::check_bound).
    NonVolatile(p: Target): Precond => NonVolatile::check_bound;
    NonVolatile(p: Target, T: Ty): Precond => NonVolatile::check_bound;
    NonVolatile(p: Target, T: Ty, n: Expr): Precond => NonVolatile::check_bound;

    /// The address of `p` is zero.
    Null(p: Target): Precond => Null::check;

    /// The descriptor is open. Nonnegative numbers alone do not establish this.
    Opened(fd: Target): Precond => Opened::check_bound;

    /// The pointee has [no other live owner](Owning::check).
    Owning(p: Target): Precond => Owning::check_evidence as Pointer;
    Owning(p: Target, T: Ty): Precond => Owning::check_evidence as TypedPointer;
    Owning(p: Target, T: Ty, n: Expr): Precond => Owning::check_evidence as Elements;

    /// The pointee stays at its address for the required lifetime.
    Pinned(p: Target, lifetime: Lifetime): Precond | Hazard => Pinned::check_bound;

    /// The pointer came from [a matching transfer](PtrFrom::check) via `T::into_raw` on this path.
    PtrFrom(p: Target, T: Ty): Precond => PtrFrom::check_evidence;

    /// Shared mutations through `&T` are synchronized.
    RefSend(T: Ty): Precond => RefSend::check;

    /// The type has the specified [size in bytes](Size::check_bytes).
    Size(T: Ty, bytes: Expr): Precond | Option => Size::check_bytes;

    /// The result retains the slice's allocation and starts at its address plus
    /// the selected element offset times the element size (zero for ZSTs).
    /// A single index selects one element. A slice selected by a normalized
    /// range retains its length in elements, including for empty ranges.
    /// [InBound] separately specifies whether the selection is valid.
    SliceOffset(result: Target, slice: Target, index: Target): Postcond => SliceOffset::check;

    /// Each destination-sized chunk of the source is a valid destination value.
    SubsliceTransmute(From: Ty, To: Ty): Precond => SubsliceTransmute::check_evidence;

    /// The type implements the named trait.
    Trait(T: Ty, bound: Ident): Precond | Option => Trait::check_evidence;

    /// Each selected value satisfies the type invariant of `T`. See [type checks](Typed::check).
    Typed(p: Target): Precond => Typed::check as Pointer;
    Typed(p: Target, T: Ty = pointee(p), n: Expr = 1): Precond => Typed::check as Elements;

    /// Interior mutation is exclusive to a unique owner.
    UniInternalMut(T: Ty): Precond => UniInternalMut::check_evidence;

    /// Producing an uninitialized value requires a type that permits it immediately.
    Uninit(T: Ty): Hazard => Uninit::check;

    /// Execution cannot reach this point.
    Unreachable(): Precond => Unreachable::check;

    /// The discriminant equals that of the requested variant.
    Unwrap(value: Target, variant: Ident): Precond => Unwrap::check;

    /// Scan to the first NUL, or check a [bounded string](crate::strings::CStrMode).
    /// With a length, `with_nul` defaults to true.
    ValidCString(p: Target): Precond => ValidCString::check as Scan;
    ValidCString(p: Target, n: Expr, with_nul: Bool = true): Precond => ValidCString::check as Bytes;

    /// All supplied [numeric comparisons](crate::numeric::RelOp) hold, for example `ValidNum(i <= n)`.
    ValidNum(condition: Expr, ...): Precond => ValidNum::check_all;

    /// Every integer lane is zero or has every bit set.
    ValidSimdMask(mask: Target): Precond => ValidSimdMask::check;

    /// The selected bytes form [valid UTF-8](crate::strings::valid_utf8).
    ValidString(p: Target, T: Ty, n: Expr): Precond | Hazard => ValidString::check as Bytes;
    ValidString(p: Target): Precond | Hazard => ValidString::check as Iterator;

    /// Every valid source representation is [valid for the destination](ValidTransmute::check).
    ValidTransmute(From: Ty, To: Ty): Precond => ValidTransmute::check;

    /// The requested write respects read-only origins and active shared borrows.
    /// This does not establish alignment, pointer validity or ownership.
    Writable(p: Target): Precond | Hazard => Writable::check;
    Writable(p: Target, n: Expr): Precond | Hazard => Writable::check;
    Writable(p: Target, T: Ty = pointee(p), n: Expr = 1): Precond | Hazard => Writable::check;
}
