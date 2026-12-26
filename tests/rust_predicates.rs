use safety_tags::{
    PropertyKind,
    ir::{ContractExpr, NumericPredicate, Property, PropertyArg, RelOp},
    spec::{
        Align, CheckRequest, ComparisonOperands, InBound, IndexRange, IndicesDisjoint,
        IndicesInBound, NoPaddingEvidence, NonNull, Null, Size, SliceOffset, SliceSelection,
        SliceShape, Unwrap, ValidNum,
    },
};

type Prop = Property<u8, u8, u8>;
type Arg = PropertyArg<u8, u8, u8>;

fn n(value: u128) -> Arg {
    Arg::Expr(ContractExpr::Const(value))
}

#[test]
fn address_and_layout_checks_preserve_unknowns() {
    assert_eq!(Align::check(8, 0), None);
    assert_eq!(Align::check(9, 4), Some(false));
    assert_eq!(Align::check(8, 4), Some(true));
    assert!(NonNull::check(u64::MAX) && Null::check(0));
    assert!(Size::check_bytes(0, 0));
    assert!(Unwrap::check(-1, -1));
    let layout = Prop::new_atom(PropertyKind::NoPadding, vec![Arg::Ty(4)]);
    let check = |evidence| {
        let mut value = Some(evidence);
        layout.check(|request| match request {
            CheckRequest::NoPadding(args) => args.check_evidence(value.take()?),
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
                CheckRequest::ValidCString(args) => args.check_bytes(bytes, length),
                CheckRequest::ValidString(args) => args.check_bytes(bytes, length),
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
            args.check(|_| pairs.next())
        })
    };
    assert_eq!(check(false, 2), Some(false));
    assert_eq!(check(true, 2), Some(true));
    assert_eq!(check(false, 1), None);
}
