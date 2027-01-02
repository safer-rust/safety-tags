use super::{Align, NonNull, Null};

impl Null {
    /// Check the data pointer without dereferencing it.
    pub const fn check<T: ?Sized>(p: *const T) -> bool {
        p.is_null()
    }
}

impl NonNull {
    /// A non-null pointer may still be dangling.
    pub const fn check<T: ?Sized>(p: *const T) -> bool {
        !Null::check(p)
    }
}

impl Align {
    /// Check `Align::<T>(p)` without dereferencing `p`. The source pointer may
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
}
