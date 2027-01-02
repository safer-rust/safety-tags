use super::Alias;
use AliasCondition::*;
use std::ops::{BitAnd, BitOr, Not};

/// Access granted by a reference, independent of the raw pointer's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Shared,
    Exclusive,
}

/// Permissions and live aliases just before the first event.
#[derive(Clone, Debug)]
pub struct AliasState<B> {
    /// Most restrictive source permission, if a reference supplies one.
    pub source: Option<Access>,
    pub aliases: Vec<LiveAlias<B>>,
}

impl<B> Default for AliasState<B> {
    fn default() -> Self {
        Self {
            source: None,
            aliases: Vec::new(),
        }
    }
}

/// An alias active under `guard`. Missing byte bounds leave overlap unresolved.
#[derive(Clone, Debug)]
pub struct LiveAlias<B> {
    pub kind: AliasKind<B>,
    pub guard: B,
    pub overlaps: Option<B>,
}

#[derive(Clone, Debug)]
pub enum AliasKind<B> {
    /// A retained read-only permission.
    ReadOnly,
    /// A shared reference whose pointee may allow interior mutation.
    Shared { freeze: bool },
    /// An independent exclusive permission.
    Exclusive,
    /// The exclusive reference from which the new view derives.
    Parent {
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

/// Start a trace with one borrow or manual drop, followed by accesses.
#[derive(Clone, Debug)]
pub enum AccessEvent<B> {
    /// Use exclusive access for ownership reconstruction.
    Borrow(Access),
    Drop,
    Access {
        kind: AccessKind,
        /// Path and liveness condition for this access.
        guard: B,
        /// The access affects the same bytes or backing storage.
        overlaps: B,
    },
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
    /// Check one borrow or manual drop against the state at the checkpoint
    /// and later accesses. A borrow excludes accesses authorized by the
    /// new view itself. After a drop, supply one path in execution order.
    /// Only whole-value reinitialization permits subsequent use.
    ///
    /// Missing or misplaced checkpoint events leave the check unresolved.
    pub fn check<B>(
        state: AliasState<B>,
        events: impl IntoIterator<Item = AccessEvent<B>>,
    ) -> AliasConstraints<B>
    where
        B: Clone + BitAnd<Output = B> + BitOr<Output = B> + Not<Output = B>,
    {
        let mut events = events.into_iter();
        let mut conflict = Constant(false);
        let mut unknown = Constant(false);
        let current = match events.next() {
            Some(AccessEvent::Borrow(access)) => Some(access),
            Some(AccessEvent::Drop) => None,
            _ => {
                return AliasConstraints {
                    conflict,
                    unknown: Constant(true),
                };
            }
        };

        if let Some(access) = current {
            if access == Access::Exclusive && state.source == Some(Access::Shared) {
                conflict = Constant(true);
            }
            for LiveAlias {
                kind,
                guard,
                overlaps,
            } in state.aliases
            {
                let mut active = Predicate(guard);
                let incompatible = match kind {
                    AliasKind::ReadOnly | AliasKind::Shared { .. } if access == Access::Shared => {
                        continue;
                    }
                    AliasKind::ReadOnly | AliasKind::Exclusive => true,
                    AliasKind::Shared { freeze } => freeze,
                    AliasKind::Parent {
                        inactive,
                        within_parent,
                    } => {
                        if let (true, Some(within)) = (inactive, within_parent) {
                            active = active.and(!within);
                        }
                        false
                    }
                };
                match overlaps {
                    Some(overlap) if incompatible => conflict = conflict.or(active.and(overlap)),
                    Some(overlap) => unknown = unknown.or(active.and(overlap)),
                    None => unknown = unknown.or(active),
                }
            }
        }

        let mut dropped = Constant(true);
        for event in events {
            let AccessEvent::Access {
                kind,
                guard,
                overlaps,
            } = event
            else {
                unknown = Constant(true);
                break;
            };
            match current {
                Some(Access::Shared) if kind == AccessKind::Read => continue,
                Some(_) => conflict = conflict.or(Predicate(guard & overlaps)),
                None if kind == AccessKind::Reinitialize => {
                    dropped = dropped.and(!(guard & overlaps))
                }
                None => conflict = conflict.or(dropped.clone().and(guard & overlaps)),
            }
        }
        AliasConstraints { conflict, unknown }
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
