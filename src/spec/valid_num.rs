use super::ValidNum;
use crate::formula::Logic;

impl ValidNum {
    /// Compare values after the verifier evaluates operands in their Rust types.
    pub fn check<T: Ord>(op: crate::numeric::RelOp, left: T, right: T) -> bool {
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
pub struct ValidNumEvidence<I> {
    pub operands: Vec<ComparisonOperands<I>>,
}

pub struct ComparisonOperands<I> {
    pub lhs: I,
    pub rhs: I,
    /// True when the host supplied a slice range's exclusive end as the left operand.
    pub exclusive_end: bool,
}

impl<T, D, R> super::ValidNumArgs<'_, T, D, R> {
    /// Resolve each pair in declaration order, preserving the declared comparison.
    /// A missing operand makes the whole request unresolved.
    pub fn check<I: Ord>(
        &self,
        mut resolve: impl FnMut(&crate::ir::NumericPredicate<T, D>) -> Option<ComparisonOperands<I>>,
    ) -> Option<bool> {
        if self.condition.is_empty() {
            return None;
        }
        self.condition.iter().try_fold(true, |all, predicate| {
            let operands = resolve(predicate)?;
            let op = predicate.op.for_lhs(operands.exclusive_end);
            Some(all & ValidNum::check(op, operands.lhs, operands.rhs))
        })
    }
}

impl<T, D, R> super::ValidNumArgs<'_, T, D, R> {
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: ValidNumEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        if evidence.operands.len() != self.condition.len() {
            return None;
        }
        ValidNum::all(
            self.condition
                .iter()
                .zip(evidence.operands)
                .map(|(predicate, operands)| {
                    predicate.op.for_lhs(operands.exclusive_end).compare(
                        &operands.lhs,
                        &operands.rhs,
                        |a, b| logic.equal(a, b),
                        |a, b| logic.less(a, b),
                        |a, b| logic.at_most(a, b),
                    )
                }),
        )
    }
}
