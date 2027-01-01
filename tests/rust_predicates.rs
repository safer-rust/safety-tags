use safety_tags::spec;
use safety_tags::{
    PropertyKind,
    ir::{ContractExpr, NumericPredicate, Property, PropertyArg, RelOp},
    spec::{
        Align, CheckRequest, ComparisonOperands, InBound, IndexRange, IndicesDisjoint,
        IndicesInBound, NoPaddingEvidence, NonNull, NonZST, Null, Size, SliceOffset,
        SliceSelection, SliceShape, Unwrap, ValidNum, ZST,
    },
};

type Prop = Property<u8, u8, u8>;
type Arg = PropertyArg<u8, u8, u8>;

fn n(value: u128) -> Arg {
    Arg::Expr(ContractExpr::Const(value))
}

#[test]
fn alignment_uses_the_requested_type_independently_of_the_pointee() {
    #[repr(align(8))]
    struct Aligned([u8; 8]);

    let mut storage = Aligned([0; 8]);
    let p = storage.0.as_mut_ptr();
    assert!(Align::check::<Aligned>(p));
    let next = p.wrapping_add(1).cast_const();
    assert!(Align::check::<u8>(next));
    assert!(!Align::check::<Aligned>(next));
    assert!(Align::check::<Aligned>(std::ptr::null::<u8>()));
}

#[test]
fn null_checks_only_inspect_the_data_pointer() {
    let null = std::ptr::null::<u8>();
    let p = std::ptr::dangling_mut::<u8>();
    assert!(Null::check(null) && !NonNull::check(null));
    assert!(!Null::check(p) && NonNull::check(p));
    let slice = std::ptr::slice_from_raw_parts(null, 5);
    assert!(Null::check(slice) && !NonNull::check(slice));
}

#[test]
fn type_size_matches_the_exact_byte_count() {
    assert!(Size::check::<[u16; 3]>(6));
    assert!(!Size::check::<[u16; 3]>(1));
    assert!(ZST::check::<()>());
    assert!(ZST::check::<[u32; 0]>());
    assert!(!ZST::check::<u8>());
    assert!(NonZST::check::<u32>());
    assert!(!NonZST::check::<()>());
    assert!(!NonZST::check::<[u8; 0]>());
}

#[test]
fn address_and_layout_checks_preserve_unknowns() {
    assert_eq!(Align::check_address(8, 0), None);
    assert_eq!(Align::check_address(9, 4), Some(false));
    assert_eq!(Align::check_address(8, 4), Some(true));
    assert!(NonNull::check_address(u64::MAX) && Null::check_address(0));
    assert!(Size::check_bytes(0, 0));
    assert!(Unwrap::check(-1, -1));
    let layout = Prop::new_atom(PropertyKind::NoPadding, vec![Arg::Ty(4)]);
    let check = |evidence| {
        let mut value = Some(evidence);
        layout.check(|request| match request {
            CheckRequest::NoPadding(args) => spec::NoPadding::check_bound(&args, value.take()?),
            _ => None,
        })
    };
    assert_eq!(check(NoPaddingEvidence::Scalar), Some(true));
    assert_eq!(
        check(NoPaddingEvidence::Array {
            len: None,
            element: None
        }),
        None
    );
}

#[test]
fn bounds_and_offsets_keep_direction_and_metadata() {
    assert!(InBound::check_offset(8, 8, 8, true));
    assert!(!InBound::check_offset(8, 8, 8, false));
    assert!(!InBound::check_offset(8, 9, 1, true));
    let rest = SliceSelection::Range {
        start: 4,
        end: None,
    };
    assert!(IndicesInBound::check(
        &[SliceSelection::Element(3), rest.clone()],
        4
    ));
    assert!(!IndicesInBound::check(
        &[rest, SliceSelection::Element(4)],
        4
    ));
    let suffix = IndexRange {
        start: 3,
        end: None,
    };
    assert!(IndicesDisjoint::check(
        &IndexRange {
            start: 0,
            end: Some(3)
        },
        &suffix
    ));
    assert!(!IndicesDisjoint::check(&suffix, &suffix));
    assert!(SliceOffset::check(42, 42, u64::MAX, 0, SliceShape::Thin));
    assert!(!SliceOffset::check(0, u64::MAX, 1, 1, SliceShape::Thin));
    assert!(!SliceOffset::check(
        42,
        42,
        0,
        1,
        SliceShape::Slice {
            actual: 2,
            expected: 3
        }
    ));
}

#[test]
fn string_requests_use_declared_length_and_nul_mode() {
    let check = |kind, args, bytes: &[u8]| {
        Prop::new_atom(kind, args).check(|request| {
            let length = |expr: &ContractExpr<u8, u8>| match expr {
                ContractExpr::Const(n) => (*n).try_into().ok(),
                _ => None,
            };
            match request {
                CheckRequest::ValidCString(args) => {
                    spec::ValidCString::check_bound(&args, bytes, length)
                }
                CheckRequest::ValidString(args) => {
                    spec::ValidString::check_bound(&args, bytes, length)
                }
                _ => None,
            }
        })
    };
    use PropertyKind::{ValidCString, ValidString};
    assert_eq!(check(ValidCString, vec![n(1), n(2)], b"x\0"), Some(true));
    assert_eq!(check(ValidCString, vec![n(1), n(2)], b"xy"), Some(false));
    assert_eq!(
        check(
            ValidCString,
            vec![n(1), n(2), Arg::Bool("with_nul", false)],
            b"xy"
        ),
        Some(true)
    );
    assert_eq!(check(ValidCString, vec![n(1), n(3)], b"x\0"), None);
    assert_eq!(check(ValidString, vec![n(1)], &[0xff]), Some(false));
    assert_eq!(
        check(ValidString, vec![n(1), Arg::Ty(1), n(3)], b"xy"),
        None
    );
}

#[test]
fn numeric_requests_keep_comparisons_and_missing_operands() {
    assert!(ValidNum::check(RelOp::Lt, u8::MAX.wrapping_add(1), 1));
    let pred = NumericPredicate::new(ContractExpr::Const(4), RelOp::Lt, ContractExpr::Const(4));
    let p = Prop::new_atom(
        PropertyKind::ValidNum,
        vec![Arg::Predicates(vec![pred.clone(), pred])],
    );
    let check = |exclusive_end, count| {
        p.check(|request| {
            let CheckRequest::ValidNum(args) = request else {
                return None;
            };
            let mut pairs = (0..count).map(|_| ComparisonOperands {
                lhs: 4,
                rhs: 4,
                exclusive_end,
            });
            spec::ValidNum::check_bound(&args, |_| pairs.next())
        })
    };
    assert_eq!(check(false, 2), Some(false));
    assert_eq!(check(true, 2), Some(true));
    assert_eq!(check(false, 1), None);
}

#[test]
fn partial_checks_preserve_unknown_state() {
    use safety_tags::spec::Contains;
    let check = |kind, args, known| {
        Prop::new_atom(kind, args).check(|request| match request {
            CheckRequest::Opened(a) => spec::Opened::check_bound(&a, |_| (false, known)),
            CheckRequest::Pinned(a) => spec::Pinned::check_bound(&a, |_| (false, known)),
            CheckRequest::NonVolatile(a) => spec::NonVolatile::check_bound(&a, |_| known),
            _ => panic!("unexpected form"),
        })
    };
    for state in [None, Some(true), Some(false)] {
        assert_eq!(check(PropertyKind::Opened, vec![n(3)], state), state);
        assert_eq!(
            check(PropertyKind::Pinned, vec![n(1), Arg::Region(0)], state),
            state
        );
        for args in [
            vec![n(1)],
            vec![n(1), Arg::Ty(4)],
            vec![n(1), Arg::Ty(4), n(2)],
        ] {
            assert_eq!(
                check(PropertyKind::NonVolatile, args, state),
                state.map(|v| !v)
            );
        }
    }
    for (kind, expected) in [
        (PropertyKind::AtomicUpdate, None),
        (PropertyKind::NoInternalMut, Some(false)),
    ] {
        let prop = Prop::new_atom(kind, vec![Arg::Ty(1)]);
        assert_eq!(
            prop.check(|request| match request {
                CheckRequest::AtomicUpdate(a) =>
                    spec::AtomicUpdate::check_bound(&a, Contains::Maybe, true, false),
                CheckRequest::NoInternalMut(a) =>
                    Some(spec::NoInternalMut::check_bound(&a, false, true)),
                _ => panic!("unexpected form"),
            }),
            expected
        );
    }
}

#[test]
fn structural_checks_resolve_the_declared_type_and_exclusions() {
    use safety_tags::spec::Contains;
    let check = |kind, args| {
        Prop::new_atom(kind, args).check(|request| match request {
            CheckRequest::ContainNoType(a) => spec::ContainNoType::check_bound(&a, |t, names| {
                assert_eq!((*t, names), (7, &["Rc", "Cell"][..]));
                Contains::Yes
            }),
            CheckRequest::NoRawPtr(a) => spec::NoRawPtr::check_bound(&a, |t| {
                assert_eq!(*t, 7);
                Contains::No
            }),
            CheckRequest::RefSend(a) => spec::RefSend::check_bound(&a, |t| {
                assert_eq!(*t, 7);
                Contains::Maybe
            }),
            _ => panic!("unexpected form"),
        })
    };
    assert_eq!(
        check(
            PropertyKind::ContainNoType,
            vec![
                Arg::Ty(7),
                Arg::Ident("Rc".into()),
                Arg::Ident("Cell".into())
            ]
        ),
        Some(false)
    );
    assert_eq!(check(PropertyKind::NoRawPtr, vec![Arg::Ty(7)]), Some(true));
    assert_eq!(check(PropertyKind::RefSend, vec![Arg::Ty(7)]), None);
}

#[test]
fn bound_scalar_checks_receive_the_declared_operands() {
    let address = |p: &Arg| match p.expr()? {
        ContractExpr::Const(v) => u64::try_from(*v).ok(),
        _ => None,
    };
    for (kind, args, expected) in [
        (PropertyKind::Align, vec![n(6), Arg::Ty(4)], false),
        (PropertyKind::Null, vec![n(0)], true),
        (PropertyKind::NonNull, vec![n(0)], false),
        (
            PropertyKind::Unwrap,
            vec![n(5), Arg::Ident("Custom".into())],
            true,
        ),
        (PropertyKind::Unreachable, vec![], false),
    ] {
        let property = Prop::new_atom(kind, args);
        let verdict = match CheckRequest::from_property(&property).unwrap() {
            CheckRequest::Align(a) => spec::Align::check_bound(&a, address, |t| Some((*t).into())),
            CheckRequest::Null(a) => spec::Null::check_bound(&a, address),
            CheckRequest::NonNull(a) => spec::NonNull::check_bound(&a, address),
            CheckRequest::Unwrap(a) => spec::Unwrap::check_bound(
                &a,
                |p| address(p).map(i128::from),
                |name| (name == "Custom").then_some(5),
            ),
            CheckRequest::Unreachable(a) => Some(spec::Unreachable::check_bound(&a)),
            _ => panic!("unexpected form"),
        };
        assert_eq!(verdict, Some(expected));
    }
}

#[test]
fn bound_memory_checks_distinguish_storage_lifetime_and_coverage() {
    use safety_tags::{
        intrinsic::{Allocation, Initialized},
        spec::{AliveArgs, AllocatedArgs, InitArgs},
    };
    let check = |kind, args| {
        Prop::new_atom(kind, args).check(|request| match request {
            CheckRequest::Alive(AliveArgs::Storage(a)) => {
                spec::Alive::check_bound_storage(&a, |_| (false, Some(true)))
            }
            CheckRequest::Alive(AliveArgs::Lifetime(a)) if a.n.is_some() => {
                spec::Alive::check_bound_lifetime(&a, |_| (true, Some(false)), |_, _| None)
            }
            CheckRequest::Alive(AliveArgs::Lifetime(a)) => {
                spec::Alive::check_bound_lifetime(&a, |_| (false, Some(true)), |_, _| None)
            }
            CheckRequest::Allocated(AllocatedArgs::Pointer(a)) => {
                spec::Allocated::check_bound_pointer(
                    &a,
                    |_| Some(4),
                    |_| {
                        Some(Allocation::Region {
                            size_bytes: 8,
                            offset_bytes: 4,
                        })
                    },
                )
            }
            CheckRequest::Init(InitArgs::Pointer(a)) => spec::Init::check_bound_pointer(&a, |_| {
                Some((
                    Initialized {
                        live: true,
                        maybe_uninit: false,
                        initialized: 7,
                        offset: 4,
                    },
                    4,
                ))
            }),
            CheckRequest::SliceOffset(a) => spec::SliceOffset::check_bound(&a, |_| None),
            _ => panic!("unexpected form"),
        })
    };
    assert_eq!(check(PropertyKind::Alive, vec![n(100)]), Some(true));
    for count in [0, 1] {
        assert_eq!(
            check(PropertyKind::Alive, vec![n(100), Arg::Region(1), n(count)]),
            Some(count == 0)
        );
    }
    assert_eq!(
        check(PropertyKind::Alive, vec![n(100), Arg::Region(1)]),
        None
    );
    assert_eq!(check(PropertyKind::Allocated, vec![n(100)]), Some(true));
    assert_eq!(check(PropertyKind::Init, vec![n(100)]), Some(false));
    assert_eq!(
        check(PropertyKind::SliceOffset, vec![n(104), n(100), n(1)]),
        None
    );
}

#[test]
fn bound_overlap_checks_use_the_selected_extent() {
    use safety_tags::spec::{NonOverlapArgs, NonOverlapIndicesEvidence};
    let address = |p: &Arg| match p.expr()? {
        ContractExpr::Const(n) => u64::try_from(*n).ok(),
        _ => None,
    };
    let size = |t: &u8| Some(u64::from(*t));
    let ranges = || {
        vec![
            IndexRange {
                start: 0,
                end: Some(2),
            },
            IndexRange {
                start: 2,
                end: None,
            },
        ]
    };
    let check = |kind, args| {
        Prop::new_atom(kind, args).check(|request| match request {
            CheckRequest::NonOverlap(NonOverlapArgs::Pointers(a)) => {
                spec::NonOverlap::check_bound_pointers(&a, |p| Some((address(p)?, 1)))
            }
            CheckRequest::NonOverlap(NonOverlapArgs::TypedPointers(a)) => {
                spec::NonOverlap::check_bound_typed_pointers(&a, address, size)
            }
            CheckRequest::NonOverlap(NonOverlapArgs::Elements(a)) => {
                spec::NonOverlap::check_bound_elements(&a, address, size, |e| match e {
                    ContractExpr::Const(n) => u64::try_from(*n).ok(),
                    _ => None,
                })
            }
            CheckRequest::NonOverlap(NonOverlapArgs::Indices(a)) => {
                spec::NonOverlap::check_bound_indices(&a, |_| {
                    Some(NonOverlapIndicesEvidence::Indices(ranges()))
                })
            }
            CheckRequest::IndicesDisjoint(a) => spec::IndicesDisjoint::check_bound(&a, |p| {
                ranges().into_iter().nth(address(p)? as usize)
            }),
            CheckRequest::IndicesInBound(a) => spec::IndicesInBound::check_bound(
                &a,
                |_| Some(vec![SliceSelection::Element(2)]),
                |_| Some(2),
            ),
            _ => panic!("unexpected form"),
        })
    };
    assert_eq!(check(PropertyKind::NonOverlap, vec![n(0)]), Some(true));
    assert_eq!(
        check(PropertyKind::IndicesDisjoint, vec![n(0), n(1)]),
        Some(true)
    );
    assert_eq!(
        check(PropertyKind::IndicesInBound, vec![n(0), n(2)]),
        Some(false)
    );
    assert_eq!(
        check(PropertyKind::NonOverlap, vec![n(4), n(8)]),
        Some(true)
    );
    assert_eq!(
        check(PropertyKind::NonOverlap, vec![n(4), n(8), Arg::Ty(4)]),
        Some(true)
    );
    assert_eq!(
        check(PropertyKind::NonOverlap, vec![n(4), n(8), Arg::Ty(4), n(2)]),
        Some(false)
    );
}
