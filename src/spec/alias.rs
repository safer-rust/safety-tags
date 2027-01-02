use super::Alias;
use crate::formula::Logic;
use std::ops::Not;

/// Verdict for an aliasing hazard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasResult {
    Conflict,
    NoConflict,
    Unknown,
}

/// Access granted by a reference, independent of the raw pointer's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Shared,
    Exclusive,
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

/// How the new borrow relates to an existing exclusive borrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowRelation {
    /// The new borrow does not derive from the live borrow.
    Independent,
    /// The new borrow derives from the live borrow, its range lies inside
    /// the parent's range, and the parent is inactive during the reborrow.
    ValidReborrow,
    /// The verifier cannot establish either relationship.
    Unknown,
}

/// What happens to a value read from a source that cannot freely be copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadEffect {
    Local,
    Returned,
    SourceAbandoned,
    BothDropped,
    Unknown,
}

/// Observations about aliases of a pointer transferred to an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferEffect {
    /// No prior view or later use of the original pointer was found.
    Isolated,
    PreExistingView,
    RawAccess,
    PassedToCall,
    /// The analysis could not establish what happened to the pointer.
    Unknown,
}

impl Alias {
    // Reference aliasing

    /// Compare a new reference with one live reference at creation.
    /// `overlaps` is `Some(true)` for feasible byte overlap, `Some(false)` for
    /// disjoint ranges or distinct allocations, and `None` if undecided.
    /// For a shared live reference only `pointee_freeze` matters, and for an
    /// exclusive one only `relation` matters. Check later accesses separately.
    pub fn check_borrow(
        new: Access,
        live: Access,
        overlaps: Option<bool>,
        pointee_freeze: bool,
        relation: BorrowRelation,
    ) -> AliasResult {
        if overlaps == Some(false) || (new == Access::Shared && live == Access::Shared) {
            return AliasResult::NoConflict;
        }
        let incompatible = match live {
            Access::Shared => pointee_freeze,
            Access::Exclusive => match relation {
                BorrowRelation::ValidReborrow => return AliasResult::NoConflict,
                BorrowRelation::Independent => true,
                BorrowRelation::Unknown => false,
            },
        };
        if incompatible && overlaps == Some(true) {
            AliasResult::Conflict
        } else {
            AliasResult::Unknown
        }
    }

    /// Safety condition for one later access through an independent alias.
    pub fn check_access<D: Logic>(logic: &D, view: Access, event: AccessEvent<D::Bool>) -> D::Bool
    where
        D::Bool: Not<Output = D::Bool>,
    {
        if view == Access::Shared && event.kind == AccessKind::Read {
            return logic.truth();
        }
        !(event.guard & event.overlaps)
    }

    /// Conjoin the conditions for all later accesses to one view. The host
    /// checks the negation under its path constraints. An incomplete trace
    /// can establish a conflict but cannot establish safety.
    pub fn check_accesses<D: Logic>(
        logic: &D,
        view: Access,
        events: impl IntoIterator<Item = AccessEvent<D::Bool>>,
    ) -> D::Bool
    where
        D::Bool: Not<Output = D::Bool>,
    {
        events.into_iter().fold(logic.truth(), |safe, event| {
            safe & Self::check_access(logic, view, event)
        })
    }

    /// After a manual drop, accesses must wait for whole-value reinitialization.
    /// Supply events in execution order on one path, including any read of the
    /// old value before the assignment that replaces it.
    pub fn check_drop<D: Logic>(
        logic: &D,
        events: impl IntoIterator<Item = AccessEvent<D::Bool>>,
    ) -> D::Bool
    where
        D::Bool: Clone + Not<Output = D::Bool>,
    {
        let mut dropped = logic.truth();
        let mut safe = logic.truth();
        for event in events {
            let active = event.guard & event.overlaps;
            if event.kind == AccessKind::Reinitialize {
                dropped = dropped & !active;
            } else {
                safe = safe & !(dropped.clone() & active);
            }
        }
        safe
    }

    // Ownership duplication and transfer

    /// Checked when a read such as `ptr::read` produces a value.
    /// A `Copy` pointee needs no further evidence. For other types, describe
    /// what happened to the source and result, or pass [`ReadEffect::Unknown`].
    pub fn check_read(is_copy: bool, effect: ReadEffect) -> AliasResult {
        if is_copy {
            return AliasResult::NoConflict;
        }
        match effect {
            ReadEffect::Local | ReadEffect::SourceAbandoned => AliasResult::NoConflict,
            ReadEffect::Returned | ReadEffect::BothDropped => AliasResult::Conflict,
            ReadEffect::Unknown => AliasResult::Unknown,
        }
    }

    /// Checked when an operation such as `ptr::copy` duplicates memory.
    /// A byte copy of a non-`Copy` value alone cannot establish a conflict.
    pub fn check_copy(is_copy: bool) -> AliasResult {
        if is_copy {
            AliasResult::NoConflict
        } else {
            AliasResult::Unknown
        }
    }

    /// Checked when an operation such as `Box::from_raw` takes ownership of a pointer.
    pub fn check_ownership_transfer(effect: TransferEffect) -> AliasResult {
        match effect {
            TransferEffect::Isolated => AliasResult::NoConflict,
            TransferEffect::PreExistingView
            | TransferEffect::RawAccess
            | TransferEffect::PassedToCall => AliasResult::Conflict,
            TransferEffect::Unknown => AliasResult::Unknown,
        }
    }
}
