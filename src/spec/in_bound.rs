use super::InBound;
use crate::formula::Logic;

/// A resolved slice index. Bounds are unsigned and ends are exclusive.
/// An omitted end denotes the slice length, including for a full slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceSelection<I> {
    Element(I),
    Range { start: I, end: Option<I> },
}

/// Resolved region required by a pointer `InBound` contract.
pub struct InBoundPointerEvidence<I> {
    pub base: I,
    pub size: I,
    pub pointer: I,
    pub extent: I,
    pub backward: bool,
}

/// Resolved selection required by a slice `InBound` contract.
pub struct InBoundSliceEvidence<I> {
    pub selection: SliceSelection<I>,
    pub len: I,
}

/// Typed pointer access uses the same resolved region as a pointer access.
pub type InBoundTypedPointerEvidence<I> = InBoundPointerEvidence<I>;

impl InBound {
    /// Check a movement from a known offset in one allocation, in bytes.
    pub fn check_offset(size: u64, offset: u64, extent: u64, backward: bool) -> bool {
        if backward {
            extent <= offset && offset <= size
        } else {
            super::Allocated::check_offset_range(size, offset, extent)
        }
    }

    /// Check a normalized slice selection. A missing upper bound means the slice end.
    pub fn check_selection(selection: &SliceSelection<usize>, len: usize) -> bool {
        match *selection {
            SliceSelection::Element(index) => super::IndexInBound::check_index(index, len),
            SliceSelection::Range { start, end } => {
                super::IndexInBound::check_half_open(start, end.unwrap_or(len), len)
            }
        }
    }

    /// Checked when a slice access specifies a symbolic start and optional count.
    /// The span is measured in elements, even for ZSTs.
    /// Unlike unsigned indices, these terms need explicit lower bounds.
    /// A missing count selects one element. A zero count permits the end.
    pub fn check_slice_span<D: Logic>(
        d: &D,
        start: &D::Int,
        count: Option<&D::Int>,
        len: &D::Int,
    ) -> D::Bool {
        d.at_most(&d.zero(), start)
            & match count {
                Some(n) => Self::check_range(d, start, &d.add(start, n), len),
                None => Self::check_index(d, start, len),
            }
    }

    /// Checked when an exclusive slice end or byte extent may equal its limit.
    pub fn check_prefix<D: Logic>(d: &D, end: &D::Int, len: &D::Int) -> D::Bool {
        d.at_most(end, len)
    }

    /// Checked when a forward pointer access must fit inside an allocation.
    /// The limit is the exclusive allocation endpoint.
    pub fn check_forward<D: Logic>(
        d: &D,
        base: &D::Int,
        limit: &D::Int,
        p: &D::Int,
        extent: &D::Int,
    ) -> D::Bool {
        d.at_most(base, p) & d.at_most(&d.add(p, extent), limit)
    }

    /// Checked when a backward pointer access must stay above the allocation base.
    pub fn check_backward<D: Logic>(
        d: &D,
        base: &D::Int,
        limit: &D::Int,
        p: &D::Int,
        extent: &D::Int,
    ) -> D::Bool {
        d.at_most(base, &d.sub(p, extent)) & d.at_most(p, limit)
    }

    /// Checked when proving a slice access or assuming its contract in a callee.
    pub fn check_slice<D: Logic>(
        d: &D,
        selection: &SliceSelection<D::Int>,
        len: &D::Int,
    ) -> D::Bool {
        match selection {
            SliceSelection::Element(i) => Self::check_index(d, i, len),
            SliceSelection::Range {
                start,
                end: Some(end),
            } => Self::check_range(d, start, end, len),
            SliceSelection::Range { start, end: None } => Self::check_prefix(d, start, len),
        }
    }

    /// Checked when a pointer offset into a known-size region covers an extent.
    /// The full interval must fit inside [base, base + size].
    /// The caller resolves the direction and the extent in bytes or elements.
    pub fn check_within<D: Logic>(
        d: &D,
        base: &D::Int,
        size: &D::Int,
        pointer: &D::Int,
        extent: &D::Int,
        backward: bool,
    ) -> D::Bool {
        Self::check_between(d, base, &d.add(base, size), pointer, extent, backward)
    }

    /// Checked when a pointer movement has a resolved allocation base and end.
    /// This constructs the spatial condition without checking allocation lifetime.
    pub fn check_between<D: Logic>(
        d: &D,
        base: &D::Int,
        end: &D::Int,
        pointer: &D::Int,
        extent: &D::Int,
        backward: bool,
    ) -> D::Bool {
        if backward {
            Self::check_backward(d, base, end, pointer, extent)
        } else {
            Self::check_forward(d, base, end, pointer, extent)
        }
    }
}

impl<T, D, R> super::InBoundPointerArgs<'_, T, D, R> {
    /// Checked when a host resolves the declared pointer or slice operands.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: InBoundPointerEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let InBoundPointerEvidence {
            base,
            size,
            pointer,
            extent,
            backward,
        } = evidence;
        Some(InBound::check_within(
            logic, &base, &size, &pointer, &extent, backward,
        ))
    }
}

impl<T, D, R> super::InBoundTypedPointerArgs<'_, T, D, R> {
    /// Checked when a host resolves the declared pointer or slice operands.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: InBoundTypedPointerEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let InBoundPointerEvidence {
            base,
            size,
            pointer,
            extent,
            backward,
        } = evidence;
        Some(InBound::check_within(
            logic, &base, &size, &pointer, &extent, backward,
        ))
    }
}

impl<T, D, R> super::InBoundSliceArgs<'_, T, D, R> {
    /// Checked when a host resolves the declared pointer or slice operands.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: InBoundSliceEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(InBound::check_slice(
            logic,
            &evidence.selection,
            &evidence.len,
        ))
    }
}
