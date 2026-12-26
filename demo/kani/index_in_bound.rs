#![feature(get_disjoint_mut_helpers)]
extern crate core;
use core::slice::GetDisjointMutIndex;

#[kani::proof]
fn range_is_in_bounds_ensures_index_in_bound() {
    let (start, end, len): (usize, usize, usize) = kani::any();
    let result = (start..end).is_in_bounds(len);
    assert!((!(result == true) || ((start <= end) && (end <= len))));
}

#[kani::proof]
fn range_contract() {
    let (start, end, len, result): (usize, usize, usize, bool) = kani::any();
    assert!(
        (!(result == true) || ((start <= end) && (end <= len)))
            == !(result && (end < start || len < end))
    );
}
