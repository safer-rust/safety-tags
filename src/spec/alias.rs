use super::Alias;
use AliasCondition::*;
use std::ops::{BitAnd, BitOr, Not};

/// Access granted by a reference, independent of the raw pointer's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Shared,
    Exclusive,
}

/// One fact about the storage at the checkpoint. Predicates may be symbolic.
/// Missing byte bounds leave overlap unresolved.
#[derive(Clone, Debug)]
pub enum AliasFact<B> {
    /// Permission carried by the reference from which the view originates.
    Source(Access),
    /// No backing permission protects the view. Exclusivity cannot be
    /// guaranteed and shared access still needs evidence.
    Unbacked,
    /// A competing permission active under `guard`. Shared access here
    /// means read-only access. Use `SharedBorrow` for a Rust reference.
    Independent {
        access: Access,
        guard: B,
        overlaps: Option<B>,
    },
    /// A live shared reference may allow interior mutation unless its
    /// pointee implements `Freeze`.
    SharedBorrow { overlaps: Option<B>, freeze: bool },
    /// A live exclusive reference from which the new view derives.
    Parent {
        overlaps: Option<B>,
        /// The parent remains unused during the new borrow.
        inactive: bool,
        /// Whether the new byte range lies entirely inside the parent's range.
        within_parent: Option<B>,
    },
}

/// A literal or a single host predicate. Only literals need conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasCondition<B> {
    Constant(bool),
    Predicate(B),
}

impl<B> AliasCondition<B> {
    /// Supply the host constructor for literal booleans.
    pub fn resolve(self, literal: impl FnOnce(bool) -> B) -> B {
        match self {
            Constant(b) => literal(b),
            Predicate(b) => b,
        }
    }

    fn and(self, other: B) -> Self
    where
        B: BitAnd<Output = B>,
    {
        match self {
            Constant(false) => Constant(false),
            Constant(true) => Predicate(other),
            Predicate(b) => Predicate(b & other),
        }
    }

    fn or(self, other: Self) -> Self
    where
        B: BitOr<Output = B>,
    {
        match (self, other) {
            (Constant(true), _) | (_, Constant(true)) => Constant(true),
            (Constant(false), b) | (b, Constant(false)) => b,
            (Predicate(a), Predicate(b)) => Predicate(a | b),
        }
    }
}

/// Solve both predicates under the same checkpoint constraints. A feasible
/// conflict takes priority over missing evidence on another path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasConstraints<B> {
    pub conflict: AliasCondition<B>,
    pub unknown: AliasCondition<B>,
}

/// An operation affecting a borrowed or manually dropped value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessKind {
    Read,
    Write,
    /// Replace the entire dropped value without reading its old contents.
    Reinitialize,
    /// An operation that may invalidate the backing storage.
    Invalidate,
    /// The original pointer escapes to a call with unrestricted access.
    Escape,
}

/// One observation from exploration. Both predicates can be symbolic.
#[derive(Clone, Debug)]
pub struct AccessEvent<B> {
    pub kind: AccessKind,
    /// Path condition under which the access occurs while the view is live.
    pub guard: B,
    /// The access affects the borrowed bytes or their backing storage.
    pub overlaps: B,
}

/// Observations about the original storage and the value produced by one read.
/// Only combine drops observed on the same execution path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadEvent {
    ResultLocal,
    ResultReturned,
    SourceAbandoned,
    SourceDropped,
    ResultDropped,
}

impl Alias {
    /// Check a new borrow or ownership transfer against existing aliases and later accesses.
    ///
    /// * `current` is the permission requested now. Use [`Access::Shared`] for
    ///   `&T` and [`Access::Exclusive`] for `&mut T` or a reconstructed owner.
    /// * `initial_state` contains the source permission and other alias facts
    ///   at this checkpoint. A conflict can exist even with no later accesses.
    /// * `future_accesses` contains independent accesses while the new view is
    ///   live. Exclude accesses authorized by the new view itself.
    ///
    /// Solve [`AliasConstraints::conflict`] first, then [`AliasConstraints::unknown`]
    /// under the same path conditions.
    pub fn check_accesses<B>(
        current: Access,
        initial_state: impl IntoIterator<Item = AliasFact<B>>,
        future_accesses: impl IntoIterator<Item = AccessEvent<B>>,
    ) -> AliasConstraints<B>
    where
        B: BitAnd<Output = B> + BitOr<Output = B> + Not<Output = B>,
    {
        let mut conflict = Constant(false);
        let mut unknown = Constant(false);
        for fact in initial_state {
            let (guard, overlap, incompatible) = match fact {
                AliasFact::Source(Access::Exclusive) => continue,
                AliasFact::Source(Access::Shared) if current == Access::Shared => continue,
                AliasFact::Unbacked if current == Access::Shared => {
                    unknown = Constant(true);
                    continue;
                }
                AliasFact::Source(Access::Shared) | AliasFact::Unbacked => {
                    conflict = Constant(true);
                    continue;
                }
                AliasFact::Independent {
                    access,
                    guard,
                    overlaps,
                } => {
                    if current == Access::Shared && access == Access::Shared {
                        continue;
                    }
                    (Predicate(guard), overlaps, true)
                }
                AliasFact::SharedBorrow { overlaps, freeze } => {
                    if current == Access::Shared {
                        continue;
                    }
                    (Constant(true), overlaps, freeze)
                }
                AliasFact::Parent {
                    overlaps,
                    inactive,
                    within_parent,
                } => {
                    let guard = match within_parent {
                        Some(within) if inactive => Predicate(!within),
                        _ => Constant(true),
                    };
                    (guard, overlaps, false)
                }
            };
            match overlap {
                Some(overlap) if incompatible => conflict = conflict.or(guard.and(overlap)),
                Some(overlap) => unknown = unknown.or(guard.and(overlap)),
                None => unknown = unknown.or(guard),
            }
        }
        for event in future_accesses {
            if current != Access::Shared || event.kind != AccessKind::Read {
                conflict = conflict.or(Predicate(event.guard & event.overlaps));
            }
        }
        AliasConstraints { conflict, unknown }
    }

    /// After a manual drop, accesses must wait for whole-value reinitialization.
    /// Supply events in execution order on one path, including any read of the
    /// old value before the assignment that replaces it.
    pub fn check_drop<B>(events: impl IntoIterator<Item = AccessEvent<B>>) -> AliasConstraints<B>
    where
        B: Clone + BitAnd<Output = B> + BitOr<Output = B> + Not<Output = B>,
    {
        let mut dropped = Constant(true);
        let mut conflict = Constant(false);
        for event in events {
            let active = event.guard & event.overlaps;
            if event.kind == AccessKind::Reinitialize {
                dropped = dropped.and(!active);
            } else {
                conflict = conflict.or(dropped.clone().and(active));
            }
        }
        AliasConstraints {
            conflict,
            unknown: Constant(false),
        }
    }

    /// Each path supplies its guard and the observations about the source
    /// and the result. Drops on different paths cannot form a double drop.
    pub fn check_read<B>(
        is_copy: bool,
        paths: impl IntoIterator<Item = (B, Vec<ReadEvent>)>,
    ) -> AliasConstraints<B>
    where
        B: BitOr<Output = B>,
    {
        Self::check_copy(is_copy, Some(1), paths)
    }

    /// No duplicate owner is created for zero elements or a Copy pointee.
    /// For one element, follow the destination as the read result. A single
    /// source/result pair cannot account for an array of non-Copy values.
    pub fn check_copy<B>(
        is_copy: bool,
        count: Option<u64>,
        paths: impl IntoIterator<Item = (B, Vec<ReadEvent>)>,
    ) -> AliasConstraints<B>
    where
        B: BitOr<Output = B>,
    {
        let mut conflict = Constant(false);
        let mut unknown = Constant(false);
        if is_copy || count == Some(0) {
            return AliasConstraints { conflict, unknown };
        }
        let mut observed = false;
        for (guard, events) in paths {
            observed = true;
            if count != Some(1) {
                unknown = unknown.or(Predicate(guard));
                continue;
            }
            use ReadEvent::*;
            if events.contains(&ResultReturned)
                || (events.contains(&SourceDropped) && events.contains(&ResultDropped))
            {
                conflict = conflict.or(Predicate(guard));
            } else if !events.contains(&ResultLocal) && !events.contains(&SourceAbandoned) {
                unknown = unknown.or(Predicate(guard));
            }
        }
        if !observed {
            unknown = Constant(true);
        }
        AliasConstraints { conflict, unknown }
    }
}
