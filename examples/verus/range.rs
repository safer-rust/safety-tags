#![register_tool(safety)]
use vstd::prelude::*;

#[verus_spec(result =>
    requires 0 < len,
    ensures !result || *index < len,
)]
#[safety::requires(ValidNum(len > 0))]
#[safety::ensures(IndexInBound(index, len) if return)]
pub fn is_in_bounds(index: &usize, len: usize) -> bool {
    *index <= len - 1
}
