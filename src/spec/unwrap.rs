use super::Unwrap;
use super::helpers::order_predicates;
order_predicates! {
    impl Unwrap {
        /// Compare discriminants after resolving the named variant.
        pub const fn check(actual: i128, expected: i128) -> bool {
            actual == expected
        }
        => Unwrap::matches, matches_expr;
    }
}
