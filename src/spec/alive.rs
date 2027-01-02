use super::Alive;

impl Alive {
    /// An empty range needs no live storage. Otherwise the storage must be
    /// live and the source must outlive every required lifetime.
    /// Use `Some(true)` for no lifetime requirements, `Some(false)` for
    /// a nonempty range, and `None` for any unresolved fact.
    pub fn check(live: Option<bool>, outlives: Option<bool>, empty: Option<bool>) -> Option<bool> {
        match (live, outlives, empty) {
            (_, _, Some(true)) | (Some(true), Some(true), _) => Some(true),
            (Some(false), _, Some(false)) | (_, Some(false), Some(false)) => Some(false),
            _ => None,
        }
    }
}
