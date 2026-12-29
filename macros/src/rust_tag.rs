//! A concrete Rust signature opts into rustc type checking of the body.
//! The legacy argument roles are reserved for the compound grammar.
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{FnArg, Ident, ItemFn, ReturnType, Type};

fn is_compound_role(arg: &FnArg) -> bool {
    let FnArg::Typed(arg) = arg else {
        return false;
    };
    let Type::Path(ty) = &*arg.ty else {
        return false;
    };
    ["Ptr", "Expr", "Ty", "Ident"]
        .iter()
        .any(|role| ty.path.is_ident(role))
}

pub(super) fn expand(tool: &Ident, source: &TokenStream) -> syn::Result<Option<TokenStream>> {
    let Ok(mut item) = syn::parse2::<ItemFn>(quote!(fn #source)) else {
        return Ok(None);
    };
    let sig = &mut item.sig;
    if sig.inputs.is_empty() || sig.inputs.iter().any(is_compound_role) {
        return Ok(None);
    }
    let name = sig.ident.clone();
    if !name.to_string().starts_with(char::is_uppercase) {
        return Err(syn::Error::new_spanned(
            name,
            "a Rust tag must start with an uppercase letter",
        ));
    }
    if sig.inputs.len() > 1 && sig.receiver().is_some() {
        return Err(syn::Error::new_spanned(
            sig,
            "use either &self alone or a list of field parameters",
        ));
    }
    if sig
        .generics
        .params
        .iter()
        .any(|p| !matches!(p, syn::GenericParam::Type(_)))
    {
        return Err(syn::Error::new_spanned(
            sig,
            "Rust tags support only type parameters",
        ));
    }
    if !matches!(&sig.output, ReturnType::Type(_, ty) if matches!(&**ty, Type::Path(path) if path.path.is_ident("bool")))
    {
        return Err(syn::Error::new_spanned(
            sig,
            "expected a Rust tag returning bool",
        ));
    }
    sig.ident = format_ident!("__rapx_tag_{}", name);
    Ok(Some(quote! {
        #[#tool::tag(#name)]
        #[allow(dead_code, non_snake_case)]
        #item
    }))
}
