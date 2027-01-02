use super::Alias;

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

    // Ownership duplication and transfer

    /// Checked when a read such as `ptr::read` produces a value.
    /// Queries the source and result only if duplication needs justification.
    pub fn check_read(
        hazard_accepted: bool,
        is_copy: impl FnOnce() -> bool,
        effect: impl FnOnce() -> ReadEffect,
    ) -> AliasResult {
        if hazard_accepted || is_copy() {
            return AliasResult::NoConflict;
        }
        match effect() {
            ReadEffect::Local | ReadEffect::SourceAbandoned => AliasResult::NoConflict,
            ReadEffect::Returned | ReadEffect::BothDropped => AliasResult::Conflict,
            ReadEffect::Unknown => AliasResult::Unknown,
        }
    }

    /// Checked when an operation such as `ptr::copy` duplicates memory.
    /// Without an accepted source hazard or a `Copy` pointee, the result is unknown.
    pub fn check_copy(hazard_accepted: bool, is_copy: impl FnOnce() -> bool) -> AliasResult {
        if hazard_accepted || is_copy() {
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
