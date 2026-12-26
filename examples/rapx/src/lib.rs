#![feature(get_disjoint_mut_helpers, register_tool)]
#![register_tool(rapx, safety)]

use core::slice::GetDisjointMutIndex;

#[rapx::verify]
#[safety::ensures(IndexInBound(index, len), kind = "postcond")]
pub fn guarded_index(index: &core::ops::Range<usize>, len: usize) {
    assert!(index.is_in_bounds(len));
}
