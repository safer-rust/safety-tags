use super::helpers::order_predicates;
use super::{InBound, IndexInBound};
use crate::formula::Logic;
use crate::ir::{ContractExpr, PropertyArg};

order_predicates! {
    impl IndexInBound {
        /// Select one element from a slice.
        pub const fn check_index(index: usize, len: usize) -> bool {
            index < len
        }
        => InBound::check_index, index_expr;

        /// Select a half-open range that may be empty.
        pub const fn check_half_open(start: usize, end: usize, len: usize) -> bool {
            start <= end && end <= len
        }
        => InBound::check_range, half_open_expr;

        /// A normalized inclusive selection must advance past its start.
        pub const fn check_nonempty_range(start: usize, end: usize, len: usize) -> bool {
            start < end && end <= len
        }
        => InBound::check_nonempty_range, nonempty_range_expr;
    }
}

impl IndexInBound {
    /// Checked when a normalized range index selects elements from a slice.
    /// Exclusive ranges may be empty. A scalar or inclusive selection must advance.
    pub fn check_range<D: Logic>(
        d: &D,
        start: &D::Int,
        end: &D::Int,
        len: &D::Int,
        allow_empty: bool,
    ) -> D::Bool {
        if allow_empty {
            InBound::check_range(d, start, end, len)
        } else {
            InBound::check_nonempty_range(d, start, end, len)
        }
    }
}

impl super::IndexInBound {
    /// Resolve the index to a normalized element or half-open range.
    pub fn check_bound<'a, T, D, R>(
        args: &super::IndexInBoundArgs<'a, T, D, R>,
        index: impl FnOnce(&PropertyArg<T, D, R>) -> Option<super::SliceSelection<usize>>,
        len: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        Some(InBound::check_selection(
            &index(args.index)?,
            len(args.len)?,
        ))
    }
}
