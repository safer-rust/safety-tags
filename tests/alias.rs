use safety_tags::spec::{Access, Alias, AliasResult, BorrowRelation, ReadEffect, TransferEffect};

#[test]
fn copying_a_non_copy_value_needs_more_evidence() {
    use AliasResult::{NoConflict, Unknown};
    assert_eq!(Alias::check_copy(true), NoConflict);
    assert_eq!(Alias::check_copy(false), Unknown);
}

#[test]
fn reading_a_copy_value_needs_no_effect_evidence() {
    assert_eq!(
        Alias::check_read(true, ReadEffect::Unknown),
        AliasResult::NoConflict
    );
}

#[test]
fn a_read_requires_evidence_about_the_source_and_result() {
    use AliasResult::{Conflict, NoConflict, Unknown};
    let check = |effect| Alias::check_read(false, effect);
    assert_eq!(check(ReadEffect::Local), NoConflict);
    assert_eq!(check(ReadEffect::SourceAbandoned), NoConflict);
    assert_eq!(check(ReadEffect::Returned), Conflict);
    assert_eq!(check(ReadEffect::BothDropped), Conflict);
    assert_eq!(check(ReadEffect::Unknown), Unknown);
}

#[test]
fn ownership_transfer_distinguishes_isolation_from_missing_evidence() {
    use AliasResult::{Conflict, NoConflict, Unknown};
    let check = Alias::check_ownership_transfer;
    assert_eq!(check(TransferEffect::Isolated), NoConflict);
    assert_eq!(check(TransferEffect::PreExistingView), Conflict);
    assert_eq!(check(TransferEffect::RawAccess), Conflict);
    assert_eq!(check(TransferEffect::PassedToCall), Conflict);
    assert_eq!(check(TransferEffect::Unknown), Unknown);
}

#[test]
fn shared_views_need_no_overlap_evidence() {
    use Access::Shared;
    assert_eq!(
        Alias::check_borrow(Shared, Shared, None, true, BorrowRelation::Unknown),
        AliasResult::NoConflict
    );
}

#[test]
fn disjoint_views_do_not_conflict() {
    use Access::{Exclusive, Shared};
    for new in [Shared, Exclusive] {
        for live in [Shared, Exclusive] {
            assert_eq!(
                Alias::check_borrow(new, live, Some(false), true, BorrowRelation::Independent),
                AliasResult::NoConflict
            );
        }
    }
}

#[test]
fn exclusive_access_over_a_shared_view_requires_freeze_to_report_conflict() {
    use Access::{Exclusive, Shared};
    use AliasResult::{Conflict, Unknown};
    for (overlap, freeze, expected) in [
        (Some(true), true, Conflict),
        (Some(true), false, Unknown),
        (None, true, Unknown),
        (None, false, Unknown),
    ] {
        assert_eq!(
            Alias::check_borrow(Exclusive, Shared, overlap, freeze, BorrowRelation::Unknown),
            expected
        );
    }
}

#[test]
fn exclusive_parent_requires_a_proven_reborrow_for_either_child_access() {
    use Access::{Exclusive, Shared};
    use AliasResult::{Conflict, NoConflict, Unknown};
    for new in [Shared, Exclusive] {
        for overlap in [Some(true), None] {
            let check = |relation| Alias::check_borrow(new, Exclusive, overlap, false, relation);
            let incompatible = if overlap.is_some() { Conflict } else { Unknown };
            assert_eq!(check(BorrowRelation::Independent), incompatible);
            assert_eq!(check(BorrowRelation::Unknown), Unknown);
            assert_eq!(check(BorrowRelation::ValidReborrow), NoConflict);
        }
    }
}
