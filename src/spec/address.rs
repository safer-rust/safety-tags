use super::{Align, NonNull, Null};
use crate::formula::Logic;
use crate::predicate::AddressPredicate;

pub struct NonNullEvidence<I> {
    pub address: I,
}

pub type NullEvidence<I> = NonNullEvidence<I>;

pub struct AlignEvidence<I> {
    pub address: I,
    /// Positive alignment of the declared type, including zero-sized types.
    pub alignment: I,
}

impl Null {
    /// Test the resolved data address, ignoring pointer metadata.
    pub const fn check(address: u64) -> bool {
        address == 0
    }
}

impl NonNull {
    /// A nonzero address alone does not establish a live allocation.
    pub const fn check(address: u64) -> bool {
        !Null::check(address)
    }
}

impl Align {
    /// A missing or zero alignment cannot establish an alignment obligation.
    pub fn check(address: u64, alignment: u64) -> Option<bool> {
        Some(address.checked_rem(alignment)? == 0)
    }
}

impl<T, D, R> super::NullArgs<'_, T, D, R> {
    /// Checked when the host resolves the address of `p`.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: NullEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(logic.equal(&evidence.address, &logic.zero()))
    }
}

impl<T, D, R> super::NonNullArgs<'_, T, D, R> {
    /// Checked when the host resolves the address of `p`.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: NonNullEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(!logic.equal(&evidence.address, &logic.zero()))
    }
}

impl<T, D, R> super::AlignArgs<'_, T, D, R> {
    /// Checked when both the address of `p` and the alignment of `T` are known.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: AlignEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        AddressPredicate::ALIGNED.evaluate(logic, &evidence.address, Some(&evidence.alignment))
    }
}
