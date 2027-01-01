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

/// Emit a concrete Rust predicate, its solver equivalent, and a Rust expression
/// for tools that require the comparison in their own specification language.
/// Only total comparisons are supported, so both sides can be evaluated eagerly.
macro_rules! order_predicates {
    (impl $concrete:ident { $(
        $(#[$doc:meta])*
        pub const fn $name:ident($($arg:ident: $ty:ty),+) -> bool {
            $($($left:ident $op:tt $right:ident)&&+)||+
        }
        => $owner:ident::$symbolic:ident, $expr:ident;
    )+ }) => { $(
        impl $concrete {
            $(#[$doc])*
            pub const fn $name($($arg: $ty),+) -> bool {
                $($($left $op $right)&&+)||+
            }

            /// Substitute side-effect-free operands into the Rust specification.
            pub fn $expr($($arg: &syn::Expr),+) -> syn::Expr {
                syn::parse_quote!($($( (#$left) $op (#$right) )&&+)||+)
            }
        }

        impl $owner {
            $(#[$doc])*
            pub fn $symbolic<D: crate::formula::Logic>(d: &D, $($arg: &D::Int),+) -> D::Bool {
                $(($(order_predicates!(@compare d, $left $op $right))&+))|+
            }
        }
    )+ };
    (@compare $d:ident, $a:ident == $b:ident) => { $d.equal($a, $b) };
    (@compare $d:ident, $a:ident < $b:ident) => { $d.less($a, $b) };
    (@compare $d:ident, $a:ident <= $b:ident) => { $d.at_most($a, $b) };
}
pub(super) use order_predicates;

/// Lift the verdict of a concrete evidence check into the verifier's logic.
macro_rules! symbolic_check {
    ($tag:ident, $view:ident, $method:ident, $check:ident, $evidence:ty, $($params:tt)*) => {
        impl super::$tag {
            /// Return a constant condition, or `None` if the evidence is inconclusive.
            pub fn $method<'a, $($params)*, L: crate::formula::Logic>(
                args: &super::$view<'a, T, D, R>,
                logic: &L,
                evidence: $evidence,
            ) -> Option<L::Bool>
            where
                L::Bool: std::ops::Not<Output = L::Bool>,
            {
                let holds = Self::$check(args, evidence)?;
                Some(if holds { logic.truth() } else { !logic.truth() })
            }
        }
    };
}
pub(super) use symbolic_check;
