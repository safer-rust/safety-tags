use proc_macro::TokenStream;
use quote::quote;
use safety_tags_example_common::bind;

/// Expose the function's safety tags as predicates for the proof harness.
#[proc_macro_attribute]
pub fn contract(_: TokenStream, item: TokenStream) -> TokenStream {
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
