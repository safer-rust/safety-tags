use super::Alias;
use crate::formula::Logic;
use std::ops::Not;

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
    /// A view returned from a raw pointer without a backing borrow,
    /// encapsulated field or delegated caller obligation.
    RawReturn,
    /// A direct dereference of a raw parameter. The caller may have
    /// accepted the hazard through its contract.
    RawInput {
        escapes: B,
        delegated: bool,
    },
    /// A safe method or free function can access the same raw field.
    /// The two permissions describe the current and competing receivers.
    FieldAccess {
        receiver: Access,
        other: Access,
        writes: bool,
        exposes: bool,
    },
    Shared {
        overlaps: Option<B>,
        freeze: bool,
    },
    Exclusive {
        overlaps: Option<B>,
        derived: bool,
        inactive: bool,
        within_parent: Option<B>,
    },
    /// A private field or a live view retains access when the guard holds.
    Retained {
        guard: B,
        overlaps: Option<B>,
    },
    /// Unrestricted access is already possible through a public field.
    Exposed,
}

/// Solve both predicates under the same checkpoint constraints. A feasible
/// conflict takes priority over missing evidence on another path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasConstraints<B> {
    pub conflict: B,
    pub unknown: B,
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
    /// Build constraints from checkpoint facts and independent later accesses.
    /// A derived borrow needs both an inactive parent and containment. Failure
    /// to prove that sufficient condition alone is not a confirmed conflict.
    pub fn check_accesses<D: Logic>(
        logic: &D,
        facts: impl IntoIterator<Item = AliasFact<D::Bool>>,
        view: Access,
        events: impl IntoIterator<Item = AccessEvent<D::Bool>>,
    ) -> AliasConstraints<D::Bool>
    where
        D::Bool: Not<Output = D::Bool>,
    {
        let mut conflict = !logic.truth();
        let mut unknown = !logic.truth();
        for fact in facts {
            let (guard, overlap, incompatible) = match fact {
                AliasFact::RawInput { escapes, delegated } => {
                    if !delegated {
                        unknown = unknown | escapes;
                    }
                    continue;
                }
                AliasFact::FieldAccess {
                    receiver,
                    other,
                    writes,
                    exposes,
                } => {
                    // A shared receiver excludes a competing exclusive borrow.
                    // An exclusive peer matters only if it writes the field.
                    if match other {
                        Access::Shared => writes || exposes,
                        Access::Exclusive => receiver == Access::Exclusive && writes,
                    } {
                        conflict = logic.truth();
                    }
                    continue;
                }
                AliasFact::Source(Access::Exclusive) => continue,
                AliasFact::Source(Access::Shared) if view == Access::Shared => continue,
                AliasFact::RawReturn if view == Access::Shared => {
                    unknown = logic.truth();
                    continue;
                }
                AliasFact::Source(Access::Shared) | AliasFact::RawReturn | AliasFact::Exposed => {
                    conflict = logic.truth();
                    continue;
                }
                AliasFact::Retained { guard, overlaps } => {
                    if view == Access::Shared {
                        continue;
                    }
                    (guard, overlaps, true)
                }
                AliasFact::Shared { overlaps, freeze } => {
                    if view == Access::Shared {
                        continue;
                    }
                    (logic.truth(), overlaps, freeze)
                }
                AliasFact::Exclusive {
                    overlaps,
                    derived,
                    inactive,
                    within_parent,
                } => {
                    let guard = if derived && inactive {
                        within_parent.map_or_else(|| logic.truth(), |within| !within)
                    } else {
                        logic.truth()
                    };
                    (guard, overlaps, !derived)
                }
            };
            match overlap {
                Some(overlap) if incompatible => conflict = conflict | (guard & overlap),
                Some(overlap) => unknown = unknown | (guard & overlap),
                None => unknown = unknown | guard,
            }
        }
        for event in events {
            if view != Access::Shared || event.kind != AccessKind::Read {
                conflict = conflict | (event.guard & event.overlaps);
            }
        }
        AliasConstraints { conflict, unknown }
    }

    /// After a manual drop, accesses must wait for whole-value reinitialization.
    /// Supply events in execution order on one path, including any read of the
    /// old value before the assignment that replaces it.
    pub fn check_drop<D: Logic>(
        logic: &D,
        events: impl IntoIterator<Item = AccessEvent<D::Bool>>,
    ) -> AliasConstraints<D::Bool>
    where
        D::Bool: Clone + Not<Output = D::Bool>,
    {
        let mut dropped = logic.truth();
        let mut conflict = !logic.truth();
        for event in events {
            let active = event.guard & event.overlaps;
            if event.kind == AccessKind::Reinitialize {
                dropped = dropped & !active;
            } else {
                conflict = conflict | (dropped.clone() & active);
            }
        }
        AliasConstraints {
            conflict,
            unknown: !logic.truth(),
        }
    }

    /// Each path supplies its guard and the observations about the source
    /// and the result. Drops on different paths cannot form a double drop.
    pub fn check_read<D: Logic>(
        logic: &D,
        is_copy: bool,
        paths: impl IntoIterator<Item = (D::Bool, Vec<ReadEvent>)>,
    ) -> AliasConstraints<D::Bool>
    where
        D::Bool: Not<Output = D::Bool>,
    {
        Self::check_copy(logic, is_copy, Some(1), paths)
    }

    /// No duplicate owner is created for zero elements or a Copy pointee.
    /// For one element, follow the destination as the read result. A single
    /// source/result pair cannot account for an array of non-Copy values.
    pub fn check_copy<D: Logic>(
        logic: &D,
        is_copy: bool,
        count: Option<u64>,
        paths: impl IntoIterator<Item = (D::Bool, Vec<ReadEvent>)>,
    ) -> AliasConstraints<D::Bool>
    where
        D::Bool: Not<Output = D::Bool>,
    {
        let mut conflict = !logic.truth();
        let mut unknown = !logic.truth();
        if is_copy || count == Some(0) {
            return AliasConstraints { conflict, unknown };
        }
        let mut observed = false;
        for (guard, events) in paths {
            observed = true;
            if count != Some(1) {
                unknown = unknown | guard;
                continue;
            }
            use ReadEvent::*;
            if events.contains(&ResultReturned)
                || (events.contains(&SourceDropped) && events.contains(&ResultDropped))
            {
                conflict = conflict | guard;
            } else if !events.contains(&ResultLocal) && !events.contains(&SourceAbandoned) {
                unknown = unknown | guard;
            }
        }
        if !observed {
            unknown = logic.truth();
        }
        AliasConstraints { conflict, unknown }
    }
}
