use crate::formula::Logic;

/// Check the restrictions inherited from the pointer's origin and shared borrows.
/// This check does not establish pointer validity, ownership or exclusivity.
pub struct Writable;

impl Writable {
    /// Zero-byte writes are vacuous. A read-only pointer forbids other writes.
    /// Each enclosing shared borrow must allow the write. If the caller supplies
    /// no restrictions, this check succeeds even when the origin is unknown.
    pub fn check(
        empty: bool,
        read_only: bool,
        scopes: impl IntoIterator<Item = Option<bool>>,
    ) -> Option<bool> {
        if empty {
            return Some(true);
        }
        if read_only {
            return Some(false);
        }
        let mut result = Some(true);
        for scope in scopes {
            match scope {
                Some(false) => return Some(false),
                None => result = None,
                Some(true) => {}
            }
        }
        result
    }

    /// Checked when a write must fit inside an allowed shared-borrow range.
    pub fn within<D: Logic>(
        d: &D,
        start: &D::Int,
        size: &D::Int,
        range: &std::ops::Range<D::Int>,
    ) -> D::Bool {
        let (base, end) = (&range.start, &range.end);
        d.at_most(base, start) & d.less(start, end) & d.at_most(&d.add(start, size), end)
    }
}
