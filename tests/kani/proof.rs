#![register_tool(safety)]

use safety_tags::{
    intrinsic::Allocation,
    spec::{Allocated, IndexInBound, Init, NonOverlap},
};

/// # Safety
/// Returning true must guarantee a valid index for the given length.
pub unsafe trait SliceIndex {
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: The comparison excludes the upper bound, including when len is zero.
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self < len
    }
}

#[kani::proof]
fn check_is_in_bounds() {
    let (index, len): (usize, usize) = kani::any();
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

#[path = "../../demo/address.rs"]
mod address;
use address::word_address;

#[kani::proof_for_contract(word_address)]
fn verify_word_address() {
    let addr: usize = kani::any();
    unsafe { word_address(core::ptr::without_provenance(addr)) };
}
