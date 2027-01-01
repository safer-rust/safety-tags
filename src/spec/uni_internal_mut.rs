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

impl super::UniInternalMut {
    pub fn check_evidence(evidence: UniInternalMutEvidence) -> bool {
        UniInternalMut::check(
            evidence.plain_write,
            || evidence.atomic_update,
            || evidence.clonable,
        )
    }
}
