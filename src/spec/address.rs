use super::{Align, NonNull, Null};
use crate::ir::PropertyArg;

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
    /// Resolve the data address of the declared pointer.
    pub fn check(
        &self,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
    ) -> Option<bool> {
        Some(Null::check(address(self.p)?))
    }
}

impl<T, D, R> super::NonNullArgs<'_, T, D, R> {
    /// Resolve the data address of the declared pointer.
    pub fn check(
        &self,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
    ) -> Option<bool> {
        Some(NonNull::check(address(self.p)?))
    }
}

impl<T, D, R> super::AlignArgs<'_, T, D, R> {
    /// Resolve the data address of the declared pointer.
    pub fn check(
        &self,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
        alignment: impl FnOnce(&T) -> Option<u64>,
    ) -> Option<bool> {
        Align::check(address(self.p)?, alignment(&self.t)?)
    }
}
