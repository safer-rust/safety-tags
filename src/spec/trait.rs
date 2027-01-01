use super::Trait;

impl Trait {
    /// Copy must hold for every instantiation. Missing evidence for an
    /// arbitrary named bound is inconclusive.
    pub fn check(
        name: &str,
        copy: impl FnOnce() -> bool,
        sized: impl FnOnce() -> bool,
        declared: impl FnOnce() -> bool,
    ) -> Option<bool> {
        match name {
            "Sized" => Some(sized()),
            "Copy" => Some(copy() || declared()),
            _ => declared().then_some(true),
        }
    }
}

pub struct TraitEvidence {
    pub copy: bool,
    pub sized: bool,
    pub declared: bool,
}

super::helpers::symbolic_check!(Trait, TraitArgs, check_symbolic, check_bound, TraitEvidence, T: Copy + Eq, D, R);

impl super::Trait {
    pub fn check_bound<'a, T: Copy + Eq, D, R>(
        args: &super::TraitArgs<'a, T, D, R>,
        evidence: TraitEvidence,
    ) -> Option<bool> {
        Trait::check(
            args.bound,
            || evidence.copy,
            || evidence.sized,
            || evidence.declared,
        )
    }
}
