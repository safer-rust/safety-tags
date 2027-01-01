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

#[path = "../../address.rs"]
mod address;

#[rapx::verify]
pub fn aligned_word(word: &u32) -> usize {
    // SAFETY: A reference to a u32 has a nonzero, suitably aligned address.
    unsafe { address::word_address(core::ptr::from_ref(word).cast()) }
}
