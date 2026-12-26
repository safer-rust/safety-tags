//! Check is_in_bounds with Kani.
#[path = "../common/mod.rs"]
mod common;

use quote::ToTokens;

fn main() {
    let input = syn::parse_quote! {
        #[safety::requires(ValidNum(len > 0))]
        #[safety::ensures(IndexInBound(index, len) if return)]
        pub fn is_in_bounds(index: &usize, len: usize) -> bool {
            *index <= len - 1
        }
    };

    let common::Example {
        function,
        requires,
        ensures,
    } = common::example(input);
    let name = &function.sig.ident;
    let source = function.to_token_stream();
    println!(
        r#"{source}

#[kani::proof]
fn check_is_in_bounds() {{
    let (value, len): (usize, usize) = kani::any();
    let index = &value;
    kani::assume({requires});
    let result = {name}(index, len);
    assert!({ensures});
}}"#
    );
}
