use super::helpers::order_predicates;
use super::{IndexRange, IndicesDisjoint, NonOverlap};
use crate::formula::{Logic, byte_len};

/// Resolved indices, byte ranges or two arrays with a common element count.
pub enum NonOverlapEvidence<I = usize, A = u64> {
    Indices(Vec<IndexRange<I>>),
    References(Vec<(A, A)>),
    Arrays {
        left: A,
        right: A,
        element_size: A,
        count: A,
    },
}

fn pairwise<L: Logic, A>(logic: &L, values: &[A], check: impl Fn(&A, &A) -> L::Bool) -> L::Bool {
    let mut all = logic.truth();
    for (i, left) in values.iter().enumerate() {
        for right in &values[i + 1..] {
            all = all & check(left, right);
        }
    }
    all
}

order_predicates! {
    impl NonOverlap {
        /// Empty byte intervals never overlap. Endpoints are exclusive and
        /// wide enough to hold a u64 address plus a u64 byte length.
        pub const fn check_intervals(a: u128, a_end: u128, b: u128, b_end: u128) -> bool {
            a_end <= a || b_end <= b || a_end <= b || b_end <= a
        }
        => NonOverlap::check_intervals_with, intervals_expr;

        /// Slice indices use strict endpoint comparisons, even for an empty
        /// range strictly inside another range. Both ends must be known.
        pub const fn indices_overlap(a: usize, a_end: usize, b: usize, b_end: usize) -> bool {
            a < b_end && b < a_end
        }
        => NonOverlap::indices_overlap_with, indices_overlap_expr;
    }
}

impl NonOverlap {
    /// Compare two byte regions in the same address space. Allocation
    /// validity and access permissions are separate obligations.
    pub fn check_bytes(left: u64, left_bytes: u64, right: u64, right_bytes: u64) -> bool {
        let (a, b) = (u128::from(left), u128::from(right));
        Self::check_intervals(
            a,
            a + u128::from(left_bytes),
            b,
            b + u128::from(right_bytes),
        )
    }

    /// Checked when two byte ranges must be disjoint.
    /// Nonpositive extents are treated as empty and cannot overlap.
    pub fn check_regions<D: Logic>(
        d: &D,
        left: &D::Int,
        left_bytes: &D::Int,
        right: &D::Int,
        right_bytes: &D::Int,
    ) -> D::Bool {
        Self::check_intervals_with(
            d,
            left,
            &d.add(left, left_bytes),
            right,
            &d.add(right, right_bytes),
        )
    }

    /// Checked when distinct allocation roots can establish disjointness.
    /// An unknown root or two views of the same root require a range proof.
    pub fn check_distinct_roots<T: Eq>(left: Option<T>, right: Option<T>) -> bool {
        matches!((left, right), (Some(a), Some(b)) if a != b)
    }

    /// Checked when `NonOverlap(a, b, T, count)` covers the same element count
    /// from both pointers.
    pub fn check_elements<D: Logic>(
        d: &D,
        left: &D::Int,
        right: &D::Int,
        elem_size: &D::Int,
        count: &D::Int,
    ) -> D::Bool {
        let bytes = byte_len(d, count, elem_size);
        Self::check_regions(d, left, &bytes, right, &bytes)
    }

    /// Checked when deciding whether two slice index ranges overlap.
    /// Returns an overlap condition, which callers negate to prove disjointness.
    /// Index ranges follow the slice index contract. An empty index range strictly
    /// inside another range still intersects it for this check. An absent upper
    /// endpoint means that the range extends to the end of the slice.
    pub fn check_index_overlap<D: Logic>(
        d: &D,
        left: (&D::Int, Option<&D::Int>),
        right: (&D::Int, Option<&D::Int>),
    ) -> D::Bool {
        match (left.1, right.1) {
            (Some(b), Some(e)) => Self::indices_overlap_with(d, left.0, b, right.0, e),
            (Some(b), None) => d.less(right.0, b),
            (None, Some(e)) => d.less(left.0, e),
            (None, None) => d.truth(),
        }
    }
}

impl NonOverlap {
    /// Checked when the host resolves all members or both pointer extents.
    pub fn check_symbolic<L: Logic>(
        logic: &L,
        evidence: NonOverlapEvidence<L::Int, L::Int>,
    ) -> L::Bool
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        match evidence {
            NonOverlapEvidence::Arrays {
                left,
                right,
                element_size,
                count,
            } => Self::check_elements(logic, &left, &right, &element_size, &count),
            NonOverlapEvidence::Indices(values) => pairwise(logic, &values, |a, b| {
                IndicesDisjoint::check_ranges(logic, a.endpoints(), b.endpoints())
            }),
            NonOverlapEvidence::References(values) => pairwise(logic, &values, |a, b| {
                NonOverlap::check_regions(logic, &a.0, &a.1, &b.0, &b.1)
            }),
        }
    }

    /// Array lengths that overflow the byte representation are unknown.
    pub fn check(evidence: &NonOverlapEvidence) -> Option<bool> {
        fn all<A>(v: &[A], ok: impl Fn(&A, &A) -> bool) -> bool {
            v.iter()
                .enumerate()
                .all(|(i, a)| v[i + 1..].iter().all(|b| ok(a, b)))
        }
        Some(match evidence {
            NonOverlapEvidence::Indices(v) => all(v, IndicesDisjoint::check),
            NonOverlapEvidence::References(v) => {
                all(v, |a, b| Self::check_bytes(a.0, a.1, b.0, b.1))
            }
            NonOverlapEvidence::Arrays {
                left,
                right,
                element_size,
                count,
            } => {
                let bytes = element_size.checked_mul(*count)?;
                Self::check_bytes(*left, bytes, *right, bytes)
            }
        })
    }
}
