use super::Alive;
use crate::formula::Logic;

pub enum StorageEvidence<I> {
    Known(bool),
    /// A live allocation conditional on successful allocation of its base.
    LiveIfNonNull(I),
    Unknown,
}

pub struct AliveStorageEvidence<I> {
    pub dangling: bool,
    pub storage: StorageEvidence<I>,
}

pub struct AliveLifetimeEvidence<I> {
    pub storage: AliveStorageEvidence<I>,
    /// Whether the source outlives the requested lifetime, if established.
    pub outlives: Option<bool>,
}

impl Alive {
    /// Check storage and lifetime evidence for all three forms of `Alive`.
    /// Pass `Some(true)` when no lifetime is required and `Some(1)` when
    /// the count is omitted. `None` denotes missing evidence. An empty range
    /// is always valid, so a failed obligation needs a known nonzero count.
    pub fn check(
        dangling: bool,
        live: Option<bool>,
        outlives: Option<bool>,
        count: Option<u128>,
    ) -> Option<bool> {
        if count == Some(0) {
            return Some(true);
        }
        if dangling || live == Some(false) || outlives == Some(false) {
            return count.map(|_| false);
        }
        Some(live? && outlives?)
    }

    fn storage_condition<L: Logic>(
        logic: &L,
        evidence: AliveStorageEvidence<L::Int>,
        lifetime: Option<bool>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        let live = match &evidence.storage {
            StorageEvidence::Known(live) => Some(*live),
            StorageEvidence::LiveIfNonNull(_) => Some(true),
            StorageEvidence::Unknown => None,
        };
        match Self::check(evidence.dangling, live, lifetime, Some(1))? {
            false => Some(!logic.truth()),
            true => Some(match evidence.storage {
                StorageEvidence::LiveIfNonNull(base) => !logic.equal(&base, &logic.zero()),
                _ => logic.truth(),
            }),
        }
    }

    /// Additional obligation for `Alive::<'a>(p)` or an escaping reference.
    /// Only an absent requirement skips the source lookup. A missing source
    /// cannot establish an explicit requirement.
    pub fn check_lifetime<R>(
        source_region: impl FnOnce() -> Option<R>,
        required_region: Option<R>,
        outlives: impl FnOnce(R, R) -> bool,
    ) -> Option<bool> {
        let Some(required) = required_region else {
            return Some(true);
        };
        Some(outlives(source_region()?, required))
    }

    /// A region outlives itself and a static source outlives every region.
    /// The host resolves other relations from the signature's lifetime bounds.
    pub fn check_outlives<R: Eq>(
        source_region: R,
        required_region: R,
        static_region: R,
        declared_outlives: impl FnOnce() -> bool,
    ) -> bool {
        source_region == required_region
            || source_region == static_region
            || (required_region != static_region && declared_outlives())
    }

    /// A local owner disproves a static lifetime. Its absence alone
    /// does not establish that a heap allocation is static.
    pub fn check_heap_static_lifetime(has_local_owner: bool) -> Option<bool> {
        has_local_owner.then_some(false)
    }

    /// A live reference or owner establishes current external storage
    /// liveness. Without an identifiable origin there is no verdict.
    pub fn check_external_liveness(
        has_live_reference: bool,
        has_live_owner: bool,
        has_known_origin: impl FnOnce() -> bool,
    ) -> Option<bool> {
        if has_live_reference || has_live_owner {
            Some(true)
        } else {
            has_known_origin().then_some(false)
        }
    }
}

impl super::Alive {
    /// Checked at use. An explicit lifetime adds an independent obligation.
    pub fn check_symbolic_storage<L: Logic>(
        logic: &L,
        evidence: AliveStorageEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        Alive::storage_condition(logic, evidence, Some(true))
    }
}

impl super::Alive {
    /// Checked at use. An explicit lifetime adds an independent obligation.
    pub fn check_symbolic_lifetime<L: Logic>(
        logic: &L,
        evidence: AliveLifetimeEvidence<L::Int>,
        count: Option<u128>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        match count {
            Some(0) => Some(logic.truth()),
            Some(_) => Self::storage_condition(logic, evidence.storage, evidence.outlives),
            None => None,
        }
    }

    pub fn check_range_symbolic<L: Logic>(logic: &L, count: &L::Int, live: L::Bool) -> L::Bool {
        logic.equal(count, &logic.zero()) | live
    }
}
