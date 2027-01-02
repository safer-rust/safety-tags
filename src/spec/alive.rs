use super::Alive;

/// Storage facts at the point of use, before any lifetime requirements.
#[derive(Clone, Copy, Debug)]
pub enum AliveStorage {
    Unknown,
    Dead,
    Live,
    /// A heap allocation may have failed. A local owner rules out `'static`.
    Heap {
        base_non_null: Option<bool>,
        local_owner: bool,
    },
    /// A reference or owner can establish the liveness of external storage.
    External {
        live_reference: bool,
        live_owner: bool,
        known_origin: bool,
    },
}

/// Facts for one access. The default describes one element with unknown storage.
#[derive(Clone, Copy, Debug)]
pub struct AliveState {
    pub dangling: bool,
    pub storage: AliveStorage,
    /// Whether the access is empty. Use `None` if its length cannot be resolved.
    pub empty: Option<bool>,
}

impl Default for AliveState {
    fn default() -> Self {
        Self {
            dangling: false,
            storage: AliveStorage::Unknown,
            empty: Some(false),
        }
    }
}

/// One required lifetime, explicit or imposed by an escaping reference.
#[derive(Clone, Copy, Debug)]
pub struct AliveLifetime {
    pub required_static: bool,
    /// Missing source evidence leaves the relation unknown.
    pub outlives: Option<bool>,
}

impl AliveLifetime {
    /// Query host bounds only for distinct regions with a non-static requirement.
    pub fn from_regions<R: Eq>(
        source: Option<R>,
        required: R,
        static_region: R,
        declared: impl FnOnce(R, R) -> bool,
    ) -> Self {
        let required_static = required == static_region;
        let outlives = source.map(|src| {
            src == required || src == static_region || (!required_static && declared(src, required))
        });
        Self {
            required_static,
            outlives,
        }
    }
}

impl Alive {
    /// Check storage and every required lifetime. Pass `[]` for storage alone.
    /// A known violation takes priority over missing evidence. An unresolved
    /// count may be zero and therefore cannot establish a violation.
    pub fn check(
        state: AliveState,
        lifetimes: impl IntoIterator<Item = AliveLifetime>,
    ) -> Option<bool> {
        if state.empty == Some(true) {
            return Some(true);
        }
        let failed = state.empty.map(|_| false);
        if state.dangling {
            return failed;
        }
        let mut live = match state.storage {
            AliveStorage::Dead => return failed,
            AliveStorage::Unknown => None,
            AliveStorage::Live => Some(true),
            AliveStorage::Heap { base_non_null, .. } => base_non_null,
            AliveStorage::External {
                live_reference,
                live_owner,
                known_origin,
            } => {
                if live_reference || live_owner {
                    Some(true)
                } else {
                    known_origin.then_some(false)
                }
            }
        };
        if live == Some(false) {
            return failed;
        }
        for lifetime in lifetimes {
            let holds = match state.storage {
                AliveStorage::Heap { local_owner, .. } if lifetime.required_static => {
                    local_owner.then_some(false)
                }
                _ => lifetime.outlives,
            };
            match holds {
                Some(false) => return failed,
                None => live = None,
                Some(true) => {}
            }
        }
        live
    }
}
