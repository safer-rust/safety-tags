use crate::compound::catalog;
use quote::quote;

#[test]
fn pointee_default_requires_the_first_target() {
    for params in [
        quote!(p: Target, T: Ty = pointee(q)),
        quote!(p: Expr, T: Ty = pointee(p)),
        quote!(p: Target, n: Expr, T: Ty = pointee(p)),
    ] {
        let input = quote!(Align [(#params) => Align::check;];);
        let error = crate::check_requests::expand(input).unwrap_err();
        assert!(error.to_string().contains("expected pointee"), "{error}");
    }
}

#[test]
fn rejects_invalid_declarations() {
    for (input, diagnostic) in [
        (
            quote!(A(p: Ptr) { Null(p) } A(p: Ptr) { NonNull(p) }),
            "duplicate compound tag",
        ),
        (
            quote!(A(n: Expr = 1, p: Ptr) { Null(p) }),
            "required parameter after optional parameter",
        ),
        (
            quote!(A(n: Expr = 1, p: Ptr?) { Null(p) }),
            "default parameters must come last",
        ),
        (
            quote!(A(T: Ty = 1) { Size::<T>(1) }),
            "only Expr parameters accept integer defaults",
        ),
        (
            quote!(A(n: Expr = 1u8) { n < 5 }),
            "expected an unsuffixed integer default",
        ),
        (quote!(A(n) -> usize { n < 5 }), "expected bool return type"),
        (
            quote!(A(n) { let n = 1; n < 5 }),
            "duplicate predicate binding",
        ),
        (
            quote!(A(p) { let a = b; let b = p; Null(a) }),
            "unbound predicate operand `b`",
        ),
        (
            quote!(A(p) { let a = a; Null(a) }),
            "unbound predicate operand `a`",
        ),
        (quote!(A(p: Ptr, p: Ty) { Null(p) }), "duplicate parameter"),
        (
            quote!(A(p: Unknown) { Null(p) }),
            "unknown compound argument role",
        ),
        (
            quote!(A(p: Ptr?, t: Ty) { Typed(p, t) }),
            "required parameter after optional parameter",
        ),
        (
            quote!(A(p: Ptr) { mem(p) }),
            "expected a predicate, found a value operation",
        ),
        (
            quote!(A(p: Ptr) { Null(p) + NonNull(p) }),
            "expected a tag or comparison",
        ),
    ] {
        assert_eq!(catalog(input).unwrap_err().to_string(), diagnostic);
    }
}

#[test]
fn concrete_types_select_rust_predicates() {
    let tool = syn::parse_quote!(safety);
    let source = quote!(Acyclic(head: *mut Link) -> bool {
        let mut visited = std::collections::HashSet::new();
        let mut p = head;
        while !p.is_null() {
            if !visited.insert(p) { return false; }
            p = unsafe { (*p).next };
        }
        true
    });
    let tokens = crate::rust_tag::expand(&tool, &source).unwrap().unwrap();
    let item: syn::ItemFn = syn::parse2(tokens).unwrap();
    assert_eq!(item.attrs[0].path().segments[0].ident, "safety");
    assert_eq!(item.attrs[0].parse_args::<syn::Ident>().unwrap(), "Acyclic");
    assert_eq!(item.block.stmts.len(), 4);

    for legacy in [
        quote!(NonEmpty(n: Expr) -> bool { n > 0 }),
        quote!(Readable(p: Ptr) -> bool { NonNull(p) }),
        quote!(Sized(T: Ty) -> bool { Size::<T>(1) }),
        quote!(Read(p) { NonNull(p) }),
    ] {
        assert!(crate::rust_tag::expand(&tool, &legacy).unwrap().is_none());
    }
    for invalid in [
        quote!(small(n: usize) -> bool { n < 4 }),
        quote!(SizeOf(n: usize) -> usize { n }),
        quote!(Generic<const N: usize>(a: usize) -> bool { a == N }),
        quote!(Borrowed<'a>(a: &'a usize) -> bool { *a != 0 }),
    ] {
        assert!(crate::rust_tag::expand(&tool, &invalid).is_err());
    }
}

#[test]
fn field_parameters_preserve_signature_and_body() {
    let tool = syn::parse_quote!(rapx);
    let source = quote!(Fits(i: usize, n: usize, enabled: bool) -> bool { !enabled || i < n });
    let generated = crate::rust_tag::expand(&tool, &source).unwrap().unwrap();
    let item = syn::parse2::<syn::ItemFn>(generated).unwrap();
    let expected: syn::ItemFn = syn::parse_quote!(fn #source);
    assert_eq!(item.sig.inputs, expected.sig.inputs);
    assert_eq!(item.block, expected.block);
}

#[test]
fn generic_predicate_preserves_type_parameters() {
    let tool = syn::parse_quote!(rapx);
    let source = quote!(Linked<T>(head: *mut Node<T>, tail: *mut Node<T>) -> bool { head == tail });
    let generated = crate::rust_tag::expand(&tool, &source).unwrap().unwrap();
    let item = syn::parse2::<syn::ItemFn>(generated).unwrap();
    let expected: syn::ItemFn = syn::parse_quote!(fn #source);
    assert_eq!(item.sig.generics, expected.sig.generics);
    assert_eq!(item.sig.inputs, expected.sig.inputs);
}

#[test]
fn receiver_and_fields_are_separate_forms() {
    let tool = syn::parse_quote!(rapx);
    let mixed = quote!(Mixed(&self, n: usize) -> bool { n > 0 });
    assert!(crate::rust_tag::expand(&tool, &mixed).is_err());
    let compound = quote!(Fits(p: Ptr, n: Expr) -> bool { true });
    assert!(crate::rust_tag::expand(&tool, &compound).unwrap().is_none());
}

#[test]
fn preconditions_keep_the_tool_tag_and_lower_the_kani_predicate() {
    for (tag, check) in [
        (
            quote!(Size::<[u16; 3]>(n)),
            quote!(::safety_tags::spec::Size::check::<[u16; 3]>(n)),
        ),
        (
            quote!(NonZST::<T>()),
            quote!(::safety_tags::spec::NonZST::check::<T>()),
        ),
        (
            quote!(ZST::<()>()),
            quote!(::safety_tags::spec::ZST::check::<()>()),
        ),
        (
            quote!(ValidNum(n <= 9 && (n < 3 || n > 5))),
            quote!((n <= 9 && (n < 3 || n > 5))),
        ),
        (
            quote!(n > 0 && (n < 9 || n == 10)),
            quote!((n > 0 && (n < 9 || n == 10))),
        ),
        (quote!(n == 0 || 8 / n <= 8), quote!((n == 0 || 8 / n <= 8))),
        (quote!(a <= b, b != c), quote!((a <= b) && (b != c))),
        (
            quote!(ValidNum(a <= b, b != c)),
            quote!((a <= b) && (b != c)),
        ),
        (
            quote!(ValidNum(n, "[0,len)")),
            quote!({
                let __value = n;
                (0) <= __value && __value < (len)
            }),
        ),
        (
            quote!(ValidNum(n, "(,8]")),
            quote!({
                let __value = n;
                __value <= (8)
            }),
        ),
        (
            quote!(ValidSimdMask(mask)),
            quote!(::safety_tags::spec::ValidSimdMask::check(&(mask))),
        ),
        (quote!(Align(p)), quote!((p).is_aligned())),
        (
            quote!(Align::<u32>(p)),
            quote!(::safety_tags::spec::Align::check::<u32>(p)),
        ),
        (
            quote!(NonNull(p)),
            quote!(::safety_tags::spec::NonNull::check(p)),
        ),
        (quote!(Null(p)), quote!(::safety_tags::spec::Null::check(p))),
    ] {
        let item = quote!(
            unsafe fn f(p: *const u8) {}
        );
        let actual = crate::requires::expand(tag.clone(), item.clone()).unwrap();
        let expected = quote! {
            #[cfg_attr(not(kani), safety::requires(#tag))]
            #[cfg_attr(kani, kani::requires(#check))]
            #item
        };
        assert_eq!(actual.to_string(), expected.to_string());
    }
}

#[test]
fn invalid_preconditions_cannot_disappear_silently() {
    for tag in [
        quote!(Unsupported(p)),
        quote!(Null::<T>(p)),
        quote!(Size::<T, U>(n)),
        quote!(Align::<3>(p)),
        quote!(Size(T, 1)),
        quote!(Align(p, u32)),
        quote!(Size::<T>(unsized)),
        quote!(ZST(T, 0)),
        quote!(NonZST(T, 0)),
        quote!(ValidNum()),
        quote!(n > 0, 3),
        quote!(n > 0 || n),
        quote!(ValidSimdMask()),
        quote!(ValidSimdMask(a, b)),
        quote!(ValidNum(n)),
        quote!(ValidNum(a < b || c)),
        quote!(ValidNum(a < b && (c || d < e))),
        quote!(ValidNum(n, "(,)")),
        quote!(ValidNum(a <= b, c)),
        quote!(Align()),
        quote!(NonNull(p, q)),
        quote!(Null(p, q)),
        quote!(Align::<u32>(p, n)),
    ] {
        assert!(crate::requires::expand(tag, quote!()).is_err());
    }
}
