use super::SliceOffset;
use crate::formula::{Logic, element_address};

/// Both lengths are required for a slice. Missing metadata leaves the check unresolved.
pub enum SliceShape<I> {
    Thin,
    Slice { actual: I, expected: I },
}

pub type SliceResult<'a, I> = SliceShape<&'a I>;

/// Resolve only when the result and slice share an allocation.
pub struct SliceOffsetEvidence<I, N = I> {
    pub result_addr: I,
    pub slice_addr: I,
    pub start: I,
    pub stride: I,
    pub shape: SliceShape<N>,
}

impl SliceOffset {
    /// Compare resolved addresses in the same allocation. A slice result
    /// must also carry the expected length. Bounds are checked separately.
    pub fn check(
        result_addr: u64,
        slice_addr: u64,
        start: u64,
        stride: u64,
        shape: SliceShape<usize>,
    ) -> bool {
        let expected = start
            .checked_mul(stride)
            .and_then(|n| slice_addr.checked_add(n));
        expected == Some(result_addr)
            && match shape {
                SliceShape::Thin => true,
                SliceShape::Slice { actual, expected } => actual == expected,
            }
    }

    /// Checked when a normalized index and a common allocation are already known.
    /// Bounds are a separate obligation.
    pub fn check_condition<D: Logic>(
        d: &D,
        result_addr: &D::Int,
        slice_addr: &D::Int,
        start: &D::Int,
        stride: &D::Int,
        shape: SliceResult<'_, D::Int>,
    ) -> D::Bool {
        let (expected, _) = element_address(d, slice_addr, start, stride);
        let address_matches = d.equal(result_addr, &expected);
        match shape {
            SliceResult::Thin => address_matches,
            SliceResult::Slice { actual, expected } => address_matches & d.equal(actual, expected),
        }
    }
}

impl super::SliceOffset {
    /// Checked when the index is normalized and the result shape is known.
    pub fn check_symbolic<'a, T, D, R, L: Logic>(
        _args: &super::SliceOffsetArgs<'a, T, D, R>,
        logic: &L,
        evidence: SliceOffsetEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let shape = match &evidence.shape {
            SliceShape::Thin => SliceResult::Thin,
            SliceShape::Slice { actual, expected } => SliceResult::Slice { actual, expected },
        };
        Some(SliceOffset::check_condition(
            logic,
            &evidence.result_addr,
            &evidence.slice_addr,
            &evidence.start,
            &evidence.stride,
            shape,
        ))
    }
}

impl super::SliceOffset {
    /// Return None unless the result and the slice share an allocation.
    pub fn check_bound<'a, T, D, R>(
        args: &super::SliceOffsetArgs<'a, T, D, R>,
        resolve: impl FnOnce(
            &super::SliceOffsetArgs<'a, T, D, R>,
        ) -> Option<SliceOffsetEvidence<u64, usize>>,
    ) -> Option<bool> {
        let e = resolve(args)?;
        Some(SliceOffset::check(
            e.result_addr,
            e.slice_addr,
            e.start,
            e.stride,
            e.shape,
        ))
    }
}
