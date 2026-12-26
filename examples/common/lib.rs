//! Bind the index example’s safety tags for both verification tools.
mod contract;
mod logic;

pub fn bind(mut function: syn::ItemFn) -> (syn::ItemFn, syn::Expr, syn::Expr) {
    let requires = contract::condition(&function, "requires");
    let ensures = contract::condition(&function, "ensures");
    function
        .attrs
        .retain(|attr| attr.path().segments[0].ident != "safety");
    (function, requires, ensures)
}
