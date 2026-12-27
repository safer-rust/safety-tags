#![feature(register_tool)]
#![register_tool(rapx, safety)]

/// # Safety
/// For nonzero lengths, returning true must guarantee a valid index.
pub unsafe trait SliceIndex {
    #[safety::requires(ValidNum(len > 0))]
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: For nonzero lengths, len - 1 is the last valid index.
#[rapx::verify]
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self <= len - 1
    }
}
