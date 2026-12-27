#![feature(register_tool)]
#![register_tool(rapx, safety)]

/// # Safety
/// Returning true must guarantee a valid index for the given length.
pub unsafe trait SliceIndex {
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: The comparison excludes the upper bound, including when len is zero.
#[rapx::verify]
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self < len
    }
}
