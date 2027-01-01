use super::Writable;
use crate::{
    formula::Logic,
    ir::{ContractExpr, PropertyArg},
};

impl super::Writable {
    /// Resolve the count and size before asking for restrictions on the byte range.
    /// An absent type uses the pointer's pointee. A zero-byte write needs no evidence.
    pub fn check_bound<'a, T, D, R, I: IntoIterator<Item = Option<bool>>>(
        args: &super::WritableArgs<'a, T, D, R>,
        size: impl FnOnce(&PropertyArg<T, D, R>, Option<&T>) -> Option<u64>,
        count: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
        restrictions: impl FnOnce(&PropertyArg<T, D, R>, u64) -> Option<(bool, I)>,
    ) -> Option<bool> {
        let n = crate::intrinsic::count(args.n, args.n_default, count)?;
        if n == 0 {
            return Some(true);
        }
        let bytes = size(args.p, args.t.as_ref())?.checked_mul(n)?;
        if bytes == 0 {
            return Some(true);
        }
        let (read_only, scopes) = restrictions(args.p, bytes)?;
        Writable::check(false, read_only, scopes)
    }
}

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
