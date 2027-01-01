use super::Unwrap;
use super::helpers::order_predicates;
use crate::ir::PropertyArg;
order_predicates! {
    impl Unwrap {
        /// Compare discriminants after resolving the named variant.
        pub const fn check(actual: i128, expected: i128) -> bool {
            actual == expected
        }
        => Unwrap::matches, matches_expr;
    }
}

impl super::Unwrap {
    /// Resolve both discriminants using the enum's declared representation.
    pub fn check_bound<'a, T, D, R>(
        args: &super::UnwrapArgs<'a, T, D, R>,
        actual: impl FnOnce(&PropertyArg<T, D, R>) -> Option<i128>,
        expected: impl FnOnce(&str) -> Option<i128>,
    ) -> Option<bool> {
        Some(Unwrap::check(actual(args.value)?, expected(args.variant)?))
    }
}
