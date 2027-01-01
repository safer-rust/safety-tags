use super::helpers::order_predicates;
use super::{IndexRange, IndicesDisjoint, NonOverlap, NonOverlapArgs};
use crate::formula::{Logic, byte_len};
use crate::ir::{ContractExpr, PropertyArg};

/// Complete collection of normalized indices or reference byte ranges.
pub enum NonOverlapIndicesEvidence<I> {
    Indices(Vec<IndexRange<I>>),
    References(Vec<(I, I)>),
}

pub struct PointerOperands<'a, T, D, R> {
    pub left: &'a PropertyArg<T, D, R>,
    pub right: &'a PropertyArg<T, D, R>,
    pub ty: Option<T>,
    pub count: Option<&'a ContractExpr<T, D>>,
}

impl<'a, T, D, R> NonOverlapArgs<'a, T, D, R> {
    /// Common operands of the pointer forms. An omitted count means one element.
    pub fn pointers(self) -> Option<PointerOperands<'a, T, D, R>> {
        let (left, right, ty, count) = match self {
            Self::Indices(_) => return None,
            Self::Pointers(a) => (a.left, a.right, None, None),
            Self::TypedPointers(a) => (a.left, a.right, Some(a.t), None),
            Self::Elements(a) => (a.left, a.right, Some(a.t), Some(a.n)),
        };
        Some(PointerOperands {
            left,
            right,
            ty,
            count,
        })
    }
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

impl super::NonOverlap {
    /// Checked when the host resolves all members or both pointer extents.
    pub fn check_symbolic_indices<'a, T, D, R, L: Logic>(
        _args: &super::NonOverlapIndicesArgs<'a, T, D, R>,
        logic: &L,
        evidence: NonOverlapIndicesEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(match evidence {
            NonOverlapIndicesEvidence::Indices(values) => pairwise(logic, &values, |a, b| {
                IndicesDisjoint::check_ranges(logic, a.endpoints(), b.endpoints())
            }),
            NonOverlapIndicesEvidence::References(values) => pairwise(logic, &values, |a, b| {
                NonOverlap::check_regions(logic, &a.0, &a.1, &b.0, &b.1)
            }),
        })
    }
}

impl super::NonOverlap {
    /// Check every pair of normalized indices or reference byte ranges.
    pub fn check_bound_indices<'a, T, D, R>(
        args: &super::NonOverlapIndicesArgs<'a, T, D, R>,
        resolve: impl FnOnce(&PropertyArg<T, D, R>) -> Option<NonOverlapIndicesEvidence<usize>>,
    ) -> Option<bool> {
        fn all<A>(v: &[A], ok: impl Fn(&A, &A) -> bool) -> bool {
            v.iter()
                .enumerate()
                .all(|(i, a)| v[i + 1..].iter().all(|b| ok(a, b)))
        }
        Some(match resolve(args.indices)? {
            NonOverlapIndicesEvidence::Indices(v) => all(&v, IndicesDisjoint::check),
            NonOverlapIndicesEvidence::References(v) => all(&v, |a, b| {
                NonOverlap::check_bytes(a.0 as u64, a.1 as u64, b.0 as u64, b.1 as u64)
            }),
        })
    }
}
impl super::NonOverlap {
    /// Resolve each pointer to its address and inferred byte extent.
    pub fn check_bound_pointers<'a, T, D, R>(
        args: &super::NonOverlapPointersArgs<'a, T, D, R>,
        mut region: impl FnMut(&PropertyArg<T, D, R>) -> Option<(u64, u64)>,
    ) -> Option<bool> {
        let (a, n) = region(args.left)?;
        let (b, m) = region(args.right)?;
        Some(NonOverlap::check_bytes(a, n, b, m))
    }
}
impl super::NonOverlap {
    pub fn check_bound_typed_pointers<'a, T, D, R>(
        args: &super::NonOverlapTypedPointersArgs<'a, T, D, R>,
        mut address: impl FnMut(&PropertyArg<T, D, R>) -> Option<u64>,
        size: impl FnOnce(&T) -> Option<u64>,
    ) -> Option<bool> {
        let n = size(&args.t)?;
        Some(NonOverlap::check_bytes(
            address(args.left)?,
            n,
            address(args.right)?,
            n,
        ))
    }
}
impl super::NonOverlap {
    pub fn check_bound_elements<'a, T, D, R>(
        args: &super::NonOverlapElementsArgs<'a, T, D, R>,
        mut address: impl FnMut(&PropertyArg<T, D, R>) -> Option<u64>,
        size: impl FnOnce(&T) -> Option<u64>,
        count: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
    ) -> Option<bool> {
        let n = size(&args.t)?.checked_mul(count(args.n)?)?;
        Some(NonOverlap::check_bytes(
            address(args.left)?,
            n,
            address(args.right)?,
            n,
        ))
    }
}
