use super::Unwrap;
use super::helpers::order_predicates;
use crate::formula::Logic;

pub struct UnwrapEvidence<I> {
    pub actual: I,
    /// Discriminant of the named variant, including explicit repr values.
    pub expected: I,
}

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
    /// Checked when the value and the requested variant have known discriminants.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: UnwrapEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(Unwrap::matches(logic, &evidence.actual, &evidence.expected))
    }
}
