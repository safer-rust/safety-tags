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

/// Start each trace with `Borrow`, `Drop` or `Duplicate`. Memory accesses
/// carry the condition under which they affect the target. Ownership
/// observations after a duplicate must belong to one execution path.
#[derive(Clone, Debug)]
pub enum AccessEvent<B> {
    /// Use exclusive access for ownership reconstruction.
    Borrow(Access),
    Drop,
    /// Bitwise duplication by `ptr::read` (one element) or `ptr::copy`.
    Duplicate {
        is_copy: bool,
        count: Option<u64>,
    },

    Read(B),
    Write(B),
    /// Replace the entire dropped value without reading its old contents.
    Reinitialize(B),
    /// An operation that may invalidate the backing storage.
    Invalidate(B),
    /// The original pointer escapes to a call with unrestricted access.
    Escape(B),

    /// The duplicated value stays local to this function.
    ResultLocal,
    ResultReturned,
    /// The original owner relinquishes the value without dropping it.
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

    /// Check one operation and its continuation. For a borrow, supply the
    /// initial state and exclude accesses authorized by the new view.
    /// For a manual drop or a duplicate, pass the default state and one
    /// path at a time. Apply the path guard to both returned conditions.
    /// Missing or misplaced checkpoint events leave the check unresolved.
    pub fn check<B>(
        state: AliasState<B>,
        events: impl IntoIterator<Item = AccessEvent<B>>,
    ) -> AliasConstraints<B>
    where
        B: Clone + BitAnd<Output = B> + BitOr<Output = B> + Not<Output = B>,
    {
        use AccessEvent::*;
        let mut events = events.into_iter();
        let mut conflict = Constant(false);
        let mut unknown = Constant(false);
        let current = match events.next() {
            Some(Borrow(access)) => Some(access),
            Some(Drop) => None,
            Some(Duplicate { is_copy, count }) => {
                return Self::duplicate(is_copy, count, events);
            }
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
            let active = match event {
                Read(_) if current == Some(Access::Shared) => continue,
                Reinitialize(when) if current.is_none() => {
                    dropped = dropped.and(!when);
                    continue;
                }
                Read(when) | Write(when) | Reinitialize(when) | Invalidate(when) | Escape(when) => {
                    when
                }
                _ => {
                    unknown = Constant(true);
                    break;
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

    // A single source/result pair can only describe one non-Copy element.
    fn duplicate<B>(
        is_copy: bool,
        count: Option<u64>,
        events: impl Iterator<Item = AccessEvent<B>>,
    ) -> AliasConstraints<B> {
        use AccessEvent::*;
        let mut source_dropped = false;
        let mut result_dropped = false;
        let mut returned = false;
        let mut local_or_abandoned = false;
        let mut invalid = false;
        for event in events {
            match event {
                ResultLocal | SourceAbandoned => local_or_abandoned = true,
                ResultReturned => returned = true,
                SourceDropped => source_dropped = true,
                ResultDropped => result_dropped = true,
                _ => {
                    invalid = true;
                    break;
                }
            }
        }
        let needs_owner_check = !is_copy && count != Some(0);
        let conflict = needs_owner_check
            && count == Some(1)
            && (returned || (source_dropped && result_dropped));
        let unknown = invalid
            || (needs_owner_check && !conflict && (count != Some(1) || !local_or_abandoned));
        AliasConstraints {
            conflict: Constant(conflict),
            unknown: Constant(unknown),
        }
    }
}
