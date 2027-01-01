use super::{Align, NonNull, Null};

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
