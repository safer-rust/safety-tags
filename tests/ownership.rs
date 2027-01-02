use safety_tags::ownership::*;
use safety_tags::spec::{Alive, AliveLifetime, AliveState, AliveStorage, Owning, PtrFrom};

#[test]
fn lifetime_bounds_are_queried_only_for_distinct_nonstatic_regions() {
    let unused: fn(&str, &str) -> bool = |_, _| unreachable!();
    let covers = |src, req, bounds: fn(&str, &str) -> bool| {
        AliveLifetime::from_regions(Some(src), req, "static", bounds).outlives
    };
    assert_eq!(covers("a", "a", unused), Some(true));
    assert_eq!(covers("static", "a", unused), Some(true));
    assert_eq!(covers("a", "static", unused), Some(false));
    assert_eq!(covers("a", "b", |_, _| true), Some(true));
    assert_eq!(covers("b", "a", |_, _| false), Some(false));
}

#[test]
fn current_liveness_requires_storage_evidence() {
    let check = |dangling, storage| {
        Alive::check(
            AliveState {
                dangling,
                storage,
                ..Default::default()
            },
            [],
        )
    };
    assert_eq!(check(false, AliveStorage::Unknown), None);
    assert_eq!(check(true, AliveStorage::Unknown), Some(false));
    assert_eq!(check(true, AliveStorage::Live), Some(false));
    assert_eq!(check(false, AliveStorage::Dead), Some(false));
    assert_eq!(check(false, AliveStorage::Live), Some(true));
}

#[test]
fn explicit_lifetime_needs_source_evidence() {
    let state = AliveState {
        storage: AliveStorage::Live,
        ..Default::default()
    };
    let covers = |src, req| {
        Alive::check(
            state,
            [AliveLifetime::from_regions(src, req, "static", |_, _| {
                false
            })],
        )
    };
    assert_eq!(Alive::check(state, []), Some(true));
    assert_eq!(covers(None, "a"), None);
    assert_eq!(covers(Some("a"), "static"), Some(false));
    assert_eq!(covers(Some("static"), "a"), Some(true));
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
fn lifetime_evidence_distinguishes_unknown_from_failure() {
    let storage = |storage| AliveState {
        storage,
        ..Default::default()
    };
    let heap = |local_owner| {
        Alive::check(
            storage(AliveStorage::Heap {
                base_non_null: Some(true),
                local_owner,
            }),
            [AliveLifetime {
                required_static: true,
                outlives: None,
            }],
        )
    };
    assert_eq!(heap(true), Some(false));
    assert_eq!(heap(false), None);
    let external = |live_reference, live_owner, known_origin| {
        Alive::check(
            storage(AliveStorage::External {
                live_reference,
                live_owner,
                known_origin,
            }),
            [],
        )
    };
    assert_eq!(external(false, false, false), None);
    assert_eq!(external(false, false, true), Some(false));
    assert_eq!(external(true, false, false), Some(true));
    assert_eq!(external(false, true, false), Some(true));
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
fn returned_reference_requires_source_evidence_for_a_required_region() {
    let state = AliveState {
        storage: AliveStorage::Live,
        ..Default::default()
    };
    let returned = |src, req| AliveLifetime::from_regions(src, req, u8::MAX, |src, req| src >= req);
    assert_eq!(Alive::check(state, []), Some(true));
    assert_eq!(Alive::check(state, [returned(None, 1)]), None);
    for (source, required, expected) in [(1, 2, false), (2, 1, true)] {
        assert_eq!(
            Alive::check(
                state,
                [
                    returned(Some(source), source),
                    returned(Some(source), required)
                ]
            ),
            Some(expected)
        );
    }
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
