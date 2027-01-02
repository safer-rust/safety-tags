use safety_tags::ownership::*;
use safety_tags::spec::{Alive, Owning, PtrFrom};

#[test]
fn known_failure_overrides_missing_evidence_for_nonempty_storage() {
    assert_eq!(Alive::check(None, Some(false), Some(false)), Some(false));
    assert_eq!(Alive::check(Some(false), None, Some(false)), Some(false));
}

#[test]
fn current_liveness_requires_storage_evidence() {
    for live in [None, Some(false), Some(true)] {
        assert_eq!(Alive::check(live, Some(true), Some(false)), live);
    }
}

#[test]
fn explicit_lifetime_needs_source_evidence() {
    for outlives in [None, Some(false), Some(true)] {
        assert_eq!(Alive::check(Some(true), outlives, Some(false)), outlives);
    }
}

#[test]
fn ownership_transfer_and_reconstruction() {
    assert!(!PtrFrom::check(None, || unreachable!()));
    assert!(PtrFrom::check(Some(1), || unreachable!()));
    assert!(PtrFrom::check(Some(0), || false));
    assert!(!PtrFrom::check(Some(0), || true));
}

fn check_live_owner(facts: Ownership, competing_owner: bool) -> Option<bool> {
    Owning::check(false, || false, || (facts, competing_owner))
}

#[test]
fn competing_owner_overrides_positive_evidence() {
    let facts = Ownership {
        storage: Storage::Raw,
        origin: Origin::RawOrShared,
        field_invariant: false,
        declared_owner: false,
        manually_drop: false,
    };
    assert_eq!(check_live_owner(facts, false), None);
    for evidence in [
        Ownership {
            declared_owner: true,
            ..facts
        },
        Ownership {
            origin: Origin::Owner { standard: true },
            ..facts
        },
        Ownership {
            origin: Origin::MutableBorrow,
            field_invariant: true,
            ..facts
        },
        Ownership {
            origin: Origin::Unresolved,
            storage: Storage::Internal,
            ..facts
        },
    ] {
        assert_eq!(check_live_owner(evidence, false), Some(true));
        assert_eq!(check_live_owner(evidence, true), Some(false));
    }
}

#[test]
fn manual_drop_requires_a_local_owner_or_mutable_borrow() {
    let facts = Ownership {
        storage: Storage::Local,
        origin: Origin::MutableBorrow,
        field_invariant: false,
        declared_owner: false,
        manually_drop: true,
    };
    assert_eq!(check_live_owner(facts, false), Some(true));
    assert_eq!(
        check_live_owner(
            Ownership {
                origin: Origin::Owner { standard: false },
                ..facts
            },
            false
        ),
        Some(true)
    );
    assert_eq!(
        check_live_owner(
            Ownership {
                manually_drop: false,
                ..facts
            },
            false
        ),
        None
    );
    assert_eq!(
        check_live_owner(
            Ownership {
                storage: Storage::Raw,
                ..facts
            },
            false
        ),
        None
    );
    assert_eq!(
        check_live_owner(
            Ownership {
                origin: Origin::RawOrShared,
                ..facts
            },
            false
        ),
        None
    );
}

#[test]
fn transfer_requires_the_same_owner_and_root() {
    let lookup = |owner, root| PtrFrom::matching_shares("Rc", root, owner, 7, 2);
    assert_eq!(lookup("Rc", Some(7)), Some(2));
    assert_eq!(lookup("Arc", Some(7)), None);
    assert_eq!(lookup("Rc", Some(8)), None);
    assert_eq!(lookup("Rc", None), None);
    assert_eq!(PtrFrom::matching_shares("Rc", Some(7), "Rc", 7, 0), Some(0));
}

#[test]
fn empty_range_needs_no_evidence() {
    assert_eq!(Alive::check(None, None, Some(true)), Some(true));
    assert_eq!(
        Alive::check(Some(false), Some(false), Some(true)),
        Some(true)
    );
}

#[test]
fn resource_identity_does_not_prove_temporal_properties() {
    use safety_tags::spec::{Opened, Pinned};
    assert_eq!(Opened::check(false, None), None);
    assert_eq!(Opened::check(true, None), Some(false));
    assert_eq!(Pinned::check(false, None), None);
    assert_eq!(Pinned::check(true, None), Some(false));
}

#[test]
fn unresolved_count_can_prevent_a_definite_failure() {
    assert_eq!(Alive::check(Some(false), Some(true), None), None);
    assert_eq!(Alive::check(Some(true), Some(false), None), None);
    assert_eq!(Alive::check(Some(true), Some(true), None), Some(true));
}

#[test]
fn ownership_checks_storage_before_element_and_origin_evidence() {
    let unused = || unreachable!();
    assert_eq!(Owning::check(true, || unreachable!(), unused), Some(false));
    assert_eq!(Owning::check(false, || true, unused), Some(true));
    let facts = Ownership {
        storage: Storage::Raw,
        origin: Origin::RawOrShared,
        field_invariant: false,
        declared_owner: false,
        manually_drop: false,
    };
    assert_eq!(Owning::check(false, || false, || (facts, false)), None);
    assert_eq!(
        Owning::check(false, || false, || (facts, true)),
        Some(false)
    );
}
