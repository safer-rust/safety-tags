#![register_tool(safety)]

use safety_tags::{
    intrinsic::Allocation,
    ir::RelOp,
    spec::{Allocated, IndexInBound, Init, NonOverlap, ValidNum},
};

/// # Safety
/// For nonzero lengths, returning true must guarantee a valid index.
pub unsafe trait SliceIndex {
    #[safety::requires(ValidNum(len > 0))]
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: For nonzero lengths, len - 1 is the last valid index.
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self <= len - 1
    }
}

#[kani::proof]
fn check_is_in_bounds() {
    let (index, len): (usize, usize) = kani::any();
    kani::assume(ValidNum::check(RelOp::Gt, len, 0));
    let result = index.is_in_bounds(len);
    assert!(!result || IndexInBound::check_index(index, len));
}

#[kani::proof]
fn check_index_predicate() {
    let (index, len, result): (usize, usize, bool) = kani::any();
    let expected = !result || index < len;
    assert_eq!(!result || IndexInBound::check_index(index, len), expected);
}

fn region(size_bytes: u64) -> impl FnOnce(u64) -> Option<Allocation> {
    move |offset_bytes| {
        Some(Allocation::Region {
            size_bytes,
            offset_bytes,
        })
    }
}

#[kani::proof]
fn check_allocation_extent() {
    let (size, offset, bytes): (u64, u64, u64) = kani::any();
    let covered = Allocated::check_bytes(offset, bytes, region(size));
    assert_eq!(covered, Some(offset <= size && bytes <= size - offset));
}

#[kani::proof]
fn check_element_extent() {
    let (size, offset, count): (u64, u64, u64) = kani::any();
    let width = size_of::<u32>() as u64;
    let covered = Allocated::check_elements(offset, width, count, region(size));
    assert_eq!(
        covered,
        Some(offset <= size && count <= (size - offset) / width)
    );
}

#[kani::proof]
fn check_initialized_prefix() {
    let (len, initialized, offset, count): (u64, u64, u64, u64) = kani::any();
    assert_eq!(
        Init::check_prefix_bounds(len, count, initialized),
        count <= len.min(initialized)
    );
    assert_eq!(
        Init::check_elements(initialized, offset, count),
        offset <= initialized && count <= initialized - offset
    );
}

#[kani::proof]
fn check_non_overlap() {
    let (a, n, b, m): (u64, u64, u64, u64) = kani::any();
    let separate = if a <= b { n <= b - a } else { m <= a - b };
    assert_eq!(
        NonOverlap::check_bytes(a, n, b, m),
        n == 0 || m == 0 || separate
    );
}
