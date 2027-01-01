use super::ValidString;
use crate::formula::Logic;
use crate::ir::{ContractExpr, PropertyArg};
use crate::strings::Utf8Input;

impl ValidString {
    /// The caller supplies the complete readable byte sequence in iteration order.
    pub fn check_bytes(bytes: &[u8]) -> bool {
        std::str::from_utf8(bytes).is_ok()
    }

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

    /// Selects iterator order or an explicit byte count from the contract arguments.
    pub fn input<A, N>(args: &[A], length: impl FnOnce(&A) -> Option<N>) -> Option<Utf8Input<N>> {
        match args {
            [_] => Some(Utf8Input::Iterator),
            [_, _, n] => Some(Utf8Input::Bytes(length(n)?)),
            _ => None,
        }
    }
}

impl<'a, T, D, R> super::ValidStringArgs<'a, T, D, R> {
    pub fn target(&self) -> &'a PropertyArg<T, D, R> {
        match self {
            Self::Iterator(args) => args.p,
            Self::Bytes(args) => args.p,
        }
    }

    /// A missing byte count selects iterator order only for the iterator form.
    pub fn input<N>(
        &self,
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<N>,
    ) -> Option<Utf8Input<N>> {
        match self {
            Self::Iterator(_) => Some(Utf8Input::Iterator),
            Self::Bytes(args) => Some(Utf8Input::Bytes(length(args.n)?)),
        }
    }
}

impl super::ValidString {
    /// Iterator bytes must be complete and supplied in iteration order.
    pub fn check_bound<'a, T, D, R>(
        args: &super::ValidStringArgs<'a, T, D, R>,
        bytes: &[u8],
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        match args {
            super::ValidStringArgs::Iterator(args) => {
                ValidString::check_bound_iterator(args, bytes)
            }
            super::ValidStringArgs::Bytes(args) => {
                ValidString::check_bound_bytes(args, bytes, length)
            }
        }
    }
}

impl super::ValidString {
    pub fn check_symbolic_iterator<'a, T, D, R, L: Logic>(
        _args: &super::ValidStringIteratorArgs<'a, T, D, R>,
        logic: &L,
        bytes: &[L::Int],
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        logic.utf8_valid(bytes)
    }
}

impl super::ValidString {
    /// Supply the complete sequence in read order. An incomplete read stays unresolved.
    pub fn check_bound_iterator<'a, T, D, R>(
        _args: &super::ValidStringIteratorArgs<'a, T, D, R>,
        bytes: &[u8],
    ) -> Option<bool> {
        Some(ValidString::check_bytes(bytes))
    }
}

impl super::ValidString {
    pub fn check_symbolic_bytes<'a, T, D, R, L: Logic>(
        args: &super::ValidStringBytesArgs<'a, T, D, R>,
        logic: &L,
        bytes: &[L::Int],
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        if length(args.n)? != bytes.len() {
            return None;
        }
        logic.utf8_valid(bytes)
    }
}

impl super::ValidString {
    /// Supply the complete sequence in read order. An incomplete read stays unresolved.
    pub fn check_bound_bytes<'a, T, D, R>(
        args: &super::ValidStringBytesArgs<'a, T, D, R>,
        bytes: &[u8],
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        if length(args.n)? != bytes.len() {
            return None;
        }
        Some(ValidString::check_bytes(bytes))
    }
}
