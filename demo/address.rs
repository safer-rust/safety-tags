//! Address preconditions for the RAPx demo.

/// # Safety
/// The address must be nonzero and aligned for a `u32`.
#[safety_tags::requires(Align::<u32>(p))]
#[safety_tags::requires(NonNull(p))]
pub unsafe fn word_address(p: *const u8) -> usize {
    let addr = p.addr();
    assert_ne!(addr, 0);
    assert_eq!(addr % align_of::<u32>(), 0);
    addr
}
