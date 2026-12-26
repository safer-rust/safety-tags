//! Verify is_in_bounds with native Verus contracts.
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
    let name = function.sig.ident;
    let inputs = function.sig.inputs.to_token_stream();
    let syn::ReturnType::Type(_, ty) = function.sig.output else {
        panic!("expected a return type")
    };
    let output = ty.to_token_stream();
    let body = function.block.to_token_stream();
    println!(
        r#"use vstd::prelude::*;
verus! {{
    fn {name}({inputs}) -> (result: {output})
        requires {requires},
        ensures {ensures},
    {body}
}}
fn main() {{}}"#
    );
}
