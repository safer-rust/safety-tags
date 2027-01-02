use super::ValidNum;
use crate::numeric::RelOp;

impl ValidNum {
    /// Compare values after the verifier evaluates operands in their Rust types.
    pub fn compare<T: Ord>(op: RelOp, left: T, right: T) -> bool {
        op.compare(&left, &right, T::eq, T::lt, T::le)
    }

    /// Every comparison must hold. Empty lists are invalid contracts.
    pub fn all<B: std::ops::BitAnd<Output = B>>(terms: impl IntoIterator<Item = B>) -> Option<B> {
        terms.into_iter().reduce(|a, b| a & b)
    }
}

/// Resolved operands in declaration order. The comparison operators come from the IR.
pub struct ComparisonOperands<I> {
    pub lhs: I,
    pub rhs: I,
    /// True when the host supplied a slice range's exclusive end as the left operand.
    pub exclusive_end: bool,
}

impl ValidNum {
    /// Require every comparison to resolve, even after an earlier false result.
    pub fn check<I: Ord>(
        terms: impl IntoIterator<Item = Option<(RelOp, ComparisonOperands<I>)>>,
    ) -> Option<bool> {
        let mut results = terms.into_iter().map(|term| {
            let (op, pair) = term?;
            Some(Self::compare(
                op.for_lhs(pair.exclusive_end),
                pair.lhs,
                pair.rhs,
            ))
        });
        let first = results.next()??;
        results.try_fold(first, |all, result| Some(all & result?))
    }
}
