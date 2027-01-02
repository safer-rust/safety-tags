use super::helpers::order_predicates;
use super::{InBound, IndexInBound, SliceSelection};
use crate::formula::Logic;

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
    /// Check a normalized element or half-open range against the slice length.
    pub fn check(index: &super::SliceSelection<usize>, len: usize) -> bool {
        match *index {
            SliceSelection::Element(index) => Self::check_index(index, len),
            SliceSelection::Range { start, end } => {
                Self::check_half_open(start, end.unwrap_or(len), len)
            }
        }
    }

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
