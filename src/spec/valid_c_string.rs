use super::{Allocated, ValidCString};
use crate::formula::Logic;
use crate::ir::{ContractExpr, PropertyArg};
use crate::strings::{CStrInput, CStrMode};

impl ValidCString {
    /// Check the entire resolved byte sequence in the declared NUL mode.
    pub fn check_bytes(mode: CStrMode, bytes: &[u8]) -> bool {
        mode.valid(bytes)
    }

    /// Checked before scanning a tracked byte range. A dead allocation fails.
    /// Use the first decisive contract in recording order. If no contract
    /// applies, the caller can continue with byte evidence.
    pub fn check_range<D: Logic>(
        d: &D,
        dead: bool,
        start: &D::Int,
        requested: &CStrInput<D::Int>,
        recorded: &[(D::Int, CStrInput<D::Int>)],
        implies: impl Fn(D::Bool) -> bool,
    ) -> Option<bool>
    where
        D::Bool: Clone + std::ops::Not<Output = D::Bool>,
    {
        if dead {
            return Some(false);
        }
        recorded.iter().find_map(|(base, known)| {
            Self::check_evidence(d, start, requested, base, known, &implies)
        })
    }

    /// An unresolved length must never become a pointer scan.
    pub fn input<A, N>(
        args: &[A],
        length: impl FnOnce(&A) -> Option<N>,
        flag: impl FnOnce(&A) -> Option<bool>,
    ) -> Option<CStrInput<N>> {
        let (n, with_nul) = match args {
            [_] => return Some(CStrInput::Prefix),
            [_, n] => (
                n,
                super::find_spec("ValidCString")?.default_bool("with_nul")?,
            ),
            [_, n, with_nul] => (n, flag(with_nul)?),
            _ => return None,
        };
        Some(Self::bounded(length(n)?, with_nul))
    }

    fn bounded<N>(length: N, with_nul: bool) -> CStrInput<N> {
        if with_nul {
            CStrInput::Exact(length)
        } else {
            CStrInput::Payload(length)
        }
    }

    /// A single tracked byte can refute a bounded contract. Its end
    /// is exclusive and relative to the start of the selected range.
    pub fn violation<D: Logic>(
        d: &D,
        mode: CStrMode,
        end: &D::Int,
        len: &D::Int,
        nul: D::Bool,
    ) -> Option<D::Bool>
    where
        D::Bool: Clone + std::ops::Not<Output = D::Bool>,
    {
        match mode {
            CStrMode::Prefix => None,
            CStrMode::Payload => Some(d.at_most(end, len) & nul),
            CStrMode::Exact => Some((d.less(end, len) & nul.clone()) | (d.equal(end, len) & !nul)),
        }
    }

    /// Reuse evidence in the same live allocation. Every suffix of an
    /// exact string ends at its unique NUL. A scan supplies no length.
    pub fn check_evidence<D: Logic>(
        d: &D,
        start: &D::Int,
        requested: &CStrInput<D::Int>,
        base: &D::Int,
        known: &CStrInput<D::Int>,
        implies: impl Fn(D::Bool) -> bool,
    ) -> Option<bool>
    where
        D::Bool: Clone + std::ops::Not<Output = D::Bool>,
    {
        use CStrInput::{Exact, Payload, Prefix};
        match known {
            Prefix => {
                (matches!(requested, Prefix) && implies(d.equal(start, base))).then_some(true)
            }
            Payload(size) => {
                let n = requested.length()?;
                implies(Allocated::check_subrange(d, base, size, start, n))
                    .then_some(matches!(requested, Payload(_)))
            }
            Exact(size) => {
                let end = d.add(base, size);
                // A suffix must start in the known range and include its NUL.
                if !implies(d.at_most(base, start) & d.less(start, &end)) {
                    return None;
                }
                let condition = match requested {
                    Prefix => return Some(true),
                    Exact(n) => d.equal(&d.add(start, n), &end),
                    Payload(n) => d.at_most(&d.zero(), n) & d.less(&d.add(start, n), &end),
                };
                if implies(condition.clone()) {
                    Some(true)
                } else {
                    implies(!condition).then_some(false)
                }
            }
        }
    }
}

impl<'a, T, D, R> super::ValidCStringArgs<'a, T, D, R> {
    pub fn target(&self) -> &'a PropertyArg<T, D, R> {
        match self {
            Self::Scan(args) => args.p,
            Self::Bytes(args) => args.p,
        }
    }

    /// An explicit length must resolve before selecting a bounded check.
    pub fn input<N>(
        &self,
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<N>,
    ) -> Option<CStrInput<N>> {
        match self {
            Self::Scan(_) => Some(CStrInput::Prefix),
            Self::Bytes(args) => Some(ValidCString::bounded(length(args.n)?, args.with_nul)),
        }
    }
}

impl super::ValidCString {
    /// A bounded request requires exactly the declared number of readable bytes.
    /// A scan requires a complete prefix through the first NUL.
    pub fn check_bound<'a, T, D, R>(
        args: &super::ValidCStringArgs<'a, T, D, R>,
        bytes: &[u8],
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        match args {
            super::ValidCStringArgs::Scan(args) => ValidCString::check_bound_scan(args, bytes),
            super::ValidCStringArgs::Bytes(args) => {
                ValidCString::check_bound_bytes(args, bytes, length)
            }
        }
    }
}

impl super::ValidCString {
    pub fn check_symbolic_scan<'a, T, D, R, L: Logic>(
        _args: &super::ValidCStringScanArgs<'a, T, D, R>,
        logic: &L,
        bytes: &[L::Int],
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(CStrMode::Prefix.condition(
            bytes.iter().map(|b| logic.equal(b, &logic.zero())),
            !logic.truth(),
        ))
    }
}

impl super::ValidCString {
    /// Supply the complete sequence in read order. An incomplete read stays unresolved.
    pub fn check_bound_scan<'a, T, D, R>(
        _args: &super::ValidCStringScanArgs<'a, T, D, R>,
        bytes: &[u8],
    ) -> Option<bool> {
        Some(ValidCString::check_bytes(CStrMode::Prefix, bytes))
    }
}

impl super::ValidCString {
    pub fn check_symbolic_bytes<'a, T, D, R, L: Logic>(
        args: &super::ValidCStringBytesArgs<'a, T, D, R>,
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
        Some(ValidCString::bounded((), args.with_nul).mode().condition(
            bytes.iter().map(|b| logic.equal(b, &logic.zero())),
            !logic.truth(),
        ))
    }
}

impl super::ValidCString {
    /// Supply the complete sequence in read order. An incomplete read stays unresolved.
    pub fn check_bound_bytes<'a, T, D, R>(
        args: &super::ValidCStringBytesArgs<'a, T, D, R>,
        bytes: &[u8],
        length: impl FnOnce(&ContractExpr<T, D>) -> Option<usize>,
    ) -> Option<bool> {
        if length(args.n)? != bytes.len() {
            return None;
        }
        Some(ValidCString::check_bytes(
            ValidCString::bounded((), args.with_nul).mode(),
            bytes,
        ))
    }
}
