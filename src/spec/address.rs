use super::{Align, NonNull, Null};
use crate::ir::PropertyArg;

impl Null {
    /// Check the data pointer without dereferencing it.
    pub const fn check<T: ?Sized>(p: *const T) -> bool {
        p.is_null()
    }

    /// Test the resolved data address, ignoring pointer metadata.
    pub const fn check_address(address: u64) -> bool {
        address == 0
    }
}

impl NonNull {
    /// A non-null pointer may still be dangling.
    pub const fn check<T: ?Sized>(p: *const T) -> bool {
        !Null::check(p)
    }

    /// A nonzero address alone does not establish a live allocation.
    pub const fn check_address(address: u64) -> bool {
        !Null::check_address(address)
    }
}

impl Align {
    /// Check `Align(p, T)` without dereferencing `p`. The source pointer may
    /// have a different pointee type. A null address satisfies alignment.
    ///
    /// ```
    /// use safety_tags::spec::Align;
    ///
    /// let words = [0_u32; 2];
    /// let p: *const u8 = words.as_ptr().cast();
    /// assert!(Align::check::<u32>(p));
    /// ```
    pub fn check<T>(p: *const impl Sized) -> bool {
        p.cast::<T>().is_aligned()
    }

    /// Check a resolved address and byte alignment. Zero alignment returns `None`.
    pub fn check_address(address: u64, alignment: u64) -> Option<bool> {
        Some(address.checked_rem(alignment)? == 0)
    }
}

impl super::Null {
    /// Resolve the data address of the declared pointer.
    pub fn check_bound<'a, T, D, R>(
        args: &super::NullArgs<'a, T, D, R>,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
    ) -> Option<bool> {
        Some(Null::check_address(address(args.p)?))
    }
}

impl super::NonNull {
    /// Resolve the data address of the declared pointer.
    pub fn check_bound<'a, T, D, R>(
        args: &super::NonNullArgs<'a, T, D, R>,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
    ) -> Option<bool> {
        Some(NonNull::check_address(address(args.p)?))
    }
}

impl super::Align {
    /// Resolve the data address of the declared pointer.
    pub fn check_bound<'a, T, D, R>(
        args: &super::AlignArgs<'a, T, D, R>,
        address: impl FnOnce(&PropertyArg<T, D, R>) -> Option<u64>,
        alignment: impl FnOnce(&T) -> Option<u64>,
    ) -> Option<bool> {
        Align::check_address(address(args.p)?, alignment(&args.t)?)
    }
}
