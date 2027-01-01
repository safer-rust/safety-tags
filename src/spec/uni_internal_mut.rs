use super::{NoInternalMut, UniInternalMut};

impl UniInternalMut {
    /// Checked when interior mutation requires a type that cannot be cloned.
    pub fn check(
        plain_write: bool,
        atomic_update: impl FnOnce() -> bool,
        clonable: impl FnOnce() -> bool,
    ) -> bool {
        !NoInternalMut::check(plain_write, atomic_update) && !clonable()
    }
}

pub struct UniInternalMutEvidence {
    pub plain_write: bool,
    pub atomic_update: bool,
    pub clonable: bool,
}

super::helpers::symbolic_check!(UniInternalMut, UniInternalMutArgs, check_symbolic, check_bound, UniInternalMutEvidence, T: Copy + Eq, D, R);

impl super::UniInternalMut {
    pub fn check_bound<'a, T: Copy + Eq, D, R>(
        _args: &super::UniInternalMutArgs<'a, T, D, R>,
        evidence: UniInternalMutEvidence,
    ) -> Option<bool> {
        Some(UniInternalMut::check(
            evidence.plain_write,
            || evidence.atomic_update,
            || evidence.clonable,
        ))
    }
}
