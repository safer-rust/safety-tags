use super::Alive;
use crate::formula::Logic;
use crate::ir::{ContractExpr, PropertyArg};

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
    fn combine(storage: Option<bool>, lifetime: Option<bool>) -> Option<bool> {
        match (storage, lifetime) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        }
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
        match Self::combine(Self::check(evidence.dangling, live), lifetime)? {
            false => Some(!logic.truth()),
            true => Some(match evidence.storage {
                StorageEvidence::LiveIfNonNull(base) => !logic.equal(&base, &logic.zero()),
                _ => logic.truth(),
            }),
        }
    }

    /// Current storage liveness for `Alive(p)`. A known dangling pointer fails
    /// even without allocation evidence. Unknown storage stays unknown.
    pub fn check(dangling: bool, storage_live: Option<bool>) -> Option<bool> {
        if dangling { Some(false) } else { storage_live }
    }

    /// Additional obligation for `Alive(p, 'a)` or an escaping reference.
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
    pub fn check_symbolic_storage<'a, T, D, R, L: Logic>(
        _args: &super::AliveStorageArgs<'a, T, D, R>,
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
    pub fn check_symbolic_lifetime<'a, T, D, R, L: Logic>(
        args: &super::AliveLifetimeArgs<'a, T, D, R>,
        logic: &L,
        evidence: AliveLifetimeEvidence<L::Int>,
    ) -> Option<L::Bool>
    where
        L::Bool: std::ops::Not<Output = L::Bool>,
    {
        match args.n {
            Some(ContractExpr::Const(0)) => Some(logic.truth()),
            None | Some(ContractExpr::Const(_)) => {
                Alive::storage_condition(logic, evidence.storage, evidence.outlives)
            }
            Some(_) => None, // A symbolic byte count needs check_range_symbolic.
        }
    }
}

impl super::Alive {
    /// Return the dangling flag and optional storage liveness for this pointer.
    pub fn check_bound_storage<'a, T, D, R>(
        args: &super::AliveStorageArgs<'a, T, D, R>,
        storage: impl FnOnce(&PropertyArg<T, D, R>) -> (bool, Option<bool>),
    ) -> Option<bool> {
        let (dangling, live) = storage(args.p);
        Alive::check(dangling, live)
    }
}

impl super::Alive {
    pub fn check_bound_lifetime<'a, T, D, R>(
        args: &super::AliveLifetimeArgs<'a, T, D, R>,
        storage: impl FnOnce(&PropertyArg<T, D, R>) -> (bool, Option<bool>),
        outlives: impl FnOnce(&PropertyArg<T, D, R>, &super::LifetimeArg<'_, R>) -> Option<bool>,
    ) -> Option<bool> {
        let count = match args.n {
            Some(ContractExpr::Const(n)) => Some(*n),
            None => Some(1),
            Some(_) => None,
        };
        Alive::check_range(args, count, || {
            let (dangling, live) = storage(args.p);
            Alive::combine(
                Alive::check(dangling, live),
                outlives(args.p, &args.lifetime),
            )
        })
    }
}

impl super::Alive {
    /// An empty range carries no storage lifetime obligation.
    pub fn check_range<'a, T, D, R>(
        _args: &super::AliveLifetimeArgs<'a, T, D, R>,
        count: Option<u128>,
        live: impl FnOnce() -> Option<bool>,
    ) -> Option<bool> {
        match count {
            Some(0) => Some(true),
            Some(_) => live(),
            None => live().filter(|valid| *valid),
        }
    }
}

impl super::Alive {
    pub fn check_range_symbolic<'a, T, D, R, L: Logic>(
        _args: &super::AliveLifetimeArgs<'a, T, D, R>,
        logic: &L,
        count: &L::Int,
        live: L::Bool,
    ) -> L::Bool {
        logic.equal(count, &logic.zero()) | live
    }
}
