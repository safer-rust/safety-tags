use super::Allocated;
use super::helpers::order_predicates;
use crate::formula::Logic;
use crate::intrinsic::Allocation;
use crate::ir::{ContractExpr, PropertyArg};

/// Facts a host resolves from the source operands of an `Allocated` contract.
pub struct AllocatedEvidence<I, B = bool> {
    pub storage_accepted: B,
    pub base: I,
    pub size: I,
    pub address: I,
    pub access_bytes: I,
}

order_predicates! {
    impl Allocated {
        /// Check an access with exclusive endpoints after storage was accepted.
        /// An empty access may start at the allocation limit.
        pub const fn check_interval(base: u64, start: u64, end: u64, limit: u64) -> bool {
            base <= start && start <= end && end <= limit
        }
        => Allocated::check_interval_with, interval_expr;
    }
}

impl Allocated {
    /// Check a byte access using one verifier query. An unresolved allocation
    /// stays unknown even for an empty access. The pointer is never dereferenced.
    pub fn check_bytes<P>(
        pointer: P,
        bytes: u64,
        allocation: impl FnOnce(P) -> Option<Allocation>,
    ) -> Option<bool> {
        Some(match allocation(pointer)? {
            Allocation::Rejected => false,
            Allocation::Region {
                size_bytes,
                offset_bytes,
            } => Self::check_offset_range(size_bytes, offset_bytes, bytes),
        })
    }

    /// Use the target's element size. An overflowing extent cannot fit in
    /// any allocation represented by this interface.
    pub fn check_elements<P>(
        pointer: P,
        element_bytes: u64,
        count: u64,
        allocation: impl FnOnce(P) -> Option<Allocation>,
    ) -> Option<bool> {
        let Some(bytes) = element_bytes.checked_mul(count) else {
            return Some(false);
        };
        Self::check_bytes(pointer, bytes, allocation)
    }

    /// Check storage evidence before checking the access range. A parameter
    /// or a consumed `MaybeUninit` slot can supply independent evidence.
    pub fn check_storage(
        storage_live: bool,
        is_maybe_uninit_slot: impl FnOnce() -> bool,
        has_parameter_origin: impl FnOnce() -> bool,
    ) -> bool {
        storage_live || is_maybe_uninit_slot() || has_parameter_origin()
    }

    /// Check that the access fits within a known range. Use the same unit
    /// for both starts and lengths, such as bytes or element indices.
    pub fn check_subrange<D: Logic>(
        logic: &D,
        range_start: &D::Int,
        range_len: &D::Int,
        access_start: &D::Int,
        access_len: &D::Int,
    ) -> D::Bool {
        // Logic uses mathematical integers. The endpoint ordering also rejects
        // negative lengths without imposing machine-address wrapping.
        Self::check_interval_with(
            logic,
            range_start,
            access_start,
            &logic.add(access_start, access_len),
            &logic.add(range_start, range_len),
        )
    }

    /// Check a concrete byte offset from the allocation base. Overflow fails.
    pub fn check_offset_range(allocation_bytes: u64, offset_bytes: u64, access_bytes: u64) -> bool {
        offset_bytes
            .checked_add(access_bytes)
            .is_some_and(|end| Self::check_interval(0, offset_bytes, end, allocation_bytes))
    }
}

impl<I, B> AllocatedEvidence<I, B> {
    pub fn check_symbolic<L: Logic<Int = I>>(self, logic: &L) -> Option<L::Bool>
    where
        B: Into<super::EvidenceBool<L::Bool>>,
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let storage = self.storage_accepted.into();
        Some(storage.and(logic, || {
            Allocated::check_subrange(
                logic,
                &self.base,
                &self.size,
                &self.address,
                &self.access_bytes,
            )
        }))
    }
}

impl super::Allocated {
    /// Resolve the inferred byte extent and the allocation containing the pointer.
    pub fn check_bound_pointer<'a, T, D, R>(
        args: &super::AllocatedPointerArgs<'a, T, D, R>,
        bytes: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
        allocation: impl FnOnce(&PropertyArg<T, D, R>) -> Option<Allocation>,
    ) -> Option<bool> {
        Allocated::check_bytes(args.p, bytes(args.p)?, allocation)
    }
}

impl super::Allocated {
    /// A missing count uses the declared default. An unresolved expression stays unknown.
    pub fn check_bound_elements<'a, T, D, R>(
        args: &super::AllocatedElementsArgs<'a, T, D, R>,
        size: impl FnOnce(&T) -> Option<u64>,
        count: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
        allocation: impl FnOnce(&PropertyArg<T, D, R>) -> Option<Allocation>,
    ) -> Option<bool> {
        let n = crate::intrinsic::count(args.n, args.n_default, count)?;
        Allocated::check_elements(args.p, size(&args.t)?, n, allocation)
    }
}

impl super::Allocated {
    /// A missing count uses the declared default. An unresolved expression stays unknown.
    pub fn check_bound_allocator<'a, T, D, R>(
        args: &super::AllocatedAllocatorArgs<'a, T, D, R>,
        size: impl FnOnce(&T) -> Option<u64>,
        count: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
        allocation: impl FnOnce(&PropertyArg<T, D, R>, &str) -> Option<Allocation>,
    ) -> Option<bool> {
        let n = crate::intrinsic::count(args.n, args.n_default, count)?;
        Allocated::check_elements(args.p, size(&args.t)?, n, |p| allocation(p, args.allocator))
    }
}
