use safety_tags::spec;
use safety_tags::{
    PropertyKind,
    formula::Logic,
    intrinsic::Allocation,
    ir::{ContractExpr, Property, PropertyArg},
    spec::{
        Allocated, AllocatedArgs, AllocatedEvidence, CheckRequest, InBoundArgs, InBoundSliceArgs,
        IndexInBound, SliceSelection,
    },
};

struct Concrete;

impl safety_tags::strings::ByteLogic for Concrete {
    fn byte(&self, value: u8) -> i64 {
        value.into()
    }
    fn choose(&self, test: &bool, yes: &i64, no: &i64) -> i64 {
        if *test { *yes } else { *no }
    }
}

impl Logic for Concrete {
    type Int = i64;
    type Bool = bool;

    fn constant(&self, value: u64) -> Option<i64> {
        value.try_into().ok()
    }
    fn utf8_valid(&self, bytes: &[i64]) -> Option<Self::Bool> {
        Some(safety_tags::strings::valid_utf8(self, bytes))
    }
    fn zero(&self) -> i64 {
        0
    }
    fn truth(&self) -> bool {
        true
    }
    fn add(&self, a: &i64, b: &i64) -> i64 {
        a + b
    }
    fn sub(&self, a: &i64, b: &i64) -> i64 {
        a - b
    }
    fn mul(&self, a: &i64, b: &i64) -> i64 {
        a * b
    }
    fn equal(&self, a: &i64, b: &i64) -> bool {
        a == b
    }
    fn less(&self, a: &i64, b: &i64) -> bool {
        a < b
    }
    fn at_most(&self, a: &i64, b: &i64) -> bool {
        a <= b
    }
}

#[test]
fn declared_index_operands_bind_by_name() {
    let contract = Property::<u8, u8, u8>::new_atom(
        PropertyKind::IndexInBound,
        vec![
            PropertyArg::Expr(ContractExpr::Const(2)),
            PropertyArg::Expr(ContractExpr::Const(4)),
        ],
    );
    let request = CheckRequest::from_property(&contract).unwrap();
    let CheckRequest::IndexInBound(args) = &request else {
        panic!("expected IndexInBound request");
    };
    assert_eq!(args.index.expr(), Some(&ContractExpr::Const(2)));
    assert_eq!(args.len, &ContractExpr::Const(4));
    assert!(IndexInBound::check_range(&Concrete, &2, &3, &4, false));
    assert_eq!(check(request), Some(true));
}

#[test]
fn expanded_properties_preserve_alternatives_and_missing_evidence() {
    type Prop = Property<u8, u8, u8>;
    let index = |i| {
        Prop::new_atom(
            PropertyKind::IndexInBound,
            vec![
                PropertyArg::Expr(ContractExpr::Const(i)),
                PropertyArg::Expr(ContractExpr::Const(4)),
            ],
        )
    };
    let verify = |p: Prop| {
        let direct = p.check(|atom| {
            let CheckRequest::IndexInBound(args) = atom else {
                return None;
            };
            let ContractExpr::Const(i) = args.index.expr()? else {
                return None;
            };
            let ContractExpr::Const(n) = args.len else {
                return None;
            };
            Some(IndexInBound::check_index(
                (*i).try_into().ok()?,
                (*n).try_into().ok()?,
            ))
        });
        assert_eq!(direct, p.check_using(|| true, check));
        direct
    };
    assert_eq!(
        verify(Prop::new_simple(PropertyKind::Unreachable)),
        Some(false)
    );
    assert_eq!(verify(Prop::new_simple(PropertyKind::IndexInBound)), None);
    let unsupported = Prop::new_atom(
        PropertyKind::NonNull,
        vec![PropertyArg::Expr(ContractExpr::Const(42))],
    );
    assert_eq!(verify(Prop::new_or(vec![index(0), unsupported])), None);
    let both = Prop::new_and(vec![index(0), index(4)]);
    assert_eq!(verify(both.clone()), Some(false));
    assert_eq!(verify(Prop::new_or(vec![both, index(3)])), Some(true));
    assert_eq!(verify(Prop::new_and(vec![])), Some(true));
    assert_eq!(verify(Prop::new_or(vec![])), Some(false));

    let missing = Prop::new_simple(PropertyKind::Owning);
    assert_eq!(verify(Prop::new_or(vec![index(0), missing.clone()])), None);
    assert_eq!(verify(Prop::new_and(vec![index(4), missing])), None);
}

fn number(expr: &ContractExpr<u8, u8>) -> Option<i64> {
    let ContractExpr::Const(value) = expr else {
        return None;
    };
    (*value).try_into().ok()
}

fn extent(ty: u8, count: Option<&ContractExpr<u8, u8>>, default: u64) -> Option<i64> {
    let count = match count {
        Some(expr) => number(expr)?,
        None => default.try_into().ok()?,
    };
    count.checked_mul(ty.into())
}

fn range(
    p: &PropertyArg<u8, u8, u8>,
    ty: u8,
    n: Option<&ContractExpr<u8, u8>>,
    default: u64,
) -> Option<AllocatedEvidence<i64>> {
    Some(AllocatedEvidence {
        storage_accepted: true,
        base: 100,
        size: 16,
        address: number(p.expr()?)?,
        access_bytes: extent(ty, n, default)?,
    })
}

fn allocation(p: &PropertyArg<u8, u8, u8>) -> Option<Allocation> {
    let addr = u64::try_from(number(p.expr()?)?).ok()?;
    Some(match addr.checked_sub(100) {
        Some(offset_bytes) => Allocation::Region {
            size_bytes: 16,
            offset_bytes,
        },
        None => Allocation::Rejected,
    })
}

fn check(request: CheckRequest<'_, u8, u8, u8>) -> Option<bool> {
    let count = |e: &ContractExpr<u8, u8>| number(e)?.try_into().ok();
    let size = |t: &u8| Some(u64::from(*t));
    let index =
        |e: &ContractExpr<u8, u8>| Some(SliceSelection::Element(number(e)?.try_into().ok()?));
    match request {
        CheckRequest::IndexInBound(args) => spec::IndexInBound::check_bound(
            &args,
            |p| index(p.expr()?),
            |len| number(len)?.try_into().ok(),
        ),
        CheckRequest::Size(args) => spec::Size::check_bound(&args, size, count),
        CheckRequest::InBound(InBoundArgs::Pointer(args)) => {
            spec::InBound::check_bound_pointer(&args, false, |_| Some(1), allocation)
        }
        CheckRequest::InBound(InBoundArgs::TypedPointer(args)) => {
            spec::InBound::check_bound_typed_pointer(&args, false, size, count, allocation)
        }
        CheckRequest::InBound(InBoundArgs::Slice(args)) => {
            spec::InBound::check_bound_slice(&args, |s| (number(s)? == 100).then_some(4), index)
        }
        CheckRequest::Allocated(AllocatedArgs::Elements(args)) => {
            spec::Allocated::check_bound_elements(&args, size, count, allocation)
        }
        CheckRequest::Allocated(AllocatedArgs::Allocator(args)) => {
            spec::Allocated::check_bound_allocator(&args, size, count, |p, name| {
                if name == "Global" {
                    allocation(p)
                } else {
                    None
                }
            })
        }
        _ => None,
    }
}

#[test]
fn size_accepts_only_byte_counts() {
    for (arg, expected) in [
        (PropertyArg::Expr(ContractExpr::Const(4)), true),
        (PropertyArg::Expr(ContractExpr::Const(8)), false),
    ] {
        let property =
            Property::<u8, u8, u8>::new_atom(PropertyKind::Size, vec![PropertyArg::Ty(4), arg]);
        let request = CheckRequest::from_property(&property).unwrap();
        assert_eq!(check(request), Some(expected));
    }

    let mut wrong_form = Property::<u8, u8, u8>::new_atom(
        PropertyKind::Size,
        vec![
            PropertyArg::Ty(4),
            PropertyArg::Expr(ContractExpr::Const(4)),
        ],
    );
    let Property::Atom(atom) = &mut wrong_form else {
        unreachable!()
    };
    atom.declared_form = Some(1);
    assert!(CheckRequest::from_property(&wrong_form).is_none());
}

#[test]
fn inbound_index_access_recovers_the_declared_slice_form() {
    let index_access = ContractExpr::IndexAccess {
        slice: Box::new(ContractExpr::Const(100)),
        index: Box::new(ContractExpr::Const(3)),
    };
    let mut property = Property::<u8, u8, u8>::new_atom(
        PropertyKind::InBound,
        vec![PropertyArg::Expr(index_access)],
    );
    assert!(CheckRequest::from_property(&property).is_none());
    let Property::Atom(atom) = &mut property else {
        unreachable!()
    };
    atom.declared_form = Some(1);
    let request = CheckRequest::from_property(&property).unwrap();
    let CheckRequest::InBound(InBoundArgs::Slice(InBoundSliceArgs { slice, index, .. })) = &request
    else {
        panic!("expected the slice form");
    };
    assert_eq!(*slice, &ContractExpr::Const(100));
    assert_eq!(*index, &ContractExpr::Const(3));
    assert_eq!(check(request), Some(true));

    let pointer = Property::<u8, u8, u8>::new_atom(
        PropertyKind::InBound,
        vec![PropertyArg::Expr(ContractExpr::Const(100))],
    );
    assert_eq!(pointer.check(check), Some(true));
    let spec = safety_tags::spec::find_spec("InBound").unwrap();
    assert_eq!(spec.bind_args(&property).unwrap().form_index(), 1);
    assert_eq!(spec.bind_args(&pointer).unwrap().form_index(), 0);
    let typed = Property::<u8, u8, u8>::new_atom(
        PropertyKind::InBound,
        vec![
            PropertyArg::Expr(ContractExpr::Const(100)),
            PropertyArg::Ty(4),
            PropertyArg::Expr(ContractExpr::Const(5)),
        ],
    );
    assert_eq!(typed.check(check), Some(false));
}

#[test]
fn binding_records_the_selected_size_signature() {
    struct SourceScope;
    impl safety_tags::bind::Numbers<u8, u8> for SourceScope {
        fn place(&self, _: &syn::Expr) -> Option<ContractExpr<u8, u8>> {
            None
        }
        fn ty(&self, _: &syn::Ident) -> Option<u8> {
            Some(4)
        }
        fn limit(&self, _: &syn::Ident, _: &syn::Ident) -> Option<ContractExpr<u8, u8>> {
            None
        }
    }

    let spec = safety_tags::spec::find_spec("Size").unwrap();
    for source in ["Size(T, sized)", "Size(T, n)"] {
        let call: syn::ExprCall = syn::parse_str(source).unwrap();
        let exprs: Vec<_> = call.args.into_iter().collect();
        let property = safety_tags::bind::primitive::<u8, u8, u8>(
            spec,
            &exprs,
            &SourceScope,
            |_, _| true,
            |role, _| match role {
                safety_tags::ArgKind::Ty => Some(PropertyArg::Ty(4)),
                safety_tags::ArgKind::Expr => Some(PropertyArg::Expr(ContractExpr::Const(4))),
                _ => None,
            },
            |_, _| None,
        )
        .unwrap();
        let Property::Atom(atom) = property else {
            unreachable!()
        };
        assert_eq!(atom.declared_form, Some(0));
    }
}

#[test]
fn binding_records_the_lowered_inbound_signature() {
    struct SourceScope;
    impl safety_tags::bind::Numbers<u8, u8> for SourceScope {
        fn place(&self, _: &syn::Expr) -> Option<ContractExpr<u8, u8>> {
            None
        }
        fn ty(&self, _: &syn::Ident) -> Option<u8> {
            None
        }
        fn limit(&self, _: &syn::Ident, _: &syn::Ident) -> Option<ContractExpr<u8, u8>> {
            None
        }
    }

    let call: syn::ExprCall = syn::parse_str("InBound(slice, index)").unwrap();
    let exprs: Vec<_> = call.args.into_iter().collect();
    let property = safety_tags::bind::primitive::<u8, u8, u8>(
        safety_tags::spec::find_spec("InBound").unwrap(),
        &exprs,
        &SourceScope,
        |_, role| role != safety_tags::ArgKind::Ty,
        |_, _| None,
        |_, _| {
            Some(PropertyArg::Expr(ContractExpr::IndexAccess {
                slice: Box::new(ContractExpr::Const(100)),
                index: Box::new(ContractExpr::Const(3)),
            }))
        },
    )
    .unwrap();
    let Property::Atom(atom) = &property else {
        unreachable!()
    };
    assert_eq!(atom.declared_form, Some(1));
    assert!(matches!(
        CheckRequest::from_property(&property),
        Some(CheckRequest::InBound(InBoundArgs::Slice(_)))
    ));
}

fn property(count: u128) -> Property<u8, u8, u8> {
    Property::new_atom(
        PropertyKind::Allocated,
        vec![
            PropertyArg::Expr(ContractExpr::Const(100)),
            PropertyArg::Ty(4),
            PropertyArg::Expr(ContractExpr::Const(count)),
            PropertyArg::Ident("Global".into()),
        ],
    )
}

#[test]
fn external_host_checks_declared_allocation_operands() {
    for (count, expected) in [(4, true), (5, false)] {
        let contract = property(count);
        let request = CheckRequest::from_property(&contract).unwrap();
        let CheckRequest::Allocated(AllocatedArgs::Allocator(args)) = &request else {
            panic!("expected Allocated request");
        };
        assert_eq!(
            range(args.p, args.t, args.n, args.n_default)
                .unwrap()
                .check_symbolic(&Concrete),
            Some(expected)
        );
        assert_eq!(check(request), Some(expected));
    }
    let default_count = Property::<u8, u8, u8>::new_atom(
        PropertyKind::Allocated,
        vec![
            PropertyArg::Expr(ContractExpr::Const(100)),
            PropertyArg::Ty(4),
        ],
    );
    let args = Allocated::from_property(&default_count).unwrap();
    let AllocatedArgs::Elements(elements) = &args else {
        panic!("expected the elements form");
    };
    assert_eq!(elements.n_default, 1);
    assert_eq!(
        Allocated::check_bound_elements(
            &elements,
            |t| Some((*t).into()),
            |_| panic!("default count should bypass evaluation"),
            allocation
        ),
        Some(true)
    );
    assert_eq!(
        range(elements.p, elements.t, elements.n, elements.n_default)
            .unwrap()
            .check_symbolic(&Concrete),
        Some(true)
    );
}

#[test]
fn storage_conditions_guard_allocation_and_initialized_prefix() {
    use safety_tags::spec::{EvidenceBool, InitArgs, InitEvidence};

    struct Storage {
        live: EvidenceBool<bool>,
        maybe_uninit: bool,
        count: i64,
    }

    impl Storage {
        fn check(&self, p: &Property<u8, u8, u8>) -> Option<bool> {
            p.check_using(
                || true,
                |request| match request {
                    CheckRequest::Allocated(AllocatedArgs::Pointer(_)) => AllocatedEvidence {
                        storage_accepted: self.live,
                        base: 100,
                        size: 4,
                        address: 100,
                        access_bytes: self.count,
                    }
                    .check_symbolic(&Concrete),
                    CheckRequest::Init(InitArgs::Pointer(_)) => InitEvidence {
                        live: self.live,
                        maybe_uninit: self.maybe_uninit,
                        initialized: 4,
                        offset: 0,
                        count: self.count,
                    }
                    .check_symbolic(&Concrete),
                    _ => None,
                },
            )
        }
    }

    let pointer =
        |kind| Property::new_atom(kind, vec![PropertyArg::Expr(ContractExpr::Const(100))]);
    let allocated = pointer(PropertyKind::Allocated);
    let init = pointer(PropertyKind::Init);
    for live in [false, true] {
        for guard in [EvidenceBool::Known(live), EvidenceBool::Symbolic(live)] {
            for count in [4, 5] {
                let mut host = Storage {
                    live: guard,
                    maybe_uninit: false,
                    count,
                };
                let expected = Some(live && count <= 4);
                assert_eq!(host.check(&allocated), expected);
                assert_eq!(host.check(&init), expected);
                host.maybe_uninit = true;
                assert_eq!(host.check(&init), Some(count <= 4));
            }
        }
    }
}

#[test]
fn rust_index_predicates_match_symbolic_checks() {
    use safety_tags::spec::InBound;
    for len in 0..=6_i64 {
        let slice = &[(); 6][..len as usize];
        for start in 0..=7_i64 {
            let i = start as usize;
            let element = IndexInBound::check_index(i, slice.len());
            assert_eq!(element, slice.get(i).is_some());
            assert_eq!(element, InBound::check_index(&Concrete, &start, &len));
            for end in 0..=7_i64 {
                let j = end as usize;
                let selected = slice.get(i..j);
                let any = IndexInBound::check_half_open(i, j, slice.len());
                let nonempty = IndexInBound::check_nonempty_range(i, j, slice.len());
                assert_eq!(any, selected.is_some());
                assert_eq!(nonempty, selected.is_some_and(|s| !s.is_empty()));
                for (allow_empty, expected) in [(true, any), (false, nonempty)] {
                    assert_eq!(
                        IndexInBound::check_range(&Concrete, &start, &end, &len, allow_empty),
                        expected
                    );
                }
            }
        }
    }
    assert!(!IndexInBound::check_index(usize::MAX, usize::MAX));
    assert!(IndexInBound::check_half_open(
        usize::MAX,
        usize::MAX,
        usize::MAX
    ));
}

#[test]
fn allocation_query_preserves_identity_and_unknown_storage() {
    use safety_tags::intrinsic::Allocation;
    let lookup = |(id, offset_bytes)| match id {
        1 => Some(Allocation::Region {
            size_bytes: 16,
            offset_bytes,
        }),
        2 => Some(Allocation::Rejected),
        _ => None,
    };
    assert_eq!(Allocated::check_bytes((1, 16), 0, lookup), Some(true));
    assert_eq!(Allocated::check_bytes((2, 16), 0, lookup), Some(false));
    assert_eq!(Allocated::check_bytes((3, 16), 0, lookup), None);
    assert_eq!(
        Allocated::check_elements((1, 16), 0, u64::MAX, lookup),
        Some(true)
    );
    assert_eq!(
        Allocated::check_elements((1, 17), 0, 1, lookup),
        Some(false)
    );
    assert_eq!(
        Allocated::check_elements((1, 0), 2, 1 << 63, lookup),
        Some(false)
    );
    assert_eq!(
        Allocated::check_bytes((1, 1), u64::MAX, lookup),
        Some(false)
    );
    for offset in 0..=17 {
        for count in 0..=5 {
            let address = 100 + offset as i64;
            let bytes = 4 * count as i64;
            assert_eq!(
                Allocated::check_elements((1, offset), 4, count, lookup),
                Some(Allocated::check_subrange(
                    &Concrete, &100, &16, &address, &bytes
                )),
            );
        }
    }
}

#[test]
fn allocation_intervals_reject_negative_lengths_and_outside_empty_accesses() {
    let covered = |start, bytes| Allocated::check_subrange(&Concrete, &100, &16, &start, &bytes);
    assert!(!covered(99, 0));
    assert!(covered(100, 16));
    assert!(!covered(101, -1));
    assert!(covered(116, 0));
    assert!(!covered(117, 0));
    assert!(!Allocated::check_subrange(&Concrete, &100, &-1, &100, &0));
    assert!(Allocated::check_offset_range(u64::MAX, u64::MAX, 0));
    assert!(!Allocated::check_offset_range(u64::MAX, u64::MAX, 1));
}

#[test]
fn initialized_prefix_requires_both_length_and_coverage() {
    use safety_tags::spec::Init;
    for len in 0..=4_i64 {
        for count in -1..=5_i64 {
            for prefix in [None, Some(0), Some(2), Some(5)] {
                let expected = (0..=len.min(prefix.unwrap_or(0))).contains(&count);
                assert_eq!(
                    Init::check_established_prefix(&Concrete, &len, &count, prefix.as_ref()),
                    expected
                );
                if let Ok(n) = u64::try_from(count) {
                    assert_eq!(
                        Init::check_prefix_bounds(len as u64, n, prefix.unwrap_or(0) as u64),
                        expected
                    );
                }
            }
        }
    }
    assert!(Init::check_elements(4, 4, 0));
    assert!(!Init::check_elements(4, 2, 3));
    assert!(!Init::check_elements(u64::MAX, u64::MAX, 1));
}

#[test]
fn byte_regions_and_slice_indices_have_different_empty_range_rules() {
    use safety_tags::spec::NonOverlap;
    // [2, 2) is inside [1, 4).
    assert!(NonOverlap::check_bytes(1, 3, 2, 0));
    assert!(NonOverlap::indices_overlap(1, 4, 2, 2));
    assert!(NonOverlap::check_index_overlap(
        &Concrete,
        (&1, Some(&4)),
        (&2, Some(&2))
    ));
    assert!(!NonOverlap::check_index_overlap(
        &Concrete,
        (&1, Some(&4)),
        (&4, None)
    ));
    assert!(NonOverlap::check_index_overlap(
        &Concrete,
        (&1, None),
        (&4, None)
    ));
    assert!(!NonOverlap::check_bytes(u64::MAX, 1, u64::MAX, 1));
    assert!(NonOverlap::check_bytes(u64::MAX - 1, 1, u64::MAX, 1));

    for a in 0..=3_i64 {
        for b in 0..=3_i64 {
            for n in -1..=3_i64 {
                for m in -1..=3_i64 {
                    let separate = !(a..a + n).any(|byte| (b..b + m).contains(&byte));
                    assert_eq!(
                        NonOverlap::check_regions(&Concrete, &a, &n, &b, &m),
                        separate
                    );
                    if n >= 0 && m >= 0 {
                        assert_eq!(
                            NonOverlap::check_bytes(a as u64, n as u64, b as u64, m as u64),
                            separate
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn owning_signatures_accept_evidence_on_the_selected_form() {
    use safety_tags::{
        ownership::{Origin, Ownership, Storage},
        spec::{OwningArgs, OwningEvidence},
    };
    let pointer = PropertyArg::Expr(ContractExpr::Const(100));
    let ty = PropertyArg::Ty(4);
    let count = PropertyArg::Expr(ContractExpr::Const(2));
    for operands in [
        vec![pointer.clone()],
        vec![pointer.clone(), ty.clone()],
        vec![pointer, ty, count],
    ] {
        let property = Property::<u8, u8, u8>::new_atom(PropertyKind::Owning, operands);
        for dead in [true, false] {
            let result = property.check_using(
                || true,
                |request| {
                    let CheckRequest::Owning(args) = request else {
                        return None;
                    };
                    let evidence = OwningEvidence {
                        dead,
                        elements_own_pointees: true,
                        ownership: Ownership {
                            storage: Storage::Raw,
                            origin: Origin::Unresolved,
                            field_invariant: false,
                            declared_owner: false,
                            manually_drop: false,
                        },
                        competing_owner: false,
                    };
                    match args {
                        OwningArgs::Pointer(args) => {
                            spec::Owning::check_symbolic_pointer(&args, &Concrete, evidence)
                        }
                        OwningArgs::TypedPointer(args) => {
                            spec::Owning::check_symbolic_typed_pointer(&args, &Concrete, evidence)
                        }
                        OwningArgs::Elements(args) => {
                            spec::Owning::check_symbolic_elements(&args, &Concrete, evidence)
                        }
                    }
                },
            );
            assert_eq!(result, Some(!dead));
        }
    }
}

#[test]
fn string_signatures_match_rust_predicates() {
    use safety_tags::spec::{ValidCStringArgs, ValidStringArgs};

    for bytes in [&b""[..], b"x", b"x\0", b"\0x\0", b"\xff"] {
        let p = PropertyArg::Expr(ContractExpr::Const(100));
        let n = PropertyArg::Expr(ContractExpr::Const(bytes.len() as u128));
        let terms: Vec<_> = bytes.iter().copied().map(i64::from).collect();
        let length = |n: &ContractExpr<u8, u8>| number(n)?.try_into().ok();
        for (tag, operands) in [
            (PropertyKind::ValidString, vec![p.clone()]),
            (
                PropertyKind::ValidString,
                vec![p.clone(), PropertyArg::Ty(1), n.clone()],
            ),
            (PropertyKind::ValidCString, vec![p.clone(), n.clone()]),
            (
                PropertyKind::ValidCString,
                vec![p.clone(), n.clone(), PropertyArg::Bool("with_nul", false)],
            ),
        ] {
            let property = Property::<u8, u8, u8>::new_atom(tag, operands);
            let direct = property
                .check(|request| match request {
                    CheckRequest::ValidCString(args) => {
                        spec::ValidCString::check_bound(&args, bytes, |n| {
                            number(n)?.try_into().ok()
                        })
                    }
                    CheckRequest::ValidString(args) => {
                        spec::ValidString::check_bound(&args, bytes, |n| number(n)?.try_into().ok())
                    }
                    _ => None,
                })
                .unwrap();
            let symbolic = property.check_using(
                || true,
                |request| match request {
                    CheckRequest::ValidCString(ValidCStringArgs::Bytes(args)) => {
                        spec::ValidCString::check_symbolic_bytes(&args, &Concrete, &terms, length)
                    }
                    CheckRequest::ValidString(ValidStringArgs::Bytes(args)) => {
                        spec::ValidString::check_symbolic_bytes(&args, &Concrete, &terms, length)
                    }
                    CheckRequest::ValidString(ValidStringArgs::Iterator(args)) => {
                        spec::ValidString::check_symbolic_iterator(&args, &Concrete, &terms)
                    }
                    _ => None,
                },
            );
            assert_eq!(symbolic, Some(direct), "{tag:?} on {bytes:?}");
        }
    }
}

#[test]
fn bounded_string_checks_reject_incomplete_symbolic_reads() {
    use safety_tags::spec::{ValidCStringArgs, ValidStringArgs};
    let p = PropertyArg::Expr(ContractExpr::Const(100));
    let n = PropertyArg::Expr(ContractExpr::Const(3));
    for (tag, args) in [
        (PropertyKind::ValidCString, vec![p.clone(), n.clone()]),
        (PropertyKind::ValidString, vec![p, PropertyArg::Ty(1), n]),
    ] {
        let property = Property::<u8, u8, u8>::new_atom(tag, args);
        let check = |length| {
            property.check_using(
                || true,
                |request| match request {
                    CheckRequest::ValidCString(ValidCStringArgs::Bytes(a)) => {
                        spec::ValidCString::check_symbolic_bytes(&a, &Concrete, &[65, 0], |_| {
                            length
                        })
                    }
                    CheckRequest::ValidString(ValidStringArgs::Bytes(a)) => {
                        spec::ValidString::check_symbolic_bytes(&a, &Concrete, &[65, 0], |_| length)
                    }
                    _ => panic!("expected a bounded byte sequence"),
                },
            )
        };
        assert_eq!(check(Some(3)), None);
        assert_eq!(check(None), None);
    }
}

#[test]
fn declared_allocator_and_count_reach_the_memory_query() {
    let p = property(4);
    let AllocatedArgs::Allocator(args) = Allocated::from_property(&p).unwrap() else {
        panic!("missing allocator")
    };
    let size = |t: &u8| Some(u64::from(*t));
    assert_eq!(
        Allocated::check_bound_allocator(&args, size, |_| None, |_, _| panic!("unknown count")),
        None
    );
    assert_eq!(
        Allocated::check_bound_allocator(
            &args,
            size,
            |n| number(n)?.try_into().ok(),
            |p, name| {
                assert_eq!(name, "Global");
                assert_eq!(number(p.expr()?)?, 100);
                Some(Allocation::Rejected)
            }
        ),
        Some(false)
    );
}

#[test]
fn numeric_checks_respect_exclusive_ends_and_missing_operands() {
    use safety_tags::{
        ir::{NumericPredicate, RelOp},
        spec::ComparisonOperands,
    };
    let pred = NumericPredicate::new(ContractExpr::Const(4), RelOp::Lt, ContractExpr::Const(4));
    let p = Property::<u8, u8, u8>::new_atom(
        PropertyKind::ValidNum,
        vec![PropertyArg::Predicates(vec![pred.clone(), pred])],
    );
    let Some(CheckRequest::ValidNum(args)) = CheckRequest::from_property(&p) else {
        panic!("missing numeric comparison")
    };
    for exclusive_end in [false, true] {
        let resolve = |p: &NumericPredicate<u8, u8>| {
            Some(ComparisonOperands {
                lhs: number(&p.lhs)?,
                rhs: number(&p.rhs)?,
                exclusive_end,
            })
        };
        assert_eq!(
            spec::ValidNum::check_bound(&args, resolve),
            Some(exclusive_end)
        );
        let mut one = Some(ComparisonOperands {
            lhs: 4,
            rhs: 4,
            exclusive_end,
        });
        assert_eq!(spec::ValidNum::check_bound(&args, |_| one.take()), None);
    }
}

#[test]
fn initialized_elements_use_the_declared_type_count_and_prefix() {
    use safety_tags::{intrinsic::Initialized, spec::InitArgs};
    let contract = Property::<u8, u8, u8>::new_atom(
        PropertyKind::Init,
        vec![
            PropertyArg::Expr(ContractExpr::Const(100)),
            PropertyArg::Ty(4),
            PropertyArg::Expr(ContractExpr::Const(2)),
        ],
    );
    let Some(CheckRequest::Init(InitArgs::Elements(args))) = CheckRequest::from_property(&contract)
    else {
        panic!("missing Init elements")
    };
    let check = |live, maybe_uninit, initialized| {
        spec::Init::check_bound_elements(
            &args,
            |n| number(n)?.try_into().ok(),
            |p, t| {
                assert_eq!(p.expr(), Some(&ContractExpr::Const(100)));
                assert_eq!(*t, 4);
                Some(Initialized {
                    live,
                    maybe_uninit,
                    initialized,
                    offset: 1,
                })
            },
        )
    };
    assert_eq!(check(true, false, 3), Some(true));
    assert_eq!(check(false, false, 3), Some(false));
    assert_eq!(check(false, true, 3), Some(true));
    assert_eq!(check(false, true, 2), Some(false));
    assert_eq!(
        spec::Init::check_bound_elements(&args, |_| None, |_, _| panic!("unknown count")),
        None
    );
}

#[test]
fn writable_resolves_the_requested_byte_range() {
    let p = PropertyArg::Expr(ContractExpr::Const(16));
    let n = |count| PropertyArg::Expr(ContractExpr::Const(count));
    let check = |args, expected_ty, expected_bytes| {
        let write = Property::<u8, (), ()>::new_atom(PropertyKind::Writable, args);
        let Some(args) = spec::Writable::from_property(&write) else {
            panic!("expected Writable request");
        };
        spec::Writable::check_bound(
            &args,
            |_, ty| {
                assert_eq!(ty.copied(), expected_ty);
                Some(ty.copied().unwrap_or(1).into())
            },
            |expr| match expr {
                ContractExpr::Const(n) => (*n).try_into().ok(),
                _ => None,
            },
            |ptr, bytes| {
                assert_eq!(ptr, &p);
                assert_eq!(Some(bytes), expected_bytes);
                Some((false, [Some(false)]))
            },
        )
    };
    for (args, ty, bytes) in [
        (vec![p.clone()], None, 1),
        (vec![p.clone(), n(3)], None, 3),
        (vec![p.clone(), PropertyArg::Ty(4)], Some(4), 4),
        (vec![p.clone(), PropertyArg::Ty(4), n(3)], Some(4), 12),
    ] {
        assert_eq!(check(args, ty, Some(bytes)), Some(false));
    }
    for (ty, count, expected) in [
        (4, n(0), Some(true)),
        (0, n(3), Some(true)),
        (4, n(u64::MAX.into()), None),
        (4, PropertyArg::Expr(ContractExpr::Unknown), None),
    ] {
        let args = vec![p.clone(), PropertyArg::Ty(ty), count];
        assert_eq!(check(args, Some(ty), None), expected);
    }
}

#[test]
fn simd_reductions_require_zero_or_all_ones_in_each_lane() {
    use safety_tags::spec::ValidSimdMask;
    for method in ["simd_reduce_all", "simd_reduce_any"] {
        let path = format!("core::intrinsics::simd::{method}");
        let entries = safety_tags::json::requirements(&path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tag, "ValidSimdMask");
        assert_eq!(entries[0].args, ["Arg_0"]);
    }
    assert!(ValidSimdMask::check(&[0i8, -1]));
    assert!(ValidSimdMask::check(&[u32::MAX, 0]));
    assert!(!ValidSimdMask::check(&[0u8, 1, 255]));
    assert!(!ValidSimdMask::check(&[-2i32, -1]));
    assert_eq!(
        ValidSimdMask::check_lanes(&[0, -1], &0, &-1, i32::eq),
        Some(true)
    );
    assert_eq!(
        ValidSimdMask::check_lanes(&[0, 1], &0, &255, i32::eq),
        Some(false)
    );
    assert_eq!(ValidSimdMask::check_lanes(&[], &0, &255, i32::eq), None);
}
