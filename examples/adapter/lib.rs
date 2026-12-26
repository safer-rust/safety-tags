//! Example-only adapter for the annotated index check.
mod contract;
mod logic;

use proc_macro::TokenStream;
use quote::quote;

/// Expose the function's safety tags as predicates for the proof harness.
#[proc_macro_attribute]
pub fn kani_contract(_: TokenStream, item: TokenStream) -> TokenStream {
    let (function, requires, ensures) = bind(syn::parse_macro_input!(item as syn::ItemFn));
    let name = &function.sig.ident;
    let inputs = &function.sig.inputs;
    quote! {
        #function

        #[allow(unused_variables)]
        pub mod #name {
            pub fn requires(#inputs) -> bool { #requires }
            pub fn ensures(#inputs, result: bool) -> bool { #ensures }
        }
    }
    .into()
}

/// Attach the same contract to the function as a native Verus specification.
#[proc_macro_attribute]
pub fn verus_contract(_: TokenStream, item: TokenStream) -> TokenStream {
    let (function, requires, ensures) = bind(syn::parse_macro_input!(item as syn::ItemFn));
    quote! {
        #[verus_spec(result => requires #requires, ensures #ensures,)]
        #function
    }
    .into()
}

fn bind(mut function: syn::ItemFn) -> (syn::ItemFn, syn::Expr, syn::Expr) {
    let requires = contract::condition(&function, "requires");
    let ensures = contract::condition(&function, "ensures");
    function
        .attrs
        .retain(|attr| attr.path().segments[0].ident != "safety");
    (function, requires, ensures)
}
