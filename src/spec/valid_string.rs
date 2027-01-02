use super::ValidString;
use crate::formula::Logic;
use crate::ir::ContractExpr;
use crate::strings::Utf8Input;

impl ValidString {
    /// Checked before decoding a tracked byte range. Trusted UTF-8 applies
    /// only in forward order. An undecided range requires byte validation.
    pub fn check_range(dead: bool, forward: bool, trusted: impl FnOnce() -> bool) -> Option<bool> {
        if dead {
            return Some(false);
        }
        (forward && trusted()).then_some(true)
    }

    /// A subrange can cut through a multibyte character.
    pub fn same_range<D: Logic>(
        d: &D,
        start: &D::Int,
        len: &D::Int,
        base: &D::Int,
        size: &D::Int,
    ) -> D::Bool {
        d.equal(start, base) & d.equal(len, size)
    }

    /// Bounded reads require exactly the declared number of bytes.
    pub fn check(input: Utf8Input<usize>, bytes: &[u8]) -> Option<bool> {
        if matches!(input, Utf8Input::Bytes(n) if n != bytes.len()) {
            return None;
        }
        Some(std::str::from_utf8(bytes).is_ok())
    }
    pub fn check_symbolic<L: Logic>(
        logic: &L,
        input: Utf8Input<usize>,
        bytes: &[L::Int],
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        if matches!(input, Utf8Input::Bytes(n) if n != bytes.len()) {
            return None;
        }
        logic.utf8_valid(bytes)
    }
}

impl<'a, T, D, R> super::ValidStringArgs<'a, T, D, R> {
    /// A missing byte count selects iterator order only for the iterator form.
    pub fn input<N>(
        &self,
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<N>,
    ) -> Option<Utf8Input<N>> {
        match self.n {
            None => Some(Utf8Input::Iterator),
            Some(n) => Some(Utf8Input::Bytes(length(n)?)),
        }
    }
}
