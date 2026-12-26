//! Verify examples/common/is_in_bounds.rs with native Verus contracts.
#[path = "../common/mod.rs"]
mod common;

use quote::ToTokens;

fn main() {
    let common::Example {
        function,
        requires,
        ensures,
    } = common::example(include_str!("../common/is_in_bounds.rs"));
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
