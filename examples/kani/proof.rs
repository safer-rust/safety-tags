mod range;
use range::is_in_bounds;

#[kani::proof]
fn check_is_in_bounds() {
    let (value, len): (usize, usize) = kani::any();
    let index = &value;
    kani::assume(is_in_bounds::requires(index, len));
    let result = is_in_bounds(index, len);
    assert!(is_in_bounds::ensures(index, len, result));
}
