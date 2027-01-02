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
    /// Access the pointer inherits from its source references before the first event.
    pub pointer_access: Option<Access>,
    /// Other live aliases that may constrain the requested access.
    pub other_aliases: Vec<LiveAlias<B>>,
}

impl<B> Default for AliasState<B> {
    fn default() -> Self {
        Self {
            pointer_access: None,
            other_aliases: Vec::new(),
        }
    }
}

/// A live alias subject to the ordinary access compatibility rules.
/// The host excludes accesses permitted by its memory model and tracks
/// unresolved exceptions separately.
#[derive(Clone, Debug)]
pub struct LiveAlias<B> {
    pub access: Access,
    /// Condition under which this alias participates in the check.
    pub guard: B,
    /// Whether this alias and the new borrow share any bytes.
    /// Use [`Alias::ranges_overlap`] for concrete byte ranges and `None`
    /// when the bounds are unknown.
    pub memory_overlap: Option<B>,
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

/// Start with one borrow or manual drop. Each later event carries the
/// condition under which it affects the same bytes or backing storage.
/// Use `true` for an unconditional access to the target.
#[derive(Clone, Debug)]
pub enum AccessEvent<B> {
    /// Use exclusive access for ownership reconstruction.
    Borrow(Access),
    Drop,
    Read(B),
    Write(B),
    /// Replace the entire dropped value without reading its old contents.
    Reinitialize(B),
    /// An operation that may invalidate the backing storage.
    Invalidate(B),
    /// The original pointer escapes to a call with unrestricted access.
    Escape(B),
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
    /// Whether two byte ranges in the same address space share any bytes.
    /// Each start is followed by its length in bytes. Empty or adjacent
    /// ranges are disjoint. For symbolic bounds, negate [`super::NonOverlap::check_regions`].
    pub fn ranges_overlap(left: u64, left_bytes: u64, right: u64, right_bytes: u64) -> bool {
        !super::NonOverlap::check_bytes(left, left_bytes, right, right_bytes)
    }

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
            if access == Access::Exclusive && state.pointer_access == Some(Access::Shared) {
                conflict = Constant(true);
            }
            for alias in state.other_aliases {
                if access == Access::Shared && alias.access == Access::Shared {
                    continue;
                }
                match alias.memory_overlap {
                    Some(overlap) => conflict = conflict.or(Predicate(alias.guard & overlap)),
                    None => unknown = unknown.or(Predicate(alias.guard)),
                }
            }
        }

        let mut dropped = Constant(true);
        for event in events {
            use AccessEvent::*;
            let active = match event {
                Borrow(_) | Drop => {
                    unknown = Constant(true);
                    break;
                }
                Read(_) if current == Some(Access::Shared) => continue,
                Reinitialize(when) if current.is_none() => {
                    dropped = dropped.and(!when);
                    continue;
                }
                Read(when) | Write(when) | Reinitialize(when) | Invalidate(when) | Escape(when) => {
                    when
                }
            };
            conflict = conflict.or(if current.is_some() {
                Predicate(active)
            } else {
                dropped.clone().and(active)
            });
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
