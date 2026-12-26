use super::ValidNum;
use crate::formula::Logic;
use crate::ir::NumericPredicate;
use crate::numeric::RelOp;

impl ValidNum {
    /// Compare values after the verifier evaluates operands in their Rust types.
    pub fn check<T: Ord>(op: RelOp, left: T, right: T) -> bool {
        op.compare(&left, &right, T::eq, T::lt, T::le)
    }

    /// Checked when reducing a SIMD mask. Each lane must be zero or all ones.
    /// The host supplies the all-ones value for the lane width and signedness.
    pub fn mask_lane<D: Logic>(d: &D, lane: &D::Int, all_ones: &D::Int) -> D::Bool {
        d.equal(lane, &d.zero()) | d.equal(lane, all_ones)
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

impl<T, D, R> super::ValidNumArgs<'_, T, D, R> {
    /// Resolve every comparison, even when a previous comparison failed.
    fn compare_all<I, B: std::ops::BitAnd<Output = B>>(
        &self,
        mut resolve: impl FnMut(&NumericPredicate<T, D>) -> Option<ComparisonOperands<I>>,
        compare: impl Fn(RelOp, I, I) -> B,
    ) -> Option<B> {
        let mut terms = self.condition.iter().map(|predicate| {
            let pair = resolve(predicate)?;
            let op = predicate.op.for_lhs(pair.exclusive_end);
            Some(compare(op, pair.lhs, pair.rhs))
        });
        let first = terms.next()??;
        terms.try_fold(first, |all, term| Some(all & term?))
    }

    /// A missing operand makes the whole request unresolved.
    pub fn check<I: Ord>(
        &self,
        resolve: impl FnMut(&NumericPredicate<T, D>) -> Option<ComparisonOperands<I>>,
    ) -> Option<bool> {
        self.compare_all(resolve, ValidNum::check)
    }

    /// Use the declared operators with the verifier's integer terms.
    pub fn check_symbolic<L: Logic>(
        &self,
        logic: &L,
        resolve: impl FnMut(&NumericPredicate<T, D>) -> Option<ComparisonOperands<L::Int>>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        self.compare_all(resolve, |op, lhs, rhs| {
            op.compare(
                &lhs,
                &rhs,
                |a, b| logic.equal(a, b),
                |a, b| logic.less(a, b),
                |a, b| logic.at_most(a, b),
            )
        })
    }
}
