use proc_macro::TokenStream;
use quote::quote;
use safety_tags_example_common::{Allocated, IndexInBound, Init, NonOverlap, bind};

/// Attach the same contract to the function as a native Verus specification.
#[proc_macro_attribute]
pub fn contract(_: TokenStream, item: TokenStream) -> TokenStream {
    let (function, requires, ensures) = bind(
        syn::parse_macro_input!(item as syn::ItemFn),
        IndexInBound::index_expr,
    );
    quote! {
        #[verus_spec(result => requires #requires, ensures #ensures,)]
        #function
    }
    .into()
}

// Expose the generated expressions for already resolved operands.
macro_rules! predicate {
    ($name:ident($($arg:ident),+) => $predicate:path) => {
        #[proc_macro]
        pub fn $name(input: TokenStream) -> TokenStream {
            type Args = syn::punctuated::Punctuated<syn::Expr, syn::Token![,]>;
            let args = syn::parse_macro_input!(input with Args::parse_terminated);
            let args: Vec<_> = args.into_iter().collect();
            let [$($arg),+] = args.as_slice() else {
                return quote!(compile_error!(stringify!($name($($arg),+)))).into();
            };
            let check = $predicate($($arg),+);
            quote!(#check).into()
        }
    };
}

predicate!(allocated_interval(base, start, end, limit) => Allocated::interval_expr);
predicate!(initialized_prefix(len, count, initialized) => Init::prefix_bounds_expr);
predicate!(disjoint_bytes(a, end_a, b, end_b) => NonOverlap::intervals_expr);
predicate!(indices_overlap(a, end_a, b, end_b) => NonOverlap::indices_overlap_expr);
