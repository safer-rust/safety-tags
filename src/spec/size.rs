use super::Size;
use super::helpers::order_predicates;
use crate::ir::ContractExpr;
order_predicates! {
    impl Size {
        /// Compare a resolved type size with the requested byte count.
        pub const fn check_bytes(actual: u64, expected: u64) -> bool {
            actual == expected
        }
        => Size::bytes, bytes_expr;
    }
}

impl Size {
    /// The historical `sized` keyword requires a known nonzero layout.
    /// Missing layout alone does not prove `unsized`.
    pub fn check_keyword(name: &str, bytes: Option<u64>, dynamically_sized: bool) -> Option<bool> {
        match name {
            "sized" => bytes.map(|n| n != 0),
            "unsized" if dynamically_sized => Some(true),
            _ => None,
        }
    }

    /// Every field must fit even when the complete layout is symbolic.
    pub fn check_fields(expected: u64, fields: impl IntoIterator<Item = Option<u64>>) -> bool {
        fields.into_iter().flatten().all(|n| n <= expected)
    }
}

impl<T, D, R> super::SizeBytesArgs<'_, T, D, R> {
    pub fn check(
        &self,
        size: impl FnOnce(&T) -> Option<u64>,
        bytes: impl FnOnce(&ContractExpr<T, D>) -> Option<u64>,
    ) -> Option<bool> {
        Some(Size::check_bytes(size(&self.t)?, bytes(self.bytes)?))
    }
}

impl<T, D, R> super::SizeSizednessArgs<'_, T, D, R> {
    pub fn check(&self, layout: impl FnOnce(&T) -> Option<(Option<u64>, bool)>) -> Option<bool> {
        let (bytes, dynamic) = layout(&self.t)?;
        Size::check_keyword(self.sizedness, bytes, dynamic)
    }
}
