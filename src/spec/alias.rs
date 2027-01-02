use super::Alias;
use std::ops::{BitAnd, BitOr, Not};

/// Access granted by a reference, independent of the raw pointer's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Shared,
    Exclusive,
}

impl Access {
    /// Whether these access modes can coexist on the same bytes.
    pub fn compatible_with(self, other: Self) -> bool {
        self == Self::Shared && other == Self::Shared
    }
}

/// Permissions and live aliases just before the first event.
#[derive(Clone, Debug)]
pub struct AliasState<B> {
    /// Access the pointer inherits from its source references before the first event.
    pub pointer_access: Option<Access>,
    /// Each pair gives the access mode and the condition under which the
    /// alias is live, overlaps the target and has no special exemption.
    /// Track missing overlap evidence separately for incompatible pairs.
    pub other_aliases: Vec<(Access, B)>,
}

impl<B> Default for AliasState<B> {
    fn default() -> Self {
        Self {
            pointer_access: None,
            other_aliases: Vec::new(),
        }
    }
}

/// Outcome for a single trace, before the host applies its path guard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasResult<B> {
    /// No conflict in the supplied trace.
    Safe,
    /// The trace contains an unconditional conflict.
    Conflict,
    /// The trace lacks enough evidence to decide.
    Unknown,
    /// The trace conflicts exactly when the predicate holds.
    ConflictIf(B),
}

impl AliasResult<bool> {
    /// Evaluate a concrete trace. Missing evidence yields `None`.
    pub fn is_safe(self) -> Option<bool> {
        match self {
            AliasResult::Safe | AliasResult::ConflictIf(false) => Some(true),
            AliasResult::Conflict | AliasResult::ConflictIf(true) => Some(false),
            AliasResult::Unknown => None,
        }
    }
}

fn include<B: BitOr<Output = B>>(terms: &mut Option<B>, term: B) {
    *terms = Some(match terms.take() {
        Some(previous) => previous | term,
        None => term,
    });
}

/// Start each trace with `Borrow`, `Drop` or `Duplicate`. Memory accesses
/// carry the condition under which they affect the target. Ownership
/// observations after a duplicate must belong to one execution path.
#[derive(Clone, Debug)]
pub enum AccessEvent<B> {
    // Checkpoint operations (exactly one, first).
    /// Create a shared or exclusive view, including exclusive ownership reconstruction.
    Borrow(Access),
    /// Manually drop the target before tracking subsequent uses.
    Drop,
    /// Duplicate a value with `ptr::read` (one element) or `ptr::copy`.
    Duplicate { is_copy: bool, count: Option<u64> },

    // Conditional memory accesses after Borrow or Drop.
    /// Read the target through an independent access path.
    Read(B),
    /// Write to the target without establishing full reinitialization.
    Write(B),
    /// Replace the entire target without reading its old value.
    Reinitialize(B),
    /// Perform an operation that may invalidate the backing storage.
    Invalidate(B),
    /// Pass the original pointer to a call with unrestricted access.
    Escape(B),

    // Ownership observations after Duplicate, confined to one path.
    /// The duplicated value stays local to this function.
    ResultLocal,
    /// The duplicated value flows to the function's return value.
    ResultReturned,
    /// The original owner relinquishes the value without dropping it.
    SourceAbandoned,
    /// The original value is dropped on this path.
    SourceDropped,
    /// The duplicated value is dropped on this path.
    ResultDropped,
}

impl Alias {
    /// Check one operation and its continuation. For a borrow, supply the
    /// initial state and exclude accesses authorized by the new view.
    /// For a manual drop or a duplicate, pass the default state and one
    /// path at a time. Apply the path guard to the result.
    /// Malformed traces return [`AliasResult::Unknown`] even if a prefix conflicts.
    pub fn check<B>(
        state: AliasState<B>,
        events: impl IntoIterator<Item = AccessEvent<B>>,
    ) -> AliasResult<B>
    where
        B: Clone + BitAnd<Output = B> + BitOr<Output = B> + Not<Output = B>,
    {
        let mut events = events.into_iter();
        let mut conflict = None;
        let current = match events.next() {
            Some(AccessEvent::Borrow(access)) => Some(access),
            Some(AccessEvent::Drop) => None,
            Some(AccessEvent::Duplicate { is_copy, count }) => {
                return Self::duplicate(is_copy, count, events);
            }
            _ => return AliasResult::Unknown,
        };

        if let Some(access) = current {
            for (other, condition) in state.other_aliases {
                if !access.compatible_with(other) {
                    include(&mut conflict, condition);
                }
            }
        }

        let mut reinitialized: Option<B> = None;
        for event in events {
            let active = match event {
                AccessEvent::Read(_) if current == Some(Access::Shared) => continue,
                AccessEvent::Reinitialize(when) if current.is_none() => {
                    include(&mut reinitialized, when);
                    continue;
                }
                AccessEvent::Read(when)
                | AccessEvent::Write(when)
                | AccessEvent::Reinitialize(when)
                | AccessEvent::Invalidate(when)
                | AccessEvent::Escape(when) => when,
                _ => return AliasResult::Unknown,
            };
            let active = match &reinitialized {
                Some(when) => !when.clone() & active,
                None => active,
            };
            include(&mut conflict, active);
        }
        if current == Some(Access::Exclusive) && state.pointer_access == Some(Access::Shared) {
            AliasResult::Conflict
        } else {
            conflict.map_or(AliasResult::Safe, AliasResult::ConflictIf)
        }
    }

    // A single source/result pair can only describe one non-Copy element.
    fn duplicate<B>(
        is_copy: bool,
        count: Option<u64>,
        events: impl Iterator<Item = AccessEvent<B>>,
    ) -> AliasResult<B> {
        let mut source_dropped = false;
        let mut result_dropped = false;
        let mut returned = false;
        let mut local_or_abandoned = false;
        for event in events {
            match event {
                AccessEvent::ResultLocal | AccessEvent::SourceAbandoned => {
                    local_or_abandoned = true
                }
                AccessEvent::ResultReturned => returned = true,
                AccessEvent::SourceDropped => source_dropped = true,
                AccessEvent::ResultDropped => result_dropped = true,
                _ => return AliasResult::Unknown,
            }
        }
        let needs_owner_check = !is_copy && count != Some(0);
        if !is_copy && count == Some(1) && (returned || (source_dropped && result_dropped)) {
            AliasResult::Conflict
        } else if needs_owner_check && (count != Some(1) || !local_or_abandoned) {
            AliasResult::Unknown
        } else {
            AliasResult::Safe
        }
    }
}
