use safety_tags::{
    ContractKind, PropertyKind as K,
    bind::{self, Numbers},
    expand::{Registry, subsumption_closure},
    invariants::must_not_overlap,
    ir::{self, ContractExpr as E, ContractPlace, ContractProjection, PropertyArg as A},
    json::{self, JsonProperty},
    loops::{self, LoopAnnotationKind, Predicate},
    spec,
};
use syn::{Expr, parse_quote};

type Prop = ir::Property<&'static str, (), ()>;

#[test]
fn selected_signature_does_not_change_property_identity() {
    use std::hash::{Hash, Hasher};

    let property = Prop::new_atom(K::Size, vec![A::Ty("u32"), A::Expr(E::Const(4))]);
    let mut selected = property.clone();
    let ir::Property::Atom(atom) = &mut selected else {
        unreachable!()
    };
    atom.declared_form = Some(1);
    assert_eq!(property, selected);

    let hash = |value: &Prop| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    };
    assert_eq!(hash(&property), hash(&selected));
}

#[test]
fn send_keeps_no_raw_ptr_without_a_tamed_field() {
    let entries = json::trait_ensures("core::marker::Send");
    let entry = entries.iter().find(|e| e.any.is_some()).unwrap();
    let p: Prop = entry.trait_property("RcHolder", |_| None).unwrap();
    assert_eq!(p.disjuncts().len(), 1);
    assert_eq!(p.disjuncts()[0].kind(), Some(K::NoRawPtr));
}

#[test]
fn allocator_only_requires_storage_for_nonempty_successes() {
    let path = "core::alloc::Allocator::allocate";
    assert!(json::requirements(path).unwrap().is_empty());
    let method = json::get_std_trait_method(path).unwrap();
    let mut properties = Vec::new();
    for entry in &method.ensures {
        properties.extend(
            entry
                .bind(|leaf| {
                    let args = leaf.parse_args(None).unwrap();
                    assert!(
                        args.contains(&parse_quote!(return.unwrap_if_ok()))
                            || leaf.tag == "ValidNum"
                    );
                    Ok(vec![Prop::new_simple(
                        spec::find_spec(&leaf.tag).unwrap().kind,
                    )])
                })
                .unwrap(),
        );
    }
    assert_eq!(properties[0].kind(), Some(K::NonNull));
    assert_eq!(
        method.ensures[1].args,
        ["return.unwrap_if_ok().addr() % layout.align() == 0"]
    );
    assert_eq!(
        method.ensures[2].args,
        ["return.unwrap_if_ok().len() >= layout.size()"]
    );
    let [empty, storage] = properties[3].disjuncts() else {
        panic!("expected two alternatives")
    };
    assert_eq!(empty.kind(), Some(K::ValidNum));
    let json::AnyItem::Single(zero) = &method.ensures[3].any.as_ref().unwrap()[0] else {
        unreachable!()
    };
    assert_eq!(zero.args, ["return.unwrap_if_ok().len() == 0"]);
    for kind in [K::Allocated, K::InBound, K::Owning] {
        assert!(storage.contains_kind(kind));
    }
}

#[test]
fn unavailable_leaf_removes_its_whole_alternative_but_errors_propagate() {
    let entry: JsonProperty =
        serde_json::from_str(r#"{"any":[[{"tag":"NonNull"},{"tag":"Owning"}],{"tag":"Align"}]}"#)
            .unwrap();
    let bind = |missing: Result<Vec<Prop>, String>| {
        entry.bind(|leaf| match leaf.tag.as_str() {
            "Owning" => missing.clone(),
            tag => Ok(vec![Prop::new_simple(spec::find_spec(tag).unwrap().kind)]),
        })
    };
    let result = bind(Ok(vec![])).unwrap();
    assert_eq!(result[0].disjuncts().len(), 1);
    assert_eq!(result[0].disjuncts()[0].kind(), Some(K::Align));
    assert_eq!(bind(Err("invalid".into())).unwrap_err(), "invalid");
}

#[test]
fn compound_substitutes_nested_operands_and_checks_arity() {
    let mut registry = Registry::builtins().clone();
    registry
        .register("Pair(p: Ptr, n: Expr) { NonNull(p) && ValidNum(n + 1 <= 8) }")
        .unwrap();
    let pair = registry.checked("Pair").unwrap().unwrap();
    let bind = |tag: &str, args: &[Expr]| {
        let expected: Expr = match tag {
            "NonNull" => parse_quote!(buf),
            "ValidNum" => parse_quote!(len + 1 <= 8),
            _ => panic!("{tag}"),
        };
        assert_eq!(args, &[expected]);
        vec![Prop::new_simple(spec::find_spec(tag).unwrap().kind)]
    };
    let display = |_: &str, expr: &Expr| safety_tags::compound::render_expr_src(expr);
    assert!(pair.expand(&[], bind, |_| unreachable!(), display).is_err());
    let result = pair
        .expand(
            &[parse_quote!(buf), parse_quote!(len)],
            bind,
            |msg| panic!("{msg}"),
            display,
        )
        .unwrap();
    assert_eq!(result.len(), 2);

    registry
        .register(
            "Span(n: Expr, extra: Expr = 1, width: Expr = 4) -> bool {
                let count = n + extra;
                let bytes = count * width;
                bytes <= 32
            }",
        )
        .unwrap();
    let span = registry.checked("Span").unwrap().unwrap();
    for (args, expected) in [
        (vec![parse_quote!(len)], parse_quote!(((len + 1) * 4) <= 32)),
        (
            vec![parse_quote!(len), parse_quote!(0)],
            parse_quote!(((len + 0) * 4) <= 32),
        ),
        (
            vec![parse_quote!(len), parse_quote!(2), parse_quote!(8)],
            parse_quote!(((len + 2) * 8) <= 32),
        ),
    ] {
        let result = span
            .expand(
                &args,
                |tag, operands| {
                    assert_eq!(tag, "ValidNum");
                    assert_eq!(operands, std::slice::from_ref(&expected));
                    vec![Prop::new_simple(K::ValidNum)]
                },
                |_| unreachable!(),
                display,
            )
            .unwrap();
        assert_eq!(result.len(), 1);
    }
}

#[test]
fn registry_detects_cycles_across_declarations() {
    let mut registry = Registry::builtins().clone();
    registry.register("A(p: Ptr) { B(p) }").unwrap();
    registry.register("B(p: Ptr) { A(p) }").unwrap();
    assert!(registry.checked("A").is_err());
    assert!(Registry::builtins().lookup("A").is_none());
}

#[test]
fn init_implies_typed_in_one_direction() {
    let args = vec![
        A::Expr(E::Place(ContractPlace::arg(0))),
        A::Ty("u8"),
        A::Expr(E::Const(1)),
    ];
    let Prop::Atom(atom) = Prop::new_atom(K::Init, args.clone()) else {
        unreachable!()
    };
    let weaker = subsumption_closure(&atom);
    assert_eq!(weaker.len(), 1);
    assert_eq!(weaker[0].kind, K::Typed);
    assert_eq!(weaker[0].args, args);
    let mut range = atom.clone();
    for count in [E::Const(0), E::Const(4), E::Place(ContractPlace::arg(1))] {
        range.args[2] = A::Expr(count);
        assert_eq!(subsumption_closure(&range)[0].args, range.args);
    }
    range.args.pop();
    assert_eq!(subsumption_closure(&range)[0].args, args);
    assert!(subsumption_closure(&weaker[0]).is_empty());
}

#[test]
fn removing_a_hazard_premise_cannot_create_an_unconditional_guarantee() {
    let mut hazard = Prop::new_simple(K::NonNull);
    hazard.set_contract_kind(ContractKind::Hazard);
    let clause = ir::ContractClause {
        site: ir::Declaration {
            span: None::<()>,
            premise: vec![hazard],
        },
        properties: vec![Prop::new_simple(K::Owning)],
    };
    assert!(ir::finish_ensures(vec![clause]).is_empty());
}

#[test]
fn return_guard_keeps_the_conclusion_grouped() {
    let mut props = vec![Prop::new_simple(K::Owning), Prop::new_simple(K::NonNull)];
    ir::guard_return(false, &mut props);
    assert_eq!(props.len(), 1);
    let alternatives = props[0].disjuncts();
    assert_eq!(alternatives.len(), 2);
    assert_eq!(alternatives[1].conjuncts().len(), 2);
}

struct Scope;
impl Numbers<&'static str, ()> for Scope {
    fn place(&self, expr: &Expr) -> Option<E<&'static str, ()>> {
        bind::parse_named_place(expr).map(E::Place)
    }
    fn ty(&self, id: &syn::Ident) -> Option<&'static str> {
        (id == "T").then_some("explicit")
    }
    fn limit(&self, _: &syn::Ident, _: &syn::Ident) -> Option<E<&'static str, ()>> {
        None
    }
}

#[test]
fn in_bound_combines_only_slice_operands() {
    use spec::ArgKind::{Target, Ty};
    let resolve = |arg: Expr| -> Prop {
        bind::primitive(
            spec::find_spec("InBound").unwrap(),
            &[parse_quote!(Arg_0), arg],
            &Scope,
            |expr, role| matches!(expr, Expr::Path(p) if p.path.is_ident("T")) == (role == Ty),
            |role, expr| match role {
                Target => Scope.place(expr).map(A::Expr),
                Ty => Some(A::Ty("T")),
                _ => unreachable!(),
            },
            |slice, index| {
                Some(A::Expr(E::IndexAccess {
                    slice: Box::new(Scope.place(slice)?),
                    index: Box::new(Scope.place(index)?),
                }))
            },
        )
        .unwrap()
    };
    let base = E::Place(ContractPlace::arg(0));
    assert_eq!(
        resolve(parse_quote!(T)).args(),
        &[A::Expr(base.clone()), A::Ty("T")]
    );
    assert_eq!(
        resolve(parse_quote!(Arg_1)).args(),
        &[A::Expr(E::IndexAccess {
            slice: Box::new(base),
            index: Box::new(E::Place(ContractPlace::arg(1))),
        })]
    );
}

#[test]
fn subslice_transmute_unwraps_one_element_layer() {
    use spec::SubsliceTransmute;
    let element = |expr: &Expr| {
        SubsliceTransmute::element_type(
            expr,
            |e| match e {
                Expr::Path(p) if p.path.is_ident("T") => Some("T"),
                Expr::Path(p) if p.path.is_ident("Slice") => Some("[T]"),
                _ => None,
            },
            |ty| (ty == "[T]").then_some("T"),
        )
    };
    assert_eq!(element(&parse_quote!([T])), Some("T"));
    assert_eq!(element(&parse_quote!(Slice)), Some("T"));
    assert_eq!(element(&parse_quote!([Slice])), Some("[T]"));
    assert_eq!(element(&parse_quote!(T)), Some("T"));
    assert_eq!(element(&parse_quote!(Unknown)), None);
}

#[test]
fn valid_num_preserves_boolean_groups_and_rejects_missing_terms() {
    use bind::Signature;
    let bind = |terms: &[Expr]| Scope.call("ValidNum", terms);
    let p = bind(&[parse_quote!(Arg_0 < 3 || Arg_0 > 5 && Arg_0 <= 9)]).unwrap();
    assert_eq!(p[0].disjuncts().len(), 2);
    assert_eq!(p[0].disjuncts()[1].conjuncts().len(), 2);
    let p = bind(&[
        parse_quote!(Arg_0 < 3 || Arg_0 > 5),
        parse_quote!(Arg_0 <= 9),
    ])
    .unwrap();
    assert_eq!(p[0].conjuncts()[0].disjuncts().len(), 2);
    assert!(bind(&[parse_quote!(Arg_0 < 3 || Arg_0)]).is_err());
    assert!(bind(&[parse_quote!(Arg_0 < 3 && unknown > 4)]).is_err());
    assert!(bind(&[]).is_err());
}

#[test]
fn character_contracts_cover_the_documented_boundaries() {
    use bind::Signature;
    use spec::{CheckRequest, ComparisonOperands};
    let check = |path: &str, param: &str, value: u32| {
        let entry = &json::requirements(path).unwrap()[0];
        let mut args = entry.parse_args(None).unwrap();
        for expr in &mut args {
            safety_tags_syntax::substitute(expr, &[param.into()], &[parse_quote!(Arg_0)]).unwrap();
        }
        let props = Scope.call(&entry.tag, &args).unwrap();
        let resolve = |e: &E<&str, ()>| match e {
            E::Place(_) => Some(u128::from(value)),
            E::Const(n) => Some(*n),
            _ => None,
        };
        props[0].check(|request| {
            let CheckRequest::ValidNum(args) = request else {
                return None;
            };
            spec::ValidNum::check_all(args.condition.iter().map(|pred| {
                Some((
                    pred.op,
                    ComparisonOperands {
                        lhs: resolve(&pred.lhs)?,
                        rhs: resolve(&pred.rhs)?,
                        exclusive_end: false,
                    },
                ))
            }))
        })
    };
    for path in [
        "core::char::from_u32_unchecked",
        "core::char::convert::from_u32_unchecked",
        "core::char::methods::from_u32_unchecked",
    ] {
        for n in [0, 0xD7FF, 0xD800, 0xDFFF, 0xE000, 0x10FFFF, 0x110000] {
            assert_eq!(check(path, "i", n), Some(char::from_u32(n).is_some()));
        }
    }
    for n in [0, 9, 10, 64, 65, 127, 128] {
        assert_eq!(
            check("core::ascii::ascii_char::digit_unchecked", "d", n),
            Some(n <= 64)
        );
        assert_eq!(
            check("core::ascii::ascii_char::from_u8_unchecked", "b", n),
            Some(n <= 127)
        );
    }
}

#[test]
fn unresolved_interval_limits_remain_obligations() {
    let preds = Scope
        .predicates(&[parse_quote!(Arg_0), parse_quote!("[Int::MIN, Int::MAX]")])
        .unwrap();
    assert_eq!(preds.len(), 2);
    assert_eq!(preds[0].lhs, E::Unknown);
    assert_eq!(preds[1].rhs, E::Unknown);
    assert_eq!(preds[0].rhs, preds[1].lhs);
}

#[test]
fn loop_pointer_invariants_check_the_argument_count() {
    let term: loops::LoopTerm = parse_quote!(Allocated::<T>(p, len));
    let loops::LoopTerm::Predicate(term) = term else {
        panic!()
    };
    assert!(matches!(
        loops::predicate(&term, LoopAnnotationKind::Invariant),
        Ok(Predicate::Pointer {
            kind: K::Allocated,
            count: Some(_),
            ..
        })
    ));
    assert!(loops::predicate(&parse_quote!(Allocated(p)), LoopAnnotationKind::Invariant).is_ok());
    assert!(loops::predicate(&parse_quote!(Allocated()), LoopAnnotationKind::Invariant).is_err());
}

#[test]
fn disjointness_depends_on_mutability_and_enum_variant() {
    let field = |variant_index, field_index| {
        let mut place = ContractPlace::arg(0);
        place.projections.push(ContractProjection::Downcast {
            variant_index,
            variant_name: format!("V{variant_index}"),
            field_index,
        });
        place
    };
    assert!(!must_not_overlap(&field(0, 0), true, &field(1, 0), true));
    assert!(!must_not_overlap(&field(0, 0), false, &field(0, 1), false));
    assert!(must_not_overlap(&field(0, 0), false, &field(0, 1), true));
}

#[test]
fn call_substitution_visits_owner_counts_and_rejects_projected_literals() {
    use ir::CallArgBinding::{Literal, Local};
    let count = |ptr| E::RcOwnerCount {
        ptr: Box::new(ptr),
        owner: (),
    };
    let mut prop = Prop::new_atom(
        K::ValidNum,
        vec![
            A::Expr(count(E::Place(ContractPlace::arg(0)))),
            A::Expr(E::Place(ContractPlace::arg(1))),
            A::Expr(E::Place(ContractPlace::local(0, vec![]))),
        ],
    );
    assert!(ir::bind_call(&mut prop, &[Local(4), Literal(9)], 5, |n| n));
    assert_eq!(
        prop.args(),
        &[
            A::Expr(count(E::Place(ContractPlace::local(4, vec![])))),
            A::Expr(E::Const(9)),
            A::Expr(E::Place(ContractPlace::local(5, vec![]))),
        ]
    );
    let mut projected = Prop::new_atom(
        K::NonNull,
        vec![A::Expr(E::Place(ContractPlace::local(1, vec![0])))],
    );
    assert!(!ir::bind_call(&mut projected, &[Literal(1)], 2, |n| n));
}

#[test]
fn length_substitution_visits_nested_conditions_and_preserves_other_parameters() {
    let param = |index| E::ConstParam {
        index,
        name: format!("N{index}"),
    };
    let term = |len| E::If {
        cond: Box::new(ir::NumericPredicate::new(
            param(1),
            ir::RelOp::Ne,
            E::Const(0),
        )),
        then_expr: Box::new(len),
        else_expr: Box::new(E::Const(0)),
    };
    let mut clause = ir::ContractClause {
        site: (),
        properties: vec![Prop::new_or(vec![
            Prop::new_atom(K::ValidNum, vec![A::Expr(term(param(2)))]),
            Prop::new_simple(K::Owning),
        ])],
    };
    assert!(clause.uses_length(2));
    clause.bind_length(2, 7);
    assert!(!clause.uses_length(2));
    assert!(clause.uses_length(1));
    assert_eq!(
        clause.properties[0].disjuncts()[0].args(),
        &[A::Expr(term(E::Const(7)))]
    );
}

#[test]
fn json_entry_guard_rejects_return_dependent_arguments() {
    let guarded: JsonProperty =
        serde_json::from_str(r#"{"tag":"Owning","if":{"tag":"NonNull","args":["mem(return)"]}}"#)
            .unwrap();
    assert!(guarded.guard().is_err());
    let boolean: JsonProperty =
        serde_json::from_str(r#"{"tag":"Owning","if":"return = false"}"#).unwrap();
    assert!(matches!(
        boolean.guard(),
        Ok(Some(json::Guard::Return(false)))
    ));
}

#[test]
fn declaration_rejects_boolean_guard_on_nonboolean_return() {
    let attr =
        safety_tags::syntax::parse_rapx_attr("#[rapx::ensures(NonNull(p) if !return)]", "ensures")
            .unwrap()
            .unwrap();
    let mut errors = vec![];
    let clause = bind::declaration(
        &attr,
        Some(1),
        true,
        |_, _| vec![Prop::new_simple(K::NonNull)],
        || false,
        |error| errors.push(error),
    );
    assert!(clause.is_none());
    assert_eq!(errors, [bind::DeclarationError::NonBooleanReturn]);
}

#[test]
fn unresolved_premise_drops_the_entire_declaration() {
    let attr = safety_tags::syntax::parse_rapx_attr(
        "#[rapx::ensures(NonNull(return) if Align::<T>(p))]",
        "ensures",
    )
    .unwrap()
    .unwrap();
    let mut errors = vec![];
    let clause = bind::declaration(
        &attr,
        Some(1),
        true,
        |tag, _| {
            assert_eq!(tag, "Align");
            vec![Prop::new_simple(K::Unknown)]
        },
        || false,
        |error| errors.push(error),
    );
    assert!(clause.is_none());
    assert_eq!(errors, [bind::DeclarationError::UnresolvedPremise]);
}

#[test]
fn contract_calls_preserve_slice_types_and_nested_roles() {
    type Call = ir::Property<&'static str, (), &'static str>;
    let cast = Call::new_atom(K::SubsliceTransmute, vec![A::Ty("u8"), A::Ty("u16")]);
    let mut alive = Call::new_atom(K::Alive, vec![A::Ident("ptr".into()), A::Region("a")]);
    alive.set_contract_kind(ContractKind::Postcond);
    let alternatives = Call::new_or(vec![cast, alive]);
    assert_eq!(
        alternatives.contract_call(&Scope),
        "Or(SubsliceTransmute::<[u8], [u16]>(), [postcond] Alive(ptr, 'a))"
    );
}

#[test]
fn std_alias_binds_only_the_source() {
    for (api, names, source) in [
        ("alloc::vec::from_raw_parts", &["ptr"][..], 0),
        ("core::ptr::read", &["src"], 0),
        ("core::ptr::mut_ptr::copy_to", &["self", "dst", "count"], 0),
        (
            "core::ptr::mut_ptr::copy_from",
            &["self", "src", "count"],
            1,
        ),
        (
            "core::ptr::non_null::copy_from",
            &["self", "src", "count"],
            1,
        ),
    ] {
        let names: Vec<_> = names.iter().map(|s| s.to_string()).collect();
        let operands: Vec<_> = (0..names.len())
            .map(|i| ir::CallArgBinding::Local(i + 4))
            .collect();
        let mut aliases = Vec::new();
        for entry in json::requirements(api).unwrap() {
            aliases.push(entry);
            for item in entry.any.iter().flatten() {
                match item {
                    json::AnyItem::Single(p) => aliases.push(p),
                    json::AnyItem::And(ps) => aliases.extend(ps),
                }
            }
        }
        aliases.retain(|p| p.tag == "Alias");
        assert_eq!(aliases.len(), 1, "{api}");
        for alias in aliases {
            let args = alias.parse_args(Some(&names)).unwrap();
            let mut prop: Prop = bind::primitive(
                spec::find_spec("Alias").unwrap(),
                &args,
                &Scope,
                |_, _| true,
                |_, e| Scope.place(e).map(A::Expr),
                |_, _| None,
            )
            .unwrap();
            assert_eq!(prop.contract_kind(), ContractKind::Hazard);
            assert!(ir::bind_call(&mut prop, &operands, 7, |n| n));
            assert_eq!(prop.args().len(), 1);
            assert_eq!(
                prop.args()[0].expr(),
                Some(&E::Place(ContractPlace::local(4 + source, vec![]))),
                "{api}"
            );
        }
    }
}

#[test]
fn allocation_fact_needs_a_positive_count_on_the_same_field() {
    use safety_tags::invariants::owner_fact;
    let fact = |n| {
        Prop::new_atom(
            K::Allocated,
            vec![
                A::Expr(E::Place(ContractPlace::local(1, vec![2, 0]))),
                A::Ty("u8"),
                A::Expr(E::Const(n)),
            ],
        )
    };
    use safety_tags::invariants::owner_fields;
    assert_eq!(
        owner_fields("alloc::vec::Vec", K::Owning).collect::<Vec<_>>(),
        ["buf.inner.ptr"]
    );
    assert_eq!(owner_fields("alloc::vec::Vec", K::Allocated).next(), None);
    assert!(owner_fact(&fact(1), K::Allocated, &[2, 0]));
    assert!(!owner_fact(&fact(0), K::Allocated, &[2, 0]));
    assert!(!owner_fact(&fact(1), K::Allocated, &[2]));
}

#[test]
fn json_guard_rejects_an_unknown_in_a_nested_alternative() {
    let entry: JsonProperty =
        serde_json::from_str(r#"{"tag":"Owning","if":{"tag":"NonNull","args":["ptr"]}}"#).unwrap();
    let result = bind::bind_ensures(
        &entry,
        entry.guard().unwrap(),
        None::<()>,
        |p| {
            assert_eq!(p.tag, "NonNull");
            vec![Prop::new_or(vec![
                Prop::new_simple(K::NonNull),
                Prop::new_simple(K::Unknown),
            ])]
        },
        || false,
    );
    assert_eq!(
        result.unwrap_err(),
        bind::DeclarationError::UnresolvedPremise
    );
}

impl ir::Names<()> for Scope {
    fn local(&self, n: usize) -> Option<String> {
        (n == 1).then(|| "&mut xs".into())
    }
    fn field(&self, _: &ContractPlace, _: usize, index: usize) -> String {
        index.to_string()
    }
    fn definition(&self, _: &()) -> String {
        "get".into()
    }
}

#[test]
fn reports_keep_grouping_and_resolve_names_through_the_host() {
    use safety_tags::expression::BinOp;
    let sum = E::Binary {
        op: BinOp::Add,
        lhs: Box::new(E::Const(1)),
        rhs: Box::new(E::Const(2)),
    };
    let index = E::Binary {
        op: BinOp::Mul,
        lhs: Box::new(sum),
        rhs: Box::new(E::Const(3)),
    };
    let call = E::MethodCall {
        receiver: Box::new(E::Place(ContractPlace::arg(0))),
        method: (),
        args: vec![index],
    };
    let property = ir::Property::<&str, (), &str>::new_atom(K::NonNull, vec![A::Expr(call)]);
    assert_eq!(
        property.display_for_report(&Scope),
        "NonNull(xs.get((1 + 2) * 3))"
    );
    assert_eq!(ContractPlace::local(0, vec![0]).render(&Scope), "return.0");
}

#[test]
fn return_disjointness_targets_the_whole_return_value() {
    let obligation = |mutable| -> Option<ir::Property<bool, (), ()>> {
        safety_tags::invariants::return_disjointness(
            &[
                (ContractPlace::local(0, vec![0]), false),
                (ContractPlace::local(0, vec![1]), mutable),
            ],
            |m| m,
        )
    };
    assert!(obligation(false).is_none());
    let property = obligation(true).unwrap();
    assert_eq!(property.kind(), Some(K::NonOverlap));
    assert_eq!(
        property.args(),
        &[A::Expr(E::Place(ContractPlace::local(0, vec![])))]
    );
}

#[test]
fn direct_slice_access_preserves_argument_order_and_rejects_projections() {
    use ir::PlaceBase::Arg;
    let access = |slice| E::IndexAccess {
        slice: Box::new(E::Place(slice)),
        index: Box::new(E::Place(ContractPlace::arg(0))),
    };
    let bound = |arg| Prop::new_atom(K::InBound, vec![arg]);
    let direct = access(ContractPlace::arg(2));
    assert_eq!(
        bound(A::Expr(direct.clone())).index_access_bases(),
        Some((Arg(2), Arg(0)))
    );
    let array = bound(A::ForEach(direct));
    assert!(array.index_access_bases().is_none());
    assert!(array.index_array_bound().is_some());
    let mut projected = ContractPlace::arg(2);
    projected
        .projections
        .push(ContractProjection::Field { index: 1 });
    assert!(
        bound(A::Expr(access(projected)))
            .index_access_bases()
            .is_none()
    );
}

#[test]
fn memory_access_defaults_only_an_omitted_count() {
    let resolve = |arg: &A<&str, (), ()>| match arg.expr()? {
        E::Const(n) => Some(*n),
        _ => None,
    };
    let ptr = A::Expr(E::Place(ContractPlace::arg(0)));
    let ty = A::Ty("u8");
    for kind in [K::Allocated, K::Init, K::Typed, K::InBound] {
        let access = |args| Prop::new_atom(kind, args).memory_access(resolve);
        assert_eq!(access(vec![ptr.clone()]), Some((None, 1)));
        assert_eq!(access(vec![ptr.clone(), ty.clone()]), Some((Some("u8"), 1)));
        for n in [0, 1, 7] {
            assert_eq!(
                access(vec![ptr.clone(), ty.clone(), A::Expr(E::Const(n))]),
                Some((Some("u8"), n))
            );
        }
        assert_eq!(
            access(vec![ptr.clone(), ty.clone(), A::Expr(E::Unknown)]),
            None
        );
        let with_allocator = access(vec![
            ptr.clone(),
            ty.clone(),
            A::Expr(E::Const(3)),
            A::Ident("A".into()),
        ]);
        assert_eq!(
            with_allocator,
            (kind == K::Allocated).then_some((Some("u8"), 3))
        );
    }
}

#[test]
fn zst_expands_to_zero_bytes() {
    use bind::Signature;
    let mut zst = Scope.call("ZST", &[parse_quote!(T)]).unwrap();
    let size = Scope
        .call("Size", &[parse_quote!(T), parse_quote!(0)])
        .unwrap();
    assert_eq!(zst[0].origin().unwrap().name, "ZST");
    zst[0].clear_origin();
    assert_eq!(zst, size);
}

#[test]
fn non_zst_expands_to_a_nonzero_size_comparison() {
    use bind::Signature;
    let mut props = Scope.call("NonZST", &[parse_quote!(T)]).unwrap();
    let expected = Scope
        .call("ValidNum", &[parse_quote!(size_of(T) != 0)])
        .unwrap();
    assert_eq!(props[0].origin().unwrap().name, "NonZST");
    props[0].clear_origin();
    assert_eq!(props, expected);
}

#[test]
fn compound_reports_keep_supplied_arguments_on_each_property() {
    let spec = Registry::builtins().lookup("ValidPtr").unwrap();
    for args in [
        vec![parse_quote!(p)],
        vec![parse_quote!(p), parse_quote!(T)],
    ] {
        let props = spec
            .expand(
                &args,
                |tag, operands| match tag {
                    "ValidNum" => {
                        assert_eq!(operands, &[parse_quote!(1 == 0)]);
                        vec![Prop::from_numeric_predicates(vec![
                            bind::bind_comparison(&operands[0], loops::integer_literal).unwrap(),
                        ])]
                    }
                    "ZST" => {
                        assert_eq!(operands, &[parse_quote!(T)]);
                        vec![Prop::new_simple(K::Size)]
                    }
                    "Deref" => {
                        assert_eq!(operands.len(), if args.len() == 1 { 1 } else { 3 });
                        vec![Prop::new_simple(K::Allocated), Prop::new_simple(K::InBound)]
                    }
                    _ => vec![Prop::new_simple(spec::find_spec(tag).unwrap().kind)],
                },
                |msg| panic!("{msg}"),
                |_, expr| safety_tags::compound::render_expr_src(expr),
            )
            .unwrap();
        assert_eq!(props.len(), 2);
        assert_eq!(props[1].disjuncts().len(), args.len());
        for prop in props {
            let origin = prop.origin().unwrap();
            assert_eq!(origin.name, "ValidPtr");
            assert_eq!(
                origin.args,
                args.iter()
                    .map(safety_tags::compound::render_expr_src)
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn compound_omits_only_absent_branches() {
    let mut tags = Registry::builtins().clone();
    tags.register("Case(p: Ptr, T: Ty?) { NonNull(p) && (Size::<T>(0) || Size::<T>(1)) }")
        .unwrap();
    let case = tags.lookup("Case").unwrap();
    let display = |_: &str, expr: &Expr| safety_tags::compound::render_expr_src(expr);
    let bind = |tag: &str, _: &[Expr]| vec![Prop::new_simple(spec::find_spec(tag).unwrap().kind)];
    let warn = |msg: String| panic!("{msg}");
    let args = [parse_quote!(ptr)];
    let short = case.expand(&args, bind, warn, display).unwrap();
    assert_eq!(short.len(), 1);
    assert_eq!(short[0].kind(), Some(K::NonNull));
    let full = case
        .expand(&[parse_quote!(ptr), parse_quote!(u8)], bind, warn, display)
        .unwrap();
    assert_eq!(full.len(), 2);
    assert_eq!(full[1].disjuncts().len(), 2);
    assert!(
        case.expand(&args, |_, _| Vec::<Prop>::new(), warn, display)
            .is_err()
    );
}

#[test]
fn compound_rejects_inconsistent_parameter_metadata_before_binding() {
    let mut case = Registry::builtins().lookup("ValidPtr").unwrap().clone();
    case.0.param_tys.clear();
    let result = case.expand(
        &[parse_quote!(ptr)],
        |_, _| -> Vec<Prop> { unreachable!() },
        |_| unreachable!(),
        |_, _| unreachable!(),
    );
    assert!(result.is_err());
}

#[test]
fn option_requires_another_alternative() {
    use safety_tags::syntax::parse_rapx_attr;
    let atom = |tag: &str| vec![Prop::new_simple(spec::find_spec(tag).unwrap().kind)];
    let source = |body: &str| {
        let call = parse_rapx_attr(&format!("#[rapx::requires(any({body}))]"), "requires")
            .unwrap()
            .unwrap();
        let scoped = parse_rapx_attr(&format!("#[rapx::requires::any({body})]"), "requires")
            .unwrap()
            .unwrap();
        assert_eq!(scoped.tag, call.tag);
        assert_eq!(scoped.args, call.args);
        bind::any(&call.args, |tag, _| Ok(atom(tag)))
    };
    let json = |text: &str| {
        serde_json::from_str::<JsonProperty>(text)
            .unwrap()
            .bind(|entry| Ok(atom(&entry.tag)))
    };
    let pair = source("Alias(src): Hazard, Trait::<T>(Copy): Option").unwrap();
    assert_eq!(pair.disjuncts()[0].contract_kind(), ContractKind::Hazard);
    assert_eq!(pair.disjuncts()[1].contract_kind(), ContractKind::Option_);
    assert_eq!(pair.contract_kind(), ContractKind::Precond);
    assert_eq!(
        json(r#"{"any":[{"tag":"Alias","kind":"hazard"},{"tag":"Trait","kind":"option"}]}"#)
            .unwrap(),
        [pair]
    );
    let options = source("Size::<T>(0): Option, Trait::<T>(Copy): Option").unwrap();
    assert_eq!(options.contract_kind(), ContractKind::Precond);
    assert!(
        options
            .disjuncts()
            .iter()
            .all(|p| p.contract_kind() == ContractKind::Option_)
    );
    assert_eq!(
        json(r#"{"any":[{"tag":"Size","kind":"option"},{"tag":"Trait","kind":"option"}]}"#)
            .unwrap(),
        [options]
    );
    assert!(source("Size::<T>(0): Option").is_err());
    assert!(source("Align::<T>(p): Option, Init(p)").is_err());
    assert!(parse_rapx_attr("#[rapx::option(Init(p))]", "option").is_err());
    assert!(parse_rapx_attr(r#"#[rapx::requires(Init(p), kind = "option")]"#, "requires").is_err());
    assert!(json(r#"{"tag":"Init","kind":"option"}"#).is_err());
    let template: JsonProperty =
        serde_json::from_str(r#"{"any":[{"tag":"Init","kind":"option"},{"tag":"Size"}]}"#).unwrap();
    assert!(
        template
            .bind(|e| Ok(if e.tag == "Size" {
                vec![]
            } else {
                atom(&e.tag)
            }))
            .is_err()
    );
    assert!(json(r#"{"any":[{"tag":"Init"},{"tag":"Size"}],"kind":"option"}"#).is_err());
    assert!(Prop::new_simple(K::Init).apply_kind(Some("typo")).is_err());
}

impl bind::Signature<&'static str, (), ()> for Scope {
    fn accepts(&self, _: &spec::PropertySpec, expr: &Expr, role: spec::ArgKind) -> bool {
        matches!(expr, Expr::Path(p) if p.path.is_ident("T")) == (role == spec::ArgKind::Ty)
    }
    fn argument(
        &self,
        _: &spec::PropertySpec,
        role: spec::ArgKind,
        expr: &Expr,
    ) -> Option<A<&'static str, (), ()>> {
        match role {
            spec::ArgKind::Target => Some(self.target(expr)),
            spec::ArgKind::Ty if matches!(expr, Expr::Path(p) if p.path.is_ident("Node")) => {
                Some(A::Ty("node"))
            }
            spec::ArgKind::Ty => Some(A::Ty("explicit")),
            spec::ArgKind::Expr => self.number(expr).map(A::Expr),
            _ => None,
        }
    }
    fn target(&self, expr: &Expr) -> A<&'static str, (), ()> {
        A::Expr(self.place(expr).unwrap())
    }
    fn pointee(&self, expr: &Expr) -> Option<&'static str> {
        self.place(expr).map(|_| "node")
    }
    fn slice_index(&self, _: &Expr, _: &Expr) -> Option<A<&'static str, (), ()>> {
        None
    }
    fn compound(&self, name: &str, args: &[Expr]) -> Option<Vec<Prop>> {
        Registry::builtins()
            .lookup(name)?
            .expand(
                args,
                |tag, args| self.call(tag, args).unwrap(),
                |msg| panic!("{msg}"),
                |_, _| String::new(),
            )
            .ok()
    }
}

#[test]
fn runtime_alignment_uses_the_address_and_the_requested_byte_alignment() {
    use bind::Signature;
    let alignments: [Expr; 2] = [parse_quote!(Arg_1), parse_quote!(8)];
    for alignment in alignments {
        let actual = Scope
            .call("Align", &[parse_quote!(Arg_0), alignment.clone()])
            .unwrap();
        let expected = Scope
            .call(
                "ValidNum",
                &[parse_quote!(Arg_0.addr() % (#alignment) == 0)],
            )
            .unwrap();
        assert_eq!(actual[0].args(), expected[0].args());
        assert_eq!(actual[0].kind(), Some(K::ValidNum));
        assert_eq!(actual[0].origin().unwrap().name, "Align");
    }
}

#[test]
fn pointer_tags_infer_before_overload_selection_and_expansion() {
    use bind::Signature;
    for tag in ["Align", "Allocated", "InBound", "Typed", "Init", "Writable"] {
        let fact = Scope.call(tag, &[parse_quote!(Arg_0)]).unwrap();
        assert_eq!(fact[0].try_type_arg_at(1), Some("node"));
        let explicit = Scope
            .call(tag, &[parse_quote!(Arg_0), parse_quote!(T)])
            .unwrap();
        assert_eq!(explicit[0].try_type_arg_at(1), Some("explicit"));
        if tag != "Align" {
            let counted = Scope
                .call(
                    tag,
                    &[parse_quote!(Arg_0), parse_quote!(_), parse_quote!(0)],
                )
                .unwrap();
            let spec = spec::find_spec(tag).unwrap();
            if matches!(tag, "Allocated" | "Typed" | "Init") {
                let call = safety_tags::syntax::parse_contract_attr(
                    &format!("#[rapx::requires({tag}(Arg_0, 0))]"),
                    "requires",
                )
                .unwrap()
                .unwrap();
                assert_eq!(Scope.call(tag, &call.args).unwrap(), counted);
            }
            let args = spec.bind_args(&counted[0]).unwrap();
            let count = if tag == "InBound" { "count" } else { "n" };
            assert_eq!(args.ty("T"), Some(&"node"));
            assert_eq!(args.default_expr(count), Some(1));
            assert_eq!(args.expr(count), Some(&E::Const(0)));
        }
    }
    let attr = safety_tags::syntax::parse_contract_attr(
        "#[rapx::requires(ValidPtr(Arg_0, 3))]",
        "requires",
    )
    .unwrap()
    .unwrap();
    let facts = Scope.call(&attr.tag, &attr.args).unwrap();
    assert!(facts.iter().any(|p| p.contains_kind(K::Size)));
    let mut checked = false;
    for fact in &facts {
        fact.visit_atoms(&mut |atom| {
            if atom.kind == K::Allocated {
                assert_eq!(&atom.args[1..], &[A::Ty("node"), A::Expr(E::Const(3))]);
                checked = true;
            }
        });
    }
    assert!(checked);
    assert!(Scope.call("Align", &[parse_quote!(bad)]).is_err());
}

#[test]
fn reference_and_drop_shorthand_preserves_every_obligation() {
    use bind::Signature;
    for tag in ["Ptr2Ref", "Ptr2RefUninit", "Drop"] {
        let inferred = Scope.call(tag, &[parse_quote!(Arg_0)]).unwrap();
        let explicit = Scope
            .call(tag, &[parse_quote!(Arg_0), parse_quote!(Node)])
            .unwrap();
        assert_eq!(inferred, explicit, "{tag}");
        let has = |kind| inferred.iter().any(|p| p.contains_kind(kind));
        assert!(has(K::Alias) && has(K::Size) && has(K::Allocated));
        assert_eq!(has(K::Align), tag != "Drop");
        assert_eq!(has(K::Init), tag == "Ptr2Ref");
        assert_eq!(has(K::Typed), tag == "Ptr2RefUninit");
        assert!(Scope.call(tag, &[parse_quote!(bad)]).is_err());
    }
}

impl loops::BindLoop<&'static str, ()> for Scope {
    fn pointer(&self, e: &Expr, _: &str) -> Result<(ContractPlace, &'static str), String> {
        Ok((bind::parse_named_place(e).ok_or("unknown pointer")?, "node"))
    }
    fn integer(&self, e: &Expr) -> Result<E<&'static str, ()>, String> {
        loops::integer_literal(e)
    }
    fn operand(&self, e: &Expr) -> Result<E<&'static str, ()>, String> {
        self.integer(e)
    }
    fn prefix_integer(&self, e: &Expr) -> Result<E<&'static str, ()>, String> {
        self.integer(e)
    }
    fn index_array(&self, _: &Expr) -> Result<E<&'static str, ()>, String> {
        unreachable!()
    }
    fn memory_pointer(&self, _: &Expr) -> Result<(ContractPlace, &'static str), String> {
        unreachable!()
    }
    fn pointee(&self, _: &Expr, actual: &'static str, _: &str) -> Result<&'static str, String> {
        Ok(actual)
    }
    fn init_target(&self, e: &Expr, _: &Expr) -> Result<(ContractPlace, &'static str), String> {
        self.pointer(e, "Init")
    }
}

#[test]
fn loop_alternatives_preserve_groups_and_reject_invalid_branches() {
    use loops::BindLoop;
    let read = |text: &str| -> Result<Vec<Prop>, String> {
        let (site, terms) = loops::read_clause(text).unwrap();
        assert_eq!(site, LoopAnnotationKind::Invariant);
        Scope.bind(site, &terms.map_err(|e| e.to_string())?)
    };
    let default = read("#[rapx::loops::invariant(ValidPtr(Arg_0))]").unwrap();
    let mut signature = bind::Signature::call(&Scope, "ValidPtr", &[parse_quote!(Arg_0)]).unwrap();
    // Display origins depend on the annotation context.
    for property in &mut signature {
        property.clear_origin();
        safety_tags::ir::map_atoms(property, &mut |atom| atom.origin = None);
    }
    assert_eq!(default, vec![Prop::conjunction(signature)]);
    assert!(read("#[rapx::loops::invariant(ValidPtr::<_>(Arg_0, 2, 3))]").is_err());
    let args = "Null(Arg_0), (Align(Arg_0), ValidPtr::<_>(Arg_0, 2), Typed(Arg_0), Owning(Arg_0))";
    let result = read(&format!("#[rapx::loops::invariant::any({args})]")).unwrap();
    assert_eq!(
        result,
        read(&format!("#[safety::loops::invariant(any({args}))]")).unwrap()
    );
    let [null, live] = result[0].disjuncts() else {
        panic!()
    };
    assert_eq!(null.kind(), Some(K::Null));
    assert_eq!(live.conjuncts().len(), 5);
    assert!(live.contains_kind(K::Size) && live.contains_kind(K::NonNull));
    live.visit_atoms(&mut |atom| {
        if matches!(atom.kind, K::Allocated | K::InBound) {
            assert_eq!(&atom.args[1..], &[A::Ty("node"), A::Expr(E::Const(2))]);
        }
    });
    for bad in [
        "",
        "Null(Arg_0)",
        "Null(Arg_0), ()",
        "Null(Arg_0), Unknown(Arg_0)",
        "Null(Arg_0), Typed(bad)",
    ] {
        assert!(read(&format!("#[rapx::loops::invariant::any({bad})]")).is_err());
    }
    assert!(loops::read_clause("#[other::loops::invariant::any(A, B)]").is_none());
}
