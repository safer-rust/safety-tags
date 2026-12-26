//! Procedural macros for RAPx contract definitions.
//!
//! The `pred!` macro serializes a named compound contract into a
//! `#[rapx::def_property("...")]` tool attribute that the RAPx verifier reads
//! from the crate's MIR/HIR metadata.
//!
//! Import `pred!` through `safety_tags::pred` in an annotated crate.
//! Register the selected tool (`rapx` by default or `safety`) on nightly Rust.
//!
//! The body is a boolean combination of the primitive safety properties
//! (`NonNull`, `Align`, `Allocated`, ...) and other compound properties.  The
//! expression is *not* compiled as Rust — it is serialized into a string that
//! the verifier expands at analysis time.

use proc_macro::TokenStream;
use quote::quote;

/// Check the syntax and serialize a `Name(params) { body }` contract block into a
/// `#[rapx::def_property]` tool attribute carrying the block's source text.
/// Prefix the name with `safety::` to emit `#[safety::def_property]` instead.
/// An unqualified name keeps the original `rapx` namespace.
///
/// An optional `-> bool` follows the parameter list. Trailing `Expr` parameters
/// can have unsuffixed nonnegative integer defaults. Immutable `let` bindings
/// before the final predicate expand in declaration order.
#[proc_macro]
pub fn pred(input: TokenStream) -> TokenStream {
    use syn::{Ident, Token, parse::ParseStream};
    let parse = |input: ParseStream<'_>| {
        let tool = if input.peek(Ident) && input.peek2(Token![::]) {
            let tool = input.parse::<Ident>()?;
            if !safety_tags_syntax::is_contract_tool(&tool) {
                return Err(syn::Error::new(tool.span(), "expected safety or rapx"));
            }
            input.parse::<Token![::]>()?;
            tool
        } else {
            syn::parse_quote!(rapx)
        };
        Ok((tool, input.parse::<proc_macro2::TokenStream>()?))
    };
    let (tool, source) = syn::parse_macro_input!(input with parse);
    let def_str = source.to_string();
    if let Err(error) = compound::declarations(source) {
        return error.into_compile_error().into();
    }
    quote! {
        #[#tool::def_property(#def_str)]
        const _: () = ();
    }
    .into()
}

mod check_requests;
mod compound;

/// Generate typed host-facing operand views from marked property declarations.
#[doc(hidden)]
#[proc_macro]
pub fn define_check_requests(input: TokenStream) -> TokenStream {
    check_requests::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Compile the built-in safety-tags catalog. Crate authors use [`pred!`].
#[doc(hidden)]
#[proc_macro]
pub fn define_compounds(input: TokenStream) -> TokenStream {
    compound::catalog(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[cfg(test)]
mod tests;
