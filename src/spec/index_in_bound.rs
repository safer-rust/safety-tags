use super::helpers::order_predicates;
use super::{InBound, IndexInBound};
use crate::formula::Logic;

/// Slice selection facts resolved by a host from `IndexInBound` operands.
pub enum IndexInBoundEvidence<I> {
    Element {
        index: I,
        len: I,
    },
    Range {
        start: I,
        end: I,
        len: I,
        allow_empty: bool,
    },
}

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

impl<T, D, R> super::IndexInBoundArgs<'_, T, D, R> {
    /// Checked when a host resolves a declared index and length to a selection.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: IndexInBoundEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(match evidence {
            IndexInBoundEvidence::Element { index, len } => {
                InBound::check_index(logic, &index, &len)
            }
            IndexInBoundEvidence::Range {
                start,
                end,
                len,
                allow_empty,
            } => IndexInBound::check_range(logic, &start, &end, &len, allow_empty),
        })
    }
}
