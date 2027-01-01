use super::ValidNum;
use crate::ir::NumericPredicate;
use crate::numeric::RelOp;

impl ValidNum {
    /// Compare values after the verifier evaluates operands in their Rust types.
    pub fn check<T: Ord>(op: RelOp, left: T, right: T) -> bool {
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

impl super::ValidNum {
    /// Check all comparisons on concrete operands. A missing operand returns
    /// `None` even when an earlier comparison was false.
    pub fn check_bound<'a, T, D, R, I: Ord>(
        args: &super::ValidNumArgs<'a, T, D, R>,
        mut resolve: impl FnMut(&NumericPredicate<T, D>) -> Option<ComparisonOperands<I>>,
    ) -> Option<bool> {
        let mut terms = args.condition.iter().map(|predicate| {
            let pair = resolve(predicate)?;
            let op = predicate.op.for_lhs(pair.exclusive_end);
            Some(ValidNum::check(op, pair.lhs, pair.rhs))
        });
        let first = terms.next()??;
        terms.try_fold(first, |all, term| Some(all & term?))
    }
}
