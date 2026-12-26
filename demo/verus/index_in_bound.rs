use vstd::prelude::*;
verus! {
    proof fn range_contract(start: usize, end: usize, len: usize, result: bool) {
        assert(((!((result == true)) || ((start <= end) && (end <= len)))) == !(result && (end < start || len < end)));
    }
}
fn main() {}
