//! TODO: Complete these checks. RAPx still assumes nonvolatile memory and does not track
//! open descriptors, pinning or synchronization order.

use super::{AtomicUpdate, Contains, NoInternalMut, Opened, Pinned, RefSend};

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

impl super::AtomicUpdate {
    pub fn check_bound<'a, T, D, R>(
        _args: &super::AtomicUpdateArgs<'a, T, D, R>,
        unsynchronized: Contains,
        atomic_update: bool,
        plain_write: bool,
    ) -> Option<bool> {
        AtomicUpdate::check(unsynchronized, || atomic_update, || plain_write)
    }
}

impl super::NoInternalMut {
    pub fn check_bound<'a, T, D, R>(
        _args: &super::NoInternalMutArgs<'a, T, D, R>,
        plain_write: bool,
        atomic_update: bool,
    ) -> bool {
        NoInternalMut::check(plain_write, || atomic_update)
    }
}

impl super::NonVolatile {
    /// An unresolved volatility query leaves the check unknown.
    pub fn check_bound<'a, T, D, R>(
        args: &super::NonVolatileArgs<'a, T, D, R>,
        volatile: impl FnOnce(&super::NonVolatileArgs<'a, T, D, R>) -> Option<bool>,
    ) -> Option<bool> {
        volatile(args).map(|v| !v)
    }
}

impl super::Opened {
    /// Query whether the descriptor is negative and whether it is open.
    pub fn check_bound<'a, T, D, R>(
        args: &super::OpenedArgs<'a, T, D, R>,
        query: impl FnOnce(&super::OpenedArgs<'a, T, D, R>) -> (bool, Option<bool>),
    ) -> Option<bool> {
        let (negative, open) = query(args);
        Opened::check(negative, open)
    }
}

impl super::Pinned {
    /// Query nullness and stability for the declared lifetime.
    pub fn check_bound<'a, T, D, R>(
        args: &super::PinnedArgs<'a, T, D, R>,
        query: impl FnOnce(&super::PinnedArgs<'a, T, D, R>) -> (bool, Option<bool>),
    ) -> Option<bool> {
        let (null, stable) = query(args);
        Pinned::check(null, stable)
    }
}
