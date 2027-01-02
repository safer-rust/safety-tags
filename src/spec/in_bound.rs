use super::InBound;
use crate::formula::Logic;
use crate::intrinsic::Allocation;

/// A resolved slice index. Bounds are unsigned and ends are exclusive.
/// An omitted end denotes the slice length, including for a full slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceSelection<I> {
    Element(I),
    Range { start: I, end: Option<I> },
}

/// Resolved operands for pointer movement or a slice selection.
pub enum InBoundInput<'a> {
    Pointer {
        region: Allocation,
        element_size: u64,
        count: u64,
        backward: bool,
    },
    Slice {
        selection: &'a SliceSelection<usize>,
        len: usize,
    },
}

impl InBound {
    /// Check a slice selection or a movement of `count` elements.
    pub fn check(input: InBoundInput<'_>) -> bool {
        match input {
            InBoundInput::Slice { selection, len } => super::IndexInBound::check(selection, len),
            InBoundInput::Pointer {
                region: Allocation::Rejected,
                ..
            } => false,
            InBoundInput::Pointer {
                region:
                    Allocation::Region {
                        size_bytes,
                        offset_bytes,
                    },
                element_size,
                count,
                backward,
            } => count
                .checked_mul(element_size)
                .is_some_and(|bytes| Self::check_offset(size_bytes, offset_bytes, bytes, backward)),
        }
    }

    /// Check a movement from a known offset in one allocation, in bytes.
    pub fn check_offset(size: u64, offset: u64, extent: u64, backward: bool) -> bool {
        if backward {
            extent <= offset && offset <= size
        } else {
            super::Allocated::check_offset_range(size, offset, extent)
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
