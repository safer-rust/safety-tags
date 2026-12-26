use super::{InBound, IndicesInBound, SliceSelection};
use crate::formula::Logic;

/// All selections in the declared array and the length of the indexed slice.
pub struct IndicesInBoundEvidence<I> {
    pub selections: Vec<SliceSelection<I>>,
    pub len: I,
}

impl IndicesInBound {
    /// The caller must supply the complete set of normalized selections.
    pub fn check(selections: &[SliceSelection<usize>], len: usize) -> bool {
        selections
            .iter()
            .all(|index| InBound::check_selection(index, len))
    }

    /// Checked when selecting a prefix of the index array.
    pub fn check_prefix<D: Logic>(d: &D, n: &D::Int, capacity: &D::Int) -> D::Bool {
        InBound::check_range(d, &d.zero(), n, capacity)
    }

    /// Checked when validating each index in the selected prefix against the target length.
    pub fn check_member<D: Logic>(d: &D, index: &D::Int, n: &D::Int) -> D::Bool {
        d.at_most(&d.zero(), index) & InBound::check_index(d, index, n)
    }
}

impl<T, D, R> super::IndicesInBoundArgs<'_, T, D, R> {
    /// Checked when every selection can be enumerated. A partial list is insufficient.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: IndicesInBoundEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(
            evidence
                .selections
                .iter()
                .fold(logic.truth(), |all, selection| {
                    all & InBound::check_slice(logic, selection, &evidence.len)
                }),
        )
    }
}
