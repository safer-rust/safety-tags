use safety_tags::{
    ArgKind::{Expr, Target, Ty},
    ContractKind, PropertyKind,
    loops::{LoopAnnotationKind, read_clause},
    spec::{SPECS, find_spec, tag_name_for_kind},
    syntax::{Condition, InheritedEnsures, parse_rapx_attr, scoped_attribute},
};

#[test]
fn contract_namespaces_match_only_the_requested_scope() {
    for tool in ["safety", "rapx", "other"] {
        let supported = tool != "other";
        for (path, name) in [
            ("requires(NonNull(p))", "requires"),
            ("requires::any(Null(p), NonNull(p))", "requires"),
            ("ensures(NonNull(p) if return == true)", "ensures"),
            ("invariant(NonNull(p))", "invariant"),
            ("hazard(NonNull(p))", "hazard"),
        ] {
            let attr = format!("#[{tool}::{path}]");
            assert_eq!(
                parse_rapx_attr(&attr, name).unwrap().is_some(),
                supported,
                "{attr}"
            );
        }
        let attr = format!("#[{tool}::traits::ensures(Clone::clone, NonNull(p))]");
        assert_eq!(
            scoped_attribute(&attr, &["traits"]).unwrap().is_some(),
            supported
        );
        assert!(parse_rapx_attr(&attr, "ensures").unwrap().is_none());
        let clause = format!("#[{tool}::loops::invariant(i <= n)]");
        assert_eq!(
            read_clause(&clause)
                .map(|(_, body)| body.unwrap())
                .is_some(),
            supported
        );
    }
}

#[test]
fn property_tags_round_trip() {
    let mut names = std::collections::HashSet::new();
    for spec in SPECS {
        assert!(names.insert(spec.tag), "duplicate tag {}", spec.tag);
        assert_eq!(find_spec(spec.tag).unwrap().kind, spec.kind);
        assert_eq!(tag_name_for_kind(spec.kind), Some(spec.tag));
    }
    assert!(tag_name_for_kind(PropertyKind::Unknown).is_none());
    assert_eq!(find_spec("Writable").unwrap().kind, PropertyKind::Writable);
    assert!(find_spec("WriteAccess").is_none());
}

#[test]
fn writable_checks_recorded_restrictions() {
    use safety_tags::spec::Writable;

    assert_eq!(Writable::check(true, true, [Some(false)]), Some(true));
    assert_eq!(Writable::check(false, true, []), Some(false));
    assert_eq!(Writable::check(false, false, []), Some(true));
    assert_eq!(Writable::check(false, false, [Some(true), None]), None);
    assert_eq!(
        Writable::check(false, false, [None, Some(false)]),
        Some(false)
    );
}

#[test]
fn positional_forms_and_roles() {
    let allocated = find_spec("Allocated").unwrap();
    assert!(allocated.forms.contains(&&[Target, Ty, Expr][..]));
    assert_eq!(allocated.contract_kind, ContractKind::Precond);
    assert_eq!(
        find_spec("SliceOffset").unwrap().contract_kind,
        ContractKind::Postcond
    );
    for name in ["Alias", "Uninit"] {
        assert_eq!(find_spec(name).unwrap().contract_kind, ContractKind::Hazard);
    }
}

#[test]
fn conditional_ensures() {
    let attr = parse_rapx_attr(
        "#[rapx::ensures(Align::<T>(return) if Align::<T>(p))]",
        "ensures",
    )
    .unwrap()
    .unwrap();
    assert!(matches!(attr.condition, Some(Condition::Entry(p)) if p.tag == "Align"));
    let attr = parse_rapx_attr("#[rapx::ensures(NonNull(p) if !return)]", "ensures")
        .unwrap()
        .unwrap();
    assert!(matches!(attr.condition, Some(Condition::Return(false))));
}

#[test]
fn inherited_method_snapshot() {
    let text = "#[rapx::traits::ensures(Clone::clone, return = mem(self)@fn_entry)]";
    assert!(parse_rapx_attr(text, "ensures").unwrap().is_none());
    let (name, attr) = scoped_attribute(text, &["traits"]).unwrap().unwrap();
    assert_eq!(name, "ensures");
    let method = attr.parse_args::<InheritedEnsures>().unwrap().0;
    assert_eq!(method.segments[0].ident, "Clone");
    assert_eq!(method.segments[1].ident, "clone");
}

#[test]
fn loop_scopes_and_snapshots() {
    let (kind, terms) =
        read_clause("#[rapx::loops::invariant(i <= n, mem(x, 0..i) == mem(y, 0..i)@loop_entry)]")
            .unwrap();
    assert_eq!(kind, LoopAnnotationKind::Invariant);
    let terms = terms.unwrap();
    assert_eq!(terms.len(), 2);
    assert!(matches!(
        terms[0],
        safety_tags::loops::LoopTerm::Predicate(_)
    ));
    assert!(matches!(
        terms[1],
        safety_tags::loops::LoopTerm::EntryEquality { .. }
    ));
    assert!(
        read_clause("#[rapx::loops::exit()]")
            .unwrap()
            .1
            .unwrap()
            .is_empty()
    );
    assert!(read_clause("#[rapx::loops::ensures()]").unwrap().1.is_err());
    assert!(
        read_clause("#[rapx::loops::invariant(x@fn_entry)]")
            .unwrap()
            .1
            .is_err()
    );
}

#[test]
fn built_in_address_predicates_match_their_signatures() {
    use safety_tags::predicate::{AddressPredicate, Comparison};
    for (tag, predicate) in [
        ("Null", AddressPredicate::Address(Comparison::Eq(0))),
        ("NonNull", AddressPredicate::Address(Comparison::Ne(0))),
        ("Align", AddressPredicate::Remainder(Comparison::Eq(0))),
    ] {
        let spec = find_spec(tag).unwrap();
        assert_eq!(spec.kind.addr_predicate(), Some(predicate));
    }
    assert_eq!(PropertyKind::Allocated.addr_predicate(), None);
}

#[test]
fn valid_string_overloads_share_one_tag_and_roles() {
    let spec = find_spec("ValidString").unwrap();
    assert_eq!(
        spec.kind.contract_roles(),
        &[ContractKind::Precond, ContractKind::Hazard]
    );
    assert_eq!(spec.contract_kind, ContractKind::Precond);
    assert_eq!(spec.forms, &[&[Target, Ty, Expr][..], &[Target][..]]);
    assert!(spec.accepts_arity(1));
    assert!(!spec.accepts_arity(2));
    assert!(spec.accepts_arity(3));
}

#[test]
fn overloads_require_a_unique_match() {
    use safety_tags::spec::FormError::{Ambiguous, NoMatch};
    let spec = find_spec("InBound").unwrap();
    for role in [Ty, Expr] {
        let args = [Target, role];
        let form = spec.select_form(2, |i, k| args[i] == k).unwrap();
        assert!(spec.roles(form, 2).unwrap().eq(args));
    }
    assert_eq!(spec.select_form(2, |_, _| true), Err(Ambiguous));
    assert_eq!(spec.select_form(2, |_, k| k == Target), Err(NoMatch));
    assert_eq!(spec.select_form(4, |_, _| true), Err(NoMatch));
}

#[test]
fn keywords_and_named_arguments_disambiguate_same_arity_calls() {
    use safety_tags::{ArgKind::Ident, spec::FormError::NoMatch};
    let select = |tag: &str, args: syn::punctuated::Punctuated<syn::Expr, syn::Token![,]>| {
        find_spec(tag)
            .unwrap()
            .select_call(&args.into_iter().collect::<Vec<_>>(), |_, _| unreachable!())
    };
    assert_eq!(
        select("Size", syn::parse_quote!(T, sized)),
        Ok(&[Ty, Expr][..])
    );
    assert_eq!(select("Size", syn::parse_quote!(T, n)), Ok(&[Ty, Expr][..]));
    assert_eq!(
        select("Allocated", syn::parse_quote!(p, T, n)),
        Ok(&[Target, Ty, Expr][..])
    );
    assert_eq!(
        select("Allocated", syn::parse_quote!(p, T, allocator = A)),
        Ok(&[Target, Ty, Expr, Ident][..])
    );
    assert_eq!(
        select("Allocated", syn::parse_quote!(p, T, typo = A)),
        Err(NoMatch)
    );
    assert_eq!(
        select("Allocated", syn::parse_quote!(p, T, 0, typo = A)),
        Err(NoMatch)
    );
}

#[test]
fn named_allocator_preserves_explicit_zero() {
    use safety_tags::{
        ArgKind::Ident,
        bind::bind_positional,
        ir::{ContractExpr, PropertyArg},
    };
    let spec = find_spec("Allocated").unwrap();
    for (source, count) in [("p, allocator = A", 1), ("p, 0, allocator = A", 0)] {
        let call = syn::parse_str(&format!("Allocated::<T>({source})")).unwrap();
        let (_, args) = safety_tags::syntax::predicate_parts(&call).unwrap();
        let form = spec.select_call(&args, |_, _| unreachable!()).unwrap();
        let bound =
            bind_positional::<(), (), ()>(spec, form, &args, |role, arg| match (role, arg) {
                (Target, _) => Some(PropertyArg::Expr(ContractExpr::Unknown)),
                (Ty, _) => Some(PropertyArg::Ty(())),
                (Expr, syn::Expr::Lit(_)) => Some(PropertyArg::Expr(ContractExpr::Const(0))),
                (Ident, syn::Expr::Path(p)) => {
                    Some(PropertyArg::Ident(p.path.get_ident()?.to_string()))
                }
                _ => None,
            })
            .unwrap();
        assert!(
            matches!(&bound[..], [_, _, PropertyArg::Expr(ContractExpr::Const(n)), PropertyArg::Ident(name)] if *n == count && name == "A")
        );
    }
}

#[test]
fn c_string_flag_is_optional_and_checked() {
    use safety_tags::{
        spec::{FormError, ValidCString, bool_arg},
        strings::CStrMode,
    };
    let spec = find_spec("ValidCString").unwrap();
    assert!(find_spec("ValidCStr").is_none());
    assert!(find_spec("NoNul").is_none());
    for (args, expected) in [
        ("p", CStrMode::Prefix),
        ("p, n", CStrMode::Exact),
        ("p, n, with_nul = true", CStrMode::Exact),
        ("p, n, with_nul = false", CStrMode::Payload),
        ("p, n, false", CStrMode::Payload),
    ] {
        let attr = parse_rapx_attr(
            &format!("#[rapx::requires(ValidCString({args}))]"),
            "requires",
        )
        .unwrap()
        .unwrap();
        spec.select_call(&attr.args, |_, _| unreachable!()).unwrap();
        let input =
            ValidCString::input(&attr.args, |_| Some(4), |arg| bool_arg("with_nul", arg)).unwrap();
        assert_eq!(input.mode(), expected);
        assert_eq!(input.length().is_some(), expected != CStrMode::Prefix);
    }
    for bad in [
        "p, with_nul = true",
        "p, n, with_null = false",
        "p, n, with_nul = 1",
        "p, n, flag",
    ] {
        let attr = parse_rapx_attr(
            &format!("#[rapx::requires(ValidCString({bad}))]"),
            "requires",
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            spec.select_call(&attr.args, |_, _| unreachable!()),
            Err(FormError::NoMatch)
        );
    }
}

#[test]
fn selected_overload_preserves_operand_roles() {
    use safety_tags::ArgKind::Ident;
    for (source, expected) in [
        ("ContainNoType::<T>(Rc, Cell)", &[Ty, Ident, Ident][..]),
        ("ValidNum(a < b, b < c)", &[Expr, Expr]),
        ("SubsliceTransmute::<[u8], [u32]>()", &[Ty, Ty]),
        ("InBound(p)", &[Target]),
        ("InBound::<T>(p)", &[Target, Ty]),
        ("InBound(s, i)", &[Target, Expr]),
        ("InBound(s, 1..3)", &[Target, Expr]),
        ("InBound::<T>(p, n)", &[Target, Ty, Expr]),
        ("Allocated(p)", &[Target]),
        ("Allocated::<T>(p)", &[Target, Ty]),
        ("Allocated::<T>(p, n)", &[Target, Ty, Expr]),
        ("Allocated::<T>(p, allocator = A)", &[Target, Ty, Ident]),
        (
            "Allocated::<T>(p, n, allocator = A)",
            &[Target, Ty, Expr, Ident],
        ),
    ] {
        let call = parse_rapx_attr(&format!("#[rapx::requires({source})]"), "requires")
            .unwrap()
            .unwrap();
        let spec = find_spec(&call.tag).unwrap();
        let form = spec
            .select_call(&call.args, |arg, role| {
                let ty = matches!(arg, syn::Expr::Path(p) if p.path.is_ident("T"));
                (role == Ty) == ty
            })
            .unwrap();
        assert!(
            spec.roles(form, call.args.len())
                .unwrap()
                .eq(expected.iter().copied()),
            "{source}"
        );
    }
}

#[test]
fn operations_are_operands_and_only_comparisons_are_predicates() {
    use safety_tags::loops::LoopTerm;
    assert!(find_spec("mem").is_none());
    let clause = "#[rapx::loops::invariant(mem(x, 0..i) == mem(y, 0..i)@loop_entry)]";
    assert!(matches!(
        read_clause(clause).unwrap().1.unwrap().as_slice(),
        [LoopTerm::EntryEquality { .. }]
    ));
    assert!(
        read_clause(&clause.replace("mem(", "Mem("))
            .unwrap()
            .1
            .is_err()
    );
    assert!(
        syn::parse_str::<InheritedEnsures>("Clone::clone, return = mem(self)@fn_entry").is_ok()
    );
    assert!(
        syn::parse_str::<InheritedEnsures>("Clone::clone, return = Mem(self)@fn_entry").is_err()
    );
    for op in [
        "mem(x)",
        "p.addr()",
        "allocation(p)",
        "base(allocation(p))",
        "size(allocation(p))",
        "end(allocation(p))",
        "iter(items)",
        "p.unwrap_if_some()",
        "p.unwrap_if_ok()",
        "align_of(T)",
    ] {
        assert!(parse_rapx_attr(&format!("#[rapx::requires({op})]"), "requires").is_err());
        assert!(
            read_clause(&format!("#[rapx::loops::invariant({op})]"))
                .unwrap()
                .1
                .is_err()
        );
    }
    for expr in [
        "mem(x, 0..i)@loop_entry",
        "a == b@loop_entry",
        "mem(x, ..i) == mem(y, 0..i)@loop_entry",
        "mem(x, 0..=i) == mem(y, 0..i)@loop_entry",
        "mem(x, 0..i) != mem(y, 0..i)@loop_entry",
    ] {
        assert!(
            read_clause(&format!("#[rapx::loops::invariant({expr})]"))
                .unwrap()
                .1
                .is_err(),
            "{expr}"
        );
    }
}

#[test]
fn inline_comparisons_reuse_tag_definitions() {
    for (inline, explicit) in [
        ("addr(p) != 0", "NonNull(p)"),
        (
            "p.addr() % layout.align() == 0",
            "ValidNum(p.addr() % layout.align() == 0)",
        ),
        ("p.addr() != 0", "NonNull(p)"),
        ("p.addr() == 0", "Null(p)"),
        ("size_of(T) == n", "Size::<T>(n)"),
        ("p.addr() % align_of(T) == 0", "Align::<T>(p)"),
        ("n <= 42", "ValidNum(n <= 42)"),
        ("n > 0 && n < 9", "ValidNum(n > 0 && n < 9)"),
        ("n == 0 || 8 / n <= 8", "ValidNum(n == 0 || 8 / n <= 8)"),
        (
            r#"n > 0, n == 8, kind = "precond""#,
            r#"ValidNum(n > 0, n == 8), kind = "precond""#,
        ),
        ("mem(slot).addr() != 0", "NonNull(mem(slot))"),
    ] {
        let parse = |s: &str| {
            parse_rapx_attr(&format!("#[rapx::requires({s})]"), "requires")
                .unwrap()
                .unwrap()
        };
        let (a, b) = (parse(inline), parse(explicit));
        assert_eq!(a.tag, b.tag);
        assert_eq!(a.args, b.args);
        assert_eq!(a.kind, b.kind);
    }
    let p = parse_rapx_attr(
        "#[rapx::ensures(return.addr() != 0 if p.addr() != 0)]",
        "ensures",
    )
    .unwrap()
    .unwrap();
    assert_eq!(p.tag, "NonNull");
    assert!(matches!(p.condition, Some(Condition::Entry(e)) if e.tag == "NonNull"));
    for invalid in [
        "p.addr() % size_of(T) == 0",
        "p.addr() != 1",
        "addr(p, q) != 0",
        "p.addr(q) != 0",
        "p.addr::<T>() == 0",
    ] {
        assert!(parse_rapx_attr(&format!("#[rapx::requires({invalid})]"), "requires").is_err());
    }
}

#[test]
fn disjunction_operands_accept_tags_and_inline_comparisons() {
    use safety_tags::syntax::predicate_parts;
    for (expr, tag) in [
        (syn::parse_quote!(p.addr() == 0), "Null"),
        (syn::parse_quote!(NonNull(p)), "NonNull"),
        (syn::parse_quote!(size_of(u32) == 4), "Size"),
        (syn::parse_quote!(n <= 10), "ValidNum"),
    ] {
        assert_eq!(predicate_parts(&expr).unwrap().0, tag);
    }
    assert!(predicate_parts(&syn::parse_quote!(mem(p))).is_err());
    assert!(predicate_parts(&syn::parse_quote!(size_of(u8, u16) == 2)).is_err());
    let (_, args) = predicate_parts(&syn::parse_quote!(size_of(T) == sized)).unwrap();
    let form = find_spec("Size")
        .unwrap()
        .select_call(&args, |_, _| unreachable!())
        .unwrap();
    assert_eq!(form, &[Ty, Expr]);
}

#[test]
fn ownership_forms_validate_arity_and_lifetime_names() {
    use safety_tags::{ArgKind::Lifetime, spec::FormError};
    let select = |body: &str| {
        let call = parse_rapx_attr(&format!("#[rapx::requires({body})]"), "requires")
            .unwrap()
            .unwrap();
        find_spec(&call.tag)
            .unwrap()
            .select_call(&call.args, |_, _| unreachable!())
    };
    assert_eq!(select("Alias(p)"), Ok(&[Target][..]));
    assert_eq!(select("Alive(p)"), Ok(&[Target][..]));
    assert_eq!(
        select("Alive(p, 'a, len)"),
        Ok(&[Target, Lifetime, Expr][..])
    );
    for body in ["Alive(p, 'a)", "Alive(p, 'static)"] {
        assert_eq!(select(body), Ok(&[Target, Lifetime][..]));
    }
    for body in [
        "Alias()",
        "Alias(p, return)",
        "Alias(src, dst)",
        "Alias(a, b, c)",
        "Alive()",
        "Alive(p, 1)",
        "Alive(p, a.b)",
        "Alive(p, 'a, 'b)",
    ] {
        assert_eq!(select(body), Err(FormError::NoMatch), "{body}");
    }
}

#[test]
fn variadic_forms_require_the_first_operand_and_check_the_last() {
    use safety_tags::ArgKind::Ident;
    use safety_tags::spec::FormError::NoMatch;
    for (name, roles, minimum) in [
        ("ValidNum", vec![Expr, Expr, Expr], 1),
        ("ContainNoType", vec![Ty, Ident, Ident, Ident], 2),
    ] {
        let spec = find_spec(name).unwrap();
        assert!(!spec.accepts_arity(minimum - 1));
        assert!(spec.accepts_arity(minimum));
        let form = spec
            .select_form(roles.len(), |i, role| roles[i] == role)
            .unwrap();
        assert_eq!(
            spec.roles(form, roles.len()).unwrap().collect::<Vec<_>>(),
            roles
        );
        assert_eq!(
            spec.select_form(roles.len(), |i, _| i + 1 != roles.len()),
            Err(NoMatch)
        );
    }
    let spec = find_spec("Unreachable").unwrap();
    assert!(spec.accepts_arity(0));
    assert!(!spec.accepts_arity(1));
}

#[test]
fn variadic_calls_preserve_interval_and_conjunction_syntax() {
    for source in [
        r#"ValidNum(n, "[0,len)")"#,
        "ValidNum(n > 0, n < 4, n != 3)",
        "ContainNoType::<T>(Rc, Cell, Ref)",
    ] {
        let call = parse_rapx_attr(&format!("#[rapx::requires({source})]"), "requires")
            .unwrap()
            .unwrap();
        let spec = find_spec(&call.tag).unwrap();
        let form = spec.select_call(&call.args, |_, _| unreachable!()).unwrap();
        assert_eq!(
            spec.roles(form, call.args.len()).unwrap().count(),
            call.args.len()
        );
    }
}

#[test]
fn offset_from_checks_nonzero_size_only_at_the_intrinsic() {
    use safety_tags::json::requirements;

    // Public methods panic on ZSTs before calling the intrinsic.
    for owner in ["const_ptr", "mut_ptr", "non_null"] {
        let path = format!("core::ptr::{owner}::offset_from");
        let entries = requirements(&path).unwrap();
        assert!(entries.iter().any(|p| p.tag == "InBound"), "{path}");
        assert!(
            entries
                .iter()
                .all(|p| !matches!(p.tag.as_str(), "Size" | "NonZST")),
            "{path}"
        );
    }

    let intrinsic = requirements("core::intrinsics::ptr_offset_from").unwrap();
    assert!(
        intrinsic
            .iter()
            .any(|p| p.tag == "NonZST" && p.args == ["T"])
    );
}

#[test]
fn bundled_contracts_load() {
    use safety_tags::json::{get_std_type_invariants, load_std_contracts_json, receiver_snapshot};

    let contracts = load_std_contracts_json();
    assert!(!contracts.is_empty());
    for (path, entries) in contracts {
        for entry in entries {
            assert!(entry.any.is_some() || !entry.tag.is_empty(), "{path}");
        }
    }
    assert!(!get_std_type_invariants().is_empty());
    assert!(
        receiver_snapshot(
            "core::slice::GetDisjointMutIndex",
            "core::clone::Clone::clone"
        )
        .unwrap()
    );
}

#[test]
fn variant_guards_distinguish_entry_from_exit() {
    for (method, opposite) in [
        ("is_some", "is_none"),
        ("is_none", "is_some"),
        ("is_ok", "is_err"),
        ("is_err", "is_ok"),
    ] {
        let parse = |receiver| {
            let text = format!("#[rapx::ensures(NonNull(p) if {receiver}.{method}())]");
            parse_rapx_attr(&text, "ensures")
                .unwrap()
                .unwrap()
                .condition
        };
        assert!(matches!(parse("x.field"), Some(Condition::Entry(p)) if p.tag == method));
        assert!(matches!(parse("return"), Some(Condition::Exit(p)) if p.tag == opposite));
    }
}

#[test]
fn explicit_type_arguments_follow_declared_roles() {
    use safety_tags::compound::render_expr_src;
    let parse = |call: &str| parse_rapx_attr(&format!("#[safety::requires({call})]"), "requires");
    for spec in SPECS {
        for form in spec.forms {
            let mut types = vec![];
            let mut values = vec![];
            let mut expected = vec![];
            for (i, role) in form.iter().enumerate() {
                let operand = format!("arg{i}");
                if *role == Ty {
                    types.push(operand.clone());
                } else {
                    values.push(operand.clone());
                }
                expected.push(operand);
            }
            let source = if types.is_empty() {
                format!("{}({})", spec.tag, values.join(","))
            } else {
                format!("{}::<{}>({})", spec.tag, types.join(","), values.join(","))
            };
            let call = parse(&source).unwrap().unwrap();
            assert_eq!(
                call.args.iter().map(render_expr_src).collect::<Vec<_>>(),
                expected,
                "{source}"
            );
        }
    }
    let call = parse("ValidTransmute::<*const u8, Vec<[u32; 4]>>()")
        .unwrap()
        .unwrap();
    assert_eq!(call.args.len(), 2);
    assert!(
        call.args
            .iter()
            .all(|arg| matches!(arg, syn::Expr::Verbatim(_)))
    );
    let call = parse("InBound::<_>(p, n)").unwrap().unwrap();
    assert!(matches!(call.args.as_slice(), [_, syn::Expr::Infer(_), _]));
    for bad in [
        "Size(T, 0)",
        "ValidPtr(p, T, n)",
        "NonZST(T)",
        "Null::<T>(p)",
        "Align::<T>(p, n)",
        "Size::<T>()",
        "ValidTransmute::<T>()",
        "Align::<3>(p)",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}
