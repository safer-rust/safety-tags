use super::Alias;
use AliasCondition::*;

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
    RawInput { escapes: B, delegated: bool },
    /// A safe method or free function can access the same raw field.
    /// The two permissions describe the current and competing receivers.
    FieldAccess {
        receiver: Access,
        other: Access,
        writes: bool,
        exposes: bool,
    },
    /// A different live shared reference to potentially overlapping bytes.
    Shared {
        overlaps: Option<B>,
        /// Whether the live reference's pointee implements `Freeze`.
        freeze: bool,
    },
    /// A live exclusive reference that could be the parent of the new borrow.
    Exclusive {
        overlaps: Option<B>,
        /// The new borrow derives from this reference.
        derived: bool,
        /// The parent remains unused during the new borrow.
        inactive: bool,
        /// Whether the new byte range lies entirely inside the parent's range.
        within_parent: Option<B>,
    },
    /// A private field or a live view retains access when the guard holds.
    Retained { guard: B, overlaps: Option<B> },
    /// Unrestricted access is already possible through a public field.
    Exposed,
}

/// A condition built from opaque host predicates. The host supplies the
/// checkpoint path constraints separately when testing feasibility.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasCondition<B> {
    Constant(bool),
    Predicate(B),
    Not(Box<Self>),
    /// All terms must hold. An empty conjunction is true.
    All(Vec<Self>),
    /// At least one term must hold. An empty disjunction is false.
    Any(Vec<Self>),
}

impl AliasCondition<bool> {
    /// Evaluate concrete observations without a solver.
    pub fn holds(&self) -> bool {
        match self {
            Constant(b) | Predicate(b) => *b,
            Not(term) => !term.holds(),
            All(terms) => terms.iter().all(Self::holds),
            Any(terms) => terms.iter().any(Self::holds),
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
    ) -> AliasConstraints<B> {
        let mut conflict = Vec::new();
        let mut unknown = Vec::new();
        for fact in initial_state {
            let (guard, overlap, incompatible) = match fact {
                AliasFact::RawInput { escapes, delegated } => {
                    if !delegated {
                        unknown.push(Predicate(escapes));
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
                        conflict.push(Constant(true));
                    }
                    continue;
                }
                AliasFact::Source(Access::Exclusive) => continue,
                AliasFact::Source(Access::Shared) if current == Access::Shared => continue,
                AliasFact::RawReturn if current == Access::Shared => {
                    unknown.push(Constant(true));
                    continue;
                }
                AliasFact::Source(Access::Shared) | AliasFact::RawReturn | AliasFact::Exposed => {
                    conflict.push(Constant(true));
                    continue;
                }
                AliasFact::Retained { guard, overlaps } => {
                    if current == Access::Shared {
                        continue;
                    }
                    (Predicate(guard), overlaps, true)
                }
                AliasFact::Shared { overlaps, freeze } => {
                    if current == Access::Shared {
                        continue;
                    }
                    (Constant(true), overlaps, freeze)
                }
                AliasFact::Exclusive {
                    overlaps,
                    derived,
                    inactive,
                    within_parent,
                } => {
                    let guard = if derived && inactive {
                        within_parent
                            .map_or(Constant(true), |within| Not(Box::new(Predicate(within))))
                    } else {
                        Constant(true)
                    };
                    (guard, overlaps, !derived)
                }
            };
            match overlap {
                Some(overlap) if incompatible => {
                    conflict.push(All(vec![guard, Predicate(overlap)]))
                }
                Some(overlap) => unknown.push(All(vec![guard, Predicate(overlap)])),
                None => unknown.push(guard),
            }
        }
        for event in future_accesses {
            if current != Access::Shared || event.kind != AccessKind::Read {
                conflict.push(All(vec![Predicate(event.guard), Predicate(event.overlaps)]));
            }
        }
        AliasConstraints {
            conflict: Any(conflict),
            unknown: Any(unknown),
        }
    }

    /// After a manual drop, accesses must wait for whole-value reinitialization.
    /// Supply events in execution order on one path, including any read of the
    /// old value before the assignment that replaces it.
    pub fn check_drop<B>(events: impl IntoIterator<Item = AccessEvent<B>>) -> AliasConstraints<B> {
        // Work backwards so each replacement guards only later accesses.
        let mut conflict = Constant(false);
        for event in events.into_iter().collect::<Vec<_>>().into_iter().rev() {
            let active = All(vec![Predicate(event.guard), Predicate(event.overlaps)]);
            conflict = if event.kind == AccessKind::Reinitialize {
                All(vec![Not(Box::new(active)), conflict])
            } else {
                Any(vec![active, conflict])
            };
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
    ) -> AliasConstraints<B> {
        Self::check_copy(is_copy, Some(1), paths)
    }

    /// No duplicate owner is created for zero elements or a Copy pointee.
    /// For one element, follow the destination as the read result. A single
    /// source/result pair cannot account for an array of non-Copy values.
    pub fn check_copy<B>(
        is_copy: bool,
        count: Option<u64>,
        paths: impl IntoIterator<Item = (B, Vec<ReadEvent>)>,
    ) -> AliasConstraints<B> {
        let mut conflict = Vec::new();
        let mut unknown = Vec::new();
        if is_copy || count == Some(0) {
            return AliasConstraints {
                conflict: Any(conflict),
                unknown: Any(unknown),
            };
        }
        let mut observed = false;
        for (guard, events) in paths {
            observed = true;
            if count != Some(1) {
                unknown.push(Predicate(guard));
                continue;
            }
            use ReadEvent::*;
            if events.contains(&ResultReturned)
                || (events.contains(&SourceDropped) && events.contains(&ResultDropped))
            {
                conflict.push(Predicate(guard));
            } else if !events.contains(&ResultLocal) && !events.contains(&SourceAbandoned) {
                unknown.push(Predicate(guard));
            }
        }
        if !observed {
            unknown.push(Constant(true));
        }
        AliasConstraints {
            conflict: Any(conflict),
            unknown: Any(unknown),
        }
    }
}
