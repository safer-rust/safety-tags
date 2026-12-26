use proc_macro::TokenStream;
use quote::quote;
use safety_tags_example_common::bind;

/// Attach the same contract to the function as a native Verus specification.
#[proc_macro_attribute]
pub fn contract(_: TokenStream, item: TokenStream) -> TokenStream {
    let (function, requires, ensures) = bind(syn::parse_macro_input!(item as syn::ItemFn));
    quote! {
        #[verus_spec(result => requires #requires, ensures #ensures,)]
        #function
    }
    .into()
}
