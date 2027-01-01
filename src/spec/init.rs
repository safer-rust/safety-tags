use super::helpers::order_predicates;
use super::{Allocated, InBound, Init};
use crate::formula::Logic;
use crate::intrinsic::Initialized;
use crate::ir::{ContractExpr, PropertyArg};

order_predicates! {
    impl Init {
        /// The nonnegative element count must fit both the slice and
        /// the established initialized prefix. Use zero for an absent prefix.
        pub const fn check_prefix_bounds(len: u64, count: u64, initialized: u64) -> bool {
            count <= len && count <= initialized
        }
        => Init::check_prefix_bounds_with, prefix_bounds_expr;
    }
}

impl Init {
    /// Check a subrange of a known initialized prefix, in elements.
    /// The caller establishes storage validity and the element type.
    pub fn check_elements(initialized: u64, offset: u64, count: u64) -> bool {
        Allocated::check_offset_range(initialized, offset, count)
    }

    /// Checked before proving initialization of a tracked allocation.
    /// A non-live allocation proceeds only when it denotes a `MaybeUninit` slot;
    /// this check alone does not establish initialized contents.
    pub fn check_storage(live: bool, maybe_uninit: impl FnOnce() -> bool) -> bool {
        live || maybe_uninit()
    }

    /// Checked when accessing the payload of a `MaybeUninit` slot.
    /// Complete byte evidence takes precedence over an unwritten origin.
    /// Otherwise the caller can continue with prefix or field evidence.
    pub fn check_maybe_uninit(
        all_bytes_written: impl FnOnce() -> bool,
        unwritten_origin: impl FnOnce() -> bool,
    ) -> Option<bool> {
        if all_bytes_written() {
            Some(true)
        } else {
            unwritten_origin().then_some(false)
        }
    }

    /// Checked when selecting an initialized prefix of an allocation.
    pub fn check_prefix_len<D: Logic>(d: &D, len: &D::Int, count: &D::Int) -> D::Bool {
        InBound::check_range(d, &d.zero(), count, len)
    }

    /// Checked when reusing a typed prefix. Without a recorded prefix only an empty request qualifies.
    pub fn check_established_prefix<D: Logic>(
        d: &D,
        len: &D::Int,
        count: &D::Int,
        prefix: Option<&D::Int>,
    ) -> D::Bool {
        let zero = d.zero();
        d.at_most(&zero, count)
            & Self::check_prefix_bounds_with(d, len, count, prefix.unwrap_or(&zero))
    }

    /// Checked when a copied byte prefix is used as initialization evidence.
    /// Byte coverage is independent of type validity.
    pub fn check_copied_bytes<D: Logic>(
        d: &D,
        count: &D::Int,
        bytes: &D::Int,
        available: &D::Int,
    ) -> D::Bool {
        d.at_most(&d.zero(), count) & d.at_most(bytes, available)
    }

    /// Checked when an access must fit inside an initialized prefix.
    /// Use the same unit for all operands.
    pub fn check_prefix<D: Logic>(d: &D, len: &D::Int, index: &D::Int, count: &D::Int) -> D::Bool {
        Allocated::check_subrange(d, &d.zero(), len, index, count)
    }

    /// Checked when a byte offset must align with and fit in an initialized prefix.
    /// The caller resolves a positive stride and the byte offset modulo that stride.
    pub fn check_at_byte<D: Logic>(
        d: &D,
        len: &D::Int,
        offset: &D::Int,
        count: &D::Int,
        stride: &D::Int,
        remainder: &D::Int,
    ) -> D::Bool {
        d.equal(remainder, &d.zero())
            & Self::check_prefix(d, &d.mul(len, stride), offset, &d.mul(count, stride))
    }

    /// A single write into MaybeUninit initializes only the object at offset zero.
    pub fn check_written_object<T: Eq>(
        offset: Option<u64>,
        written: Option<T>,
        expected: Option<T>,
    ) -> bool {
        offset == Some(0) && written.is_some() && written == expected
    }

    /// A whole-allocation flag cannot replace field or MaybeUninit evidence.
    pub fn check_whole(initialized: bool, maybe_uninit: bool, needs_fields: bool) -> bool {
        initialized && !maybe_uninit && !needs_fields
    }
}

/// A prefix of initialized elements with established type validity.
/// All quantities use the same unit.
pub struct InitEvidence<I, B = bool> {
    pub live: B,
    pub maybe_uninit: bool,
    pub initialized: I,
    pub offset: I,
    pub count: I,
}

impl<I, B> InitEvidence<I, B> {
    pub fn check_symbolic<L: Logic<Int = I>>(self, logic: &L) -> Option<L::Bool>
    where
        B: Into<super::EvidenceBool<L::Bool>>,
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let storage = if self.maybe_uninit {
            super::EvidenceBool::Known(true)
        } else {
            self.live.into()
        };
        Some(storage.and(logic, || {
            Init::check_prefix(logic, &self.initialized, &self.offset, &self.count)
        }))
    }
}

impl Initialized {
    fn covers(&self, count: u64) -> bool {
        Init::check_storage(self.live, || self.maybe_uninit)
            && Init::check_elements(self.initialized, self.offset, count)
    }
}

impl super::Init {
    /// Resolve the prefix and inferred number of elements in the same unit.
    pub fn check_bound_pointer<'a, T, D, R>(
        args: &super::InitPointerArgs<'a, T, D, R>,
        query: impl FnOnce(&PropertyArg<T, D, R>) -> Option<(Initialized, u64)>,
    ) -> Option<bool> {
        let (prefix, count) = query(args.p)?;
        Some(prefix.covers(count))
    }
}

impl super::Init {
    pub fn check_bound_elements<'a, T, D, R>(
        args: &super::InitElementsArgs<'a, T, D, R>,
        count: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
        query: impl FnOnce(&PropertyArg<T, D, R>, &T) -> Option<Initialized>,
    ) -> Option<bool> {
        let n = crate::intrinsic::count(args.n, args.n_default, count)?;
        Some(query(args.p, &args.t)?.covers(n))
    }
}
