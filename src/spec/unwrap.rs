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

impl<T, D, R> super::UnwrapArgs<'_, T, D, R> {
    /// Resolve both discriminants using the enum's declared representation.
    pub fn check(
        &self,
        actual: impl FnOnce(&PropertyArg<T, D, R>) -> Option<i128>,
        expected: impl FnOnce(&str) -> Option<i128>,
    ) -> Option<bool> {
        Some(Unwrap::check(actual(self.value)?, expected(self.variant)?))
    }
}
