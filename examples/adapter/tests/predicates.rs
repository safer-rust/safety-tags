#[path = "../../kani/range.rs"]
mod range;

use range::is_in_bounds;

#[test]
fn requires_nonzero_length() {
    assert!(!is_in_bounds::requires(&0, 0));
    assert!(is_in_bounds::requires(&0, 1));
}

#[test]
fn only_true_results_require_an_in_bounds_index() {
    assert!(is_in_bounds::ensures(&3, 4, is_in_bounds(&3, 4)));
    assert!(is_in_bounds::ensures(&4, 4, false));
    assert!(!is_in_bounds::ensures(&4, 4, true));
}
