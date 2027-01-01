use super::{InBound, IndicesInBound, SliceSelection};
use crate::formula::Logic;
use crate::ir::{ContractExpr, PropertyArg};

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

impl super::IndicesInBound {
    /// Resolve all selections. An incomplete list must return None.
    pub fn check_bound<'a, T, D, R>(
        args: &super::IndicesInBoundArgs<'a, T, D, R>,
        indices: impl FnOnce(&PropertyArg<T, D, R>) -> Option<Vec<SliceSelection<usize>>>,
        len: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        Some(IndicesInBound::check(
            &indices(args.indices)?,
            len(args.len)?,
        ))
    }
}
