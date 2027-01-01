//! Typed address predicates compiled from built-in tag declarations.
//! The target is argument zero. A remainder uses the alignment of type argument one.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Eq(u64),
    Ne(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressPredicate {
    Address(Comparison),
    Remainder(Comparison),
}

impl AddressPredicate {
    pub const ZERO: Self = Self::Address(Comparison::Eq(0));

    /// Forms for which the VM can also use provenance and alignment facts.
    pub const NON_ZERO: Self = Self::Address(Comparison::Ne(0));
    pub const ALIGNED: Self = Self::Remainder(Comparison::Eq(0));
}
