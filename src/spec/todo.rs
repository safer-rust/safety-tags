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

impl super::NonVolatile {
    /// Missing volatility evidence leaves the check unknown.
    pub fn check(volatile: Option<bool>) -> Option<bool> {
        volatile.map(|v| !v)
    }
}
