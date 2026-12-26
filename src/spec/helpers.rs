//! Helpers shared by multiple safety properties.

use super::PropertyKind;
use crate::predicate::AddressPredicate;

impl PropertyKind {
    /// Interpret the same address predicate for assumptions and proof obligations.
    pub const fn addr_predicate(self) -> Option<AddressPredicate> {
        match self {
            Self::Null => Some(AddressPredicate::ZERO),
            Self::NonNull => Some(AddressPredicate::NON_ZERO),
            Self::Align => Some(AddressPredicate::ALIGNED),
            _ => None,
        }
    }
}

/// A resolved fact or a condition the verifier must prove on the current path.
/// Missing evidence is represented by the resolver returning `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceBool<B> {
    Known(bool),
    Symbolic(B),
}

impl<B> From<bool> for EvidenceBool<B> {
    fn from(value: bool) -> Self {
        Self::Known(value)
    }
}

impl<B> EvidenceBool<B> {
    /// Skip the range calculation when a known storage failure settles the check.
    pub(super) fn and<L: crate::formula::Logic<Bool = B>>(
        self,
        logic: &L,
        range: impl FnOnce() -> B,
    ) -> B
    where
        B: std::ops::Not<Output = B> + std::ops::BitAnd<Output = B>,
    {
        match self {
            Self::Known(false) => !logic.truth(),
            Self::Known(true) => range(),
            Self::Symbolic(condition) => condition & range(),
        }
    }
}
