use super::{IndicesDisjoint, NonOverlap};
use crate::formula::Logic;

/// Normalized unsigned index range. An absent end extends to the slice end.
pub struct IndexRange<I> {
    pub start: I,
    pub end: Option<I>,
}

impl<I> IndexRange<I> {
    pub(crate) fn endpoints(&self) -> (&I, Option<&I>) {
        (&self.start, self.end.as_ref())
    }
}

pub struct IndicesDisjointEvidence<I> {
    pub left: IndexRange<I>,
    pub right: IndexRange<I>,
}

impl IndicesDisjoint {
    /// Check normalized indices. An absent upper bound extends to the slice end.
    pub fn check(left: &IndexRange<usize>, right: &IndexRange<usize>) -> bool {
        match (left.end, right.end) {
            (Some(b), Some(e)) => !NonOverlap::indices_overlap(left.start, b, right.start, e),
            (Some(b), None) => b <= right.start,
            (None, Some(e)) => e <= left.start,
            (None, None) => false,
        }
    }

    /// Checked when both indices have known range representations.
    pub fn check_ranges<D: Logic>(
        d: &D,
        left: (&D::Int, Option<&D::Int>),
        right: (&D::Int, Option<&D::Int>),
    ) -> D::Bool
    where
        D::Bool: std::ops::Not<Output = D::Bool>,
    {
        !NonOverlap::check_index_overlap(d, left, right)
    }
    /// Checked when opaque indices may overlap in either orientation.
    /// Both orientations must exclude overlap.
    pub fn check_opaque<B: std::ops::BitOr<Output = B> + std::ops::Not<Output = B>>(
        overlap_forward: B,
        overlap_reverse: B,
    ) -> B {
        !(overlap_forward | overlap_reverse)
    }
}

impl<T, D, R> super::IndicesDisjointArgs<'_, T, D, R> {
    /// Checked when both operands resolve to ranges in the same index domain.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: IndicesDisjointEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(IndicesDisjoint::check_ranges(
            logic,
            evidence.left.endpoints(),
            evidence.right.endpoints(),
        ))
    }
}
