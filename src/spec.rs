//! Built-in safety properties and their verification rules.
//!
//! Use a tag directly for concrete values, for example [`Align::check`].
//! Bind a property with [`Align::from_property`] or match a [`CheckRequest`].
//! Resolve its operands before calling the check.
//!
//! - [`NonNull::check`] checks a pointer without dereferencing it.
//! - [`Allocated::check`] takes a resolved [allocation](crate::intrinsic::Allocation),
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
pub use alias::{Access, AccessEvent, AliasResult, AliasState};
pub use alive::{AliveLifetimeEvidence, AliveStorageEvidence, StorageEvidence};
pub use allocated::AllocatedEvidence;
pub use helpers::EvidenceBool;
pub use in_bound::{InBoundInput, SliceSelection};
pub use indices_disjoint::IndexRange;
pub use init::InitEvidence;
pub use no_padding::NoPaddingEvidence;
pub use non_overlap::NonOverlapEvidence;
use safety_tags_macros::define_properties;
pub(crate) use signature::DefaultArg;
pub use signature::{
    ArgKind, ContractKind, FormError, FormLowering, LifetimeArg, NamedPropertyArgs, PropertySpec,
    bool_arg, find_spec, tag_name_for_kind,
};
pub use size::{NonZST, ZST};
pub use slice_offset::{SliceOffsetEvidence, SliceResult, SliceShape};
pub use typed::{
    ElementCount, FieldWrapper, PayloadAccess, StoredType, StructField, StructFields, TypedEvidence,
};
pub use valid_num::ComparisonOperands;

// Keep declarations in alphabetical order by Rust identifier.
define_properties! {
    /// Aliasing hazard originating at `p`. The first [event](AccessEvent)
    /// selects the operation checked by [`Alias::check`].
    Alias(p: Target): Hazard;

    /// The address of `p` satisfies the alignment of `T`. See [`Align::check`].
    Align<T = pointee(p)>(p: Target): Precond;

    /// The pointee's storage [is live](Alive::check) at the point of use.
    /// With a lifetime argument, the source must also [outlive it](Alive::check_lifetime).
    Alive(p: Target): Precond;
    Alive<'a>(p: Target): Precond;
    Alive<'a>(p: Target, n: Expr): Precond;

    /// A [live allocation](Allocated::check_subrange) covers the requested elements at `p`. A named allocator can be specified with `allocator = name`.
    /// See [byte](Allocated::check_bytes) and [element](Allocated::check) checks for Rust hosts.
    Allocated(p: Target): Precond;
    Allocated<T = pointee(p)>(p: Target, n: Expr = 1): Precond;
    Allocated<T = pointee(p)>(p: Target, n: Expr = 1, allocator: Ident): Precond;

    /// Raw pointer updates are synchronized or atomic.
    AtomicUpdate<T>(): Precond;

    /// The type structurally excludes the named types. More than one exclusion is allowed.
    ContainNoType<T>(excluded: Ident, ...): Precond;

    /// A [pointer movement](InBound::check_within) stays within its allocation,
    /// or a slice [index](InBound::check_index) or [range](InBound::check_range) fits.
    InBound(p: Target): Precond;
    InBound(slice: Target, index: Expr): Precond [index_access];
    InBound<T = pointee(p)>(p: Target, count: Expr = 1): Precond;

    /// The index selects a valid element or range for a slice of this length.
    /// Rust hosts can check an [index](IndexInBound::check_index) or [half-open range](IndexInBound::check_half_open) directly.
    IndexInBound(index: Target, len: Expr): Postcond;

    /// The two indices select disjoint elements.
    IndicesDisjoint(left: Target, right: Target): Postcond;

    /// Every index selects a valid element or range for this length.
    IndicesInBound(indices: Target, len: Expr): Precond;

    /// The selected elements are initialized and satisfy the type invariant of `T`. See [prefix coverage](Init::check_prefix) and [concrete accesses](Init::check_elements).
    Init(p: Target): Precond | Hazard | Option;
    Init<T = pointee(p)>(p: Target, n: Expr = 1): Precond | Hazard | Option;

    /// The type contains no interior mutability.
    NoInternalMut<T>(): Precond;

    /// The type has [no internal or trailing padding](NoPadding::check_fields).
    NoPadding<T>(): Precond;

    /// The type contains no raw pointers.
    NoRawPtr<T>(): Precond;

    /// The address of `p` is nonzero.
    NonNull(p: Target): Precond;

    /// The selected [memory ranges](NonOverlap::check_bytes) or
    /// [index ranges](NonOverlap::check_index_overlap) are pairwise disjoint.
    NonOverlap(indices: Target): Precond;
    NonOverlap(left: Target, right: Target): Precond;
    NonOverlap<T>(left: Target, right: Target): Precond;
    NonOverlap<T>(left: Target, right: Target, n: Expr): Precond;

    /// The memory is nonvolatile. See [the evidence check](NonVolatile::check).
    NonVolatile(p: Target): Precond;
    NonVolatile<T>(p: Target): Precond;
    NonVolatile<T>(p: Target, n: Expr): Precond;

    /// The address of `p` is zero.
    Null(p: Target): Precond;

    /// The descriptor is open. Nonnegative numbers alone do not establish this.
    Opened(fd: Target): Precond;

    /// The pointee has [no other live owner](Owning::check).
    Owning(p: Target): Precond;
    Owning<T>(p: Target): Precond;
    Owning<T>(p: Target, n: Expr): Precond;

    /// The pointee stays at its address for the required lifetime.
    Pinned<'a>(p: Target): Precond | Hazard;

    /// The pointer came from [a matching transfer](PtrFrom::check) via `T::into_raw` on this path.
    PtrFrom<T>(p: Target): Precond;

    /// Shared mutations through `&T` are synchronized.
    RefSend<T>(): Precond;

    /// The type has the specified [size in bytes](Size::check_bytes).
    Size<T>(bytes: Expr): Precond | Option;

    /// The result retains the slice's allocation and starts at its address plus
    /// the selected element offset times the element size (zero for ZSTs).
    /// A single index selects one element. A slice selected by a normalized
    /// range retains its length in elements, including for empty ranges.
    /// [InBound] separately specifies whether the selection is valid.
    SliceOffset(result: Target, slice: Target, index: Target): Postcond;

    /// Each destination-sized chunk of the source is a valid destination value.
    SubsliceTransmute<From, To>(): Precond;

    /// The type implements the named trait, written as `T: Copy` in contracts.
    Trait<T>(bound: Ident): Precond | Option;

    /// Each selected value satisfies the type invariant of `T`. See [type checks](Typed::check).
    Typed(p: Target): Precond;
    Typed<T = pointee(p)>(p: Target, n: Expr = 1): Precond;

    /// Interior mutation is exclusive to a unique owner.
    UniInternalMut<T>(): Precond;

    /// Producing an uninitialized value requires a type that permits it immediately.
    Uninit<T>(): Hazard;

    /// Execution cannot reach this point.
    Unreachable(): Precond;

    /// The discriminant equals that of the requested variant.
    Unwrap(value: Target, variant: Ident): Precond;

    /// Scan to the first NUL, or check a [bounded string](crate::strings::CStrMode).
    /// With a length, `with_nul` defaults to true.
    ValidCString(p: Target): Precond;
    ValidCString(p: Target, n: Expr, with_nul: Bool = true): Precond;

    /// All supplied [numeric comparisons](crate::numeric::RelOp) hold, for example `ValidNum(i <= n)`.
    ValidNum(condition: Expr, ...): Precond;

    /// Every integer lane is zero or has every bit set.
    ValidSimdMask(mask: Target): Precond;

    /// The selected bytes form [valid UTF-8](crate::strings::valid_utf8).
    ValidString<T>(p: Target, n: Expr): Precond | Hazard;
    ValidString(p: Target): Precond | Hazard;

    /// Every valid source representation is [valid for the destination](ValidTransmute::check).
    ValidTransmute<From, To>(): Precond;

    /// The requested write respects read-only origins and active shared borrows.
    /// This does not establish alignment, pointer validity or ownership.
    Writable(p: Target): Precond | Hazard;
    Writable(p: Target, n: Expr): Precond | Hazard;
    Writable<T = pointee(p)>(p: Target, n: Expr = 1): Precond | Hazard;
}
