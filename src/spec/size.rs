use super::Size;
use super::helpers::order_predicates;
use crate::formula::Logic;

pub struct SizeBytesEvidence<I> {
    pub actual: I,
    pub expected: I,
}

/// Layout facts for the declared `sized` or `unsized` keyword.
pub struct SizeSizednessEvidence {
    pub bytes: Option<u64>,
    pub dynamically_sized: bool,
}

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
    /// Checked when a host resolves a declared size or sizedness requirement.
    pub(super) fn condition<L: Logic>(
        &self,
        logic: &L,
        evidence: SizeBytesEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Some(Size::bytes(logic, &evidence.actual, &evidence.expected))
    }
}

impl<T, D, R> super::SizeSizednessArgs<'_, T, D, R> {
    /// Checked when a host resolves a declared size or sizedness requirement.
    pub fn check_evidence(&self, evidence: SizeSizednessEvidence) -> Option<bool> {
        Size::check_keyword(self.sizedness, evidence.bytes, evidence.dynamically_sized)
    }
}
