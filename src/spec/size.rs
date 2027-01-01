use super::Size;
use crate::ir::ContractExpr;

impl Size {
    /// Compare a resolved type size with the requested byte count.
    pub const fn check_bytes(actual: u64, expected: u64) -> bool {
        actual == expected
    }

    /// Substitute side-effect-free operands into the Rust specification.
    pub fn bytes_expr(actual: &syn::Expr, expected: &syn::Expr) -> syn::Expr {
        syn::parse_quote!((#actual) == (#expected))
    }
}

/// The compound tag `ZST(T)` is equivalent to `Size(T, 0)`.
pub struct ZST;

impl ZST {
    pub const fn check<T>() -> bool {
        Size::check::<T>(0)
    }
}

/// The compound tag `NonZST(T)` requires a nonzero byte count.
pub struct NonZST;

impl NonZST {
    pub const fn check<T>() -> bool {
        !ZST::check::<T>()
    }
}

impl Size {
    /// Compare the Rust type's size with a byte count.
    pub const fn check<T>(bytes: usize) -> bool {
        size_of::<T>() == bytes
    }

    /// Every field must fit even when the complete layout is symbolic.
    pub fn check_fields(expected: u64, fields: impl IntoIterator<Item = Option<u64>>) -> bool {
        fields.into_iter().flatten().all(|n| n <= expected)
    }
}

impl super::Size {
    pub fn check_bound<'a, T, D, R>(
        args: &super::SizeArgs<'a, T, D, R>,
        size: impl FnOnce(&T) -> Option<u64>,
        bytes: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
    ) -> Option<bool> {
        Some(Size::check_bytes(size(&args.t)?, bytes(args.bytes)?))
    }
}
