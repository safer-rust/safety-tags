//! TODO: Complete these checks. RAPx still assumes nonvolatile memory and does not track
//! open descriptors, pinning or synchronization order.

use super::{AtomicUpdate, Contains, NoInternalMut, NonVolatile, Opened, Pinned, RefSend};

impl NoInternalMut {
    /// Checked when neither plain writes nor atomic updates are allowed.
    pub fn check(plain_write: bool, atomic_update: impl FnOnce() -> bool) -> bool {
        !plain_write && !atomic_update()
    }
}

impl AtomicUpdate {
    /// An unrelated atomic operation cannot protect a plain write.
    pub fn check(
        unsynchronized: Contains,
        atomic_update: impl FnOnce() -> bool,
        plain_write: impl FnOnce() -> bool,
    ) -> Option<bool> {
        match unsynchronized {
            Contains::Yes => Some(atomic_update() && !plain_write()),
            other => RefSend::check(other),
        }
    }
}

impl NonVolatile {
    /// Accepts the precondition without inspecting memory or tracking volatile accesses.
    pub const fn check_nothing() -> bool {
        // TODO: Replace this assumption with a check over volatile access evidence.
        true
    }
}

impl Opened {
    /// A negative Unix file descriptor cannot refer to an open file.
    pub fn check(negative: bool, open: Option<bool>) -> Option<bool> {
        if negative { Some(false) } else { open }
    }
}

impl Pinned {
    /// A null pointer has no pointee. A non-null address alone gives no
    /// evidence that the pointee stays in place for the required lifetime.
    pub fn check(null: bool, stable_for_lifetime: Option<bool>) -> Option<bool> {
        if null {
            Some(false)
        } else {
            stable_for_lifetime
        }
    }
}

impl<T, D, R> super::AtomicUpdateArgs<'_, T, D, R> {
    pub fn check(
        &self,
        unsynchronized: Contains,
        atomic_update: bool,
        plain_write: bool,
    ) -> Option<bool> {
        AtomicUpdate::check(unsynchronized, || atomic_update, || plain_write)
    }
}

impl<T, D, R> super::NoInternalMutArgs<'_, T, D, R> {
    pub fn check(&self, plain_write: bool, atomic_update: bool) -> bool {
        NoInternalMut::check(plain_write, || atomic_update)
    }
}

impl<T, D, R> super::NonVolatileArgs<'_, T, D, R> {
    /// An unresolved volatility query leaves the check unknown.
    pub fn check(&self, volatile: impl FnOnce(&Self) -> Option<bool>) -> Option<bool> {
        volatile(self).map(|v| !v)
    }
}

impl<T, D, R> super::OpenedArgs<'_, T, D, R> {
    /// Query whether the descriptor is negative and whether it is open.
    pub fn check(&self, query: impl FnOnce(&Self) -> (bool, Option<bool>)) -> Option<bool> {
        let (negative, open) = query(self);
        Opened::check(negative, open)
    }
}

impl<T, D, R> super::PinnedArgs<'_, T, D, R> {
    /// Query nullness and stability for the declared lifetime.
    pub fn check(&self, query: impl FnOnce(&Self) -> (bool, Option<bool>)) -> Option<bool> {
        let (null, stable) = query(self);
        Pinned::check(null, stable)
    }
}
