#![register_tool(safety)]
mod range;

#[kani::proof]
fn check_is_in_bounds() {
    let (value, len): (usize, usize) = kani::any();
    let index = &value;
    kani::assume(0 < len);
    let result = range::is_in_bounds(index, len);
    assert!(!result || *index < len);
}
