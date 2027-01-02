//! Procedural macros for RAPx contract definitions.
//!
//! The `tag!` macro serializes a named compound contract into a
//! `#[rapx::def_property("...")]` tool attribute that the RAPx verifier reads
//! from the crate's MIR/HIR metadata.
//!
//! Import `tag!` through `safety_tags::tag` in an annotated crate.
//! Register the selected tool (`rapx` by default or `safety`) on nightly Rust.
//!
//! Compound tags serialize expressions for the verifier. A concrete Rust
//! parameter type selects a Rust predicate whose body is checked by rustc.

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
///
/// With concrete Rust parameters and an explicit boolean return type,
/// e.g. `tag!(Positive(value: usize) -> bool { value > 0 });`, the macro emits
/// a private predicate function for RAPx to analyze. Declare it alongside
/// the struct or in its inherent impl. The name must begin with a capital letter.
/// Module-level predicates can declare type parameters inferred from the fields.
#[proc_macro]
pub fn tag(input: TokenStream) -> TokenStream {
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
    match rust_tag::expand(&tool, &source) {
        Ok(Some(item)) => return item.into(),
        Ok(None) => {}
        Err(error) => return error.into_compile_error().into(),
    }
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
mod requires;
mod rust_tag;

/// Generate the tag registry and typed operand views from the same declarations.
#[doc(hidden)]
#[proc_macro]
pub fn define_properties(input: TokenStream) -> TokenStream {
    check_requests::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Compile the built-in safety-tags catalog. Crate authors use [`tag!`].
#[doc(hidden)]
#[proc_macro]
pub fn define_compounds(input: TokenStream) -> TokenStream {
    compound::catalog(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[cfg(test)]
mod tests;

/// Declare a precondition for RAPx and Kani.
///
/// Stack one attribute per condition. Supported forms are `Align::<T>(p)`,
/// `Align(p)`, `Null(p)`, `NonNull(p)`, `Size::<T>(bytes)`, `ZST::<T>()`, `NonZST::<T>()`,
/// `ValidNum(condition, ...)` and `ValidSimdMask(mask)`. Kani builds expand each
/// attribute to a function contract and need `-Z function-contracts`.
/// Comparisons may omit `ValidNum`, as in `requires(n > 0, n <= limit)`.
/// Other builds emit `#[safety::requires(...)]` and require the nightly
/// `register_tool(safety)` declaration. No runtime check is inserted.
#[proc_macro_attribute]
pub fn requires(attr: TokenStream, item: TokenStream) -> TokenStream {
    requires::expand(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
