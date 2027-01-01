fn example(path: &str) -> (syn::ItemTrait, syn::ItemImpl) {
    let source = std::fs::read_to_string(path).unwrap();
    let file = syn::parse_file(&source).unwrap();
    let mut declaration = None;
    let mut implementation = None;
    for item in file.items {
        match item {
            syn::Item::Trait(t) if t.ident == "SliceIndex" => declaration = Some(t),
            syn::Item::Impl(mut i)
                if i.trait_
                    .as_ref()
                    .is_some_and(|(_, name, _)| name.is_ident("SliceIndex")) =>
            {
                i.attrs
                    .retain(|attr| attr.path().segments[0].ident != "rapx");
                implementation = Some(i);
            }
            _ => {}
        }
    }
    (declaration.unwrap(), implementation.unwrap())
}

#[test]
fn same_contract_and_body_in_rapx_and_kani() {
    assert_eq!(
        example("demo/rapx/src/lib.rs"),
        example("tests/kani/proof.rs")
    );
}
