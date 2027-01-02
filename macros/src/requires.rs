use proc_macro2::TokenStream;
use quote::quote;
use syn::{Expr, Ident, Token, Type, parenthesized, parse::ParseStream};

fn valid_num(args: ParseStream<'_>, allow_interval: bool) -> syn::Result<TokenStream> {
    use safety_tags_syntax::numeric::{RelOp, condition, interval};
    use syn::punctuated::Punctuated;

    let terms = Punctuated::<Expr, Token![,]>::parse_separated_nonempty(args)?;
    let terms = terms.into_iter().collect::<Vec<_>>();
    if allow_interval
        && let [value, range] = terms.as_slice()
        && let Some(bounds) = interval(range)
    {
        // Bind the operand once without shadowing names in either bound.
        let name = Ident::new("__value", proc_macro2::Span::mixed_site());
        let mut checks = Vec::new();
        if let Some((lo, op)) = bounds.lower {
            checks.push(match op {
                RelOp::Le => quote!((#lo) <= #name),
                RelOp::Lt => quote!((#lo) < #name),
                _ => return Err(args.error("invalid lower bound")),
            });
        }
        if let Some((hi, op)) = bounds.upper {
            checks.push(match op {
                RelOp::Le => quote!(#name <= (#hi)),
                RelOp::Lt => quote!(#name < (#hi)),
                _ => return Err(args.error("invalid upper bound")),
            });
        }
        return Ok(quote!({ let #name = #value; #(#checks)&&* }));
    }
    for term in &terms {
        condition(term)?;
    }
    Ok(quote!(#((#terms))&&*))
}

fn predicate(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    if let Ok(first) = input.fork().parse::<Expr>()
        && safety_tags_syntax::numeric::condition(&first).is_ok()
    {
        return valid_num(input, false);
    }
    let tag: Ident = input.parse()?;
    let ty = if input.peek(Token![::]) {
        input.parse::<Token![::]>()?;
        input.parse::<Token![<]>()?;
        let ty = input.parse::<Type>()?;
        input.parse::<Option<Token![,]>>()?;
        input.parse::<Token![>]>()?;
        Some(ty)
    } else {
        None
    };
    let args;
    parenthesized!(args in input);
    let check = match (tag.to_string().as_str(), ty) {
        ("Size", Some(ty)) => {
            let bytes: Expr = args.parse()?;
            quote! { ::safety_tags::spec::Size::check::<#ty>(#bytes) }
        }
        ("ZST" | "NonZST", Some(ty)) => quote! { ::safety_tags::spec::#tag::check::<#ty>() },
        ("ValidNum", None) => valid_num(&args, true)?,
        ("ValidSimdMask", None) => {
            let mask: Expr = args.parse()?;
            quote! { ::safety_tags::spec::ValidSimdMask::check(&(#mask)) }
        }
        ("Align", None | Some(Type::Infer(_))) => {
            let p: Expr = args.parse()?;
            quote! { (#p).is_aligned() }
        }
        ("Align", Some(ty)) => {
            let p: Expr = args.parse()?;
            quote! { ::safety_tags::spec::Align::check::<#ty>(#p) }
        }
        ("Null" | "NonNull", None) => {
            let p: Expr = args.parse()?;
            quote! { ::safety_tags::spec::#tag::check(#p) }
        }
        _ => {
            return Err(syn::Error::new(
                tag.span(),
                "unsupported safety tag or type arguments in Kani precondition",
            ));
        }
    };
    if !args.is_empty() {
        return Err(args.error("unexpected safety tag argument"));
    }
    Ok(check)
}

pub(super) fn expand(attr: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    use syn::parse::Parser;
    let check = predicate.parse2(attr.clone())?;
    Ok(quote! {
        #[cfg_attr(not(kani), safety::requires(#attr))]
        #[cfg_attr(kani, kani::requires(#check))]
        #item
    })
}
