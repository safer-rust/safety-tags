fn function(path: &str, name: &str) -> syn::ItemFn {
    let source = std::fs::read_to_string(path).unwrap();
    syn::parse_file(&source)
        .unwrap()
        .items
        .into_iter()
        .find_map(|item| match item {
            syn::Item::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {name} in {path}"))
}

#[test]
fn same_contract_and_body_in_all_three_examples() {
    let target = |path| {
        let mut f = function(path, "is_in_bounds");
        f.attrs
            .retain(|attr| attr.path().segments[0].ident == "safety");
        f
    };
    let rapx = target("examples/rapx/src/lib.rs");
    assert_eq!(target("examples/kani/range.rs"), rapx);
    assert_eq!(target("examples/verus/range.rs"), rapx);
}
