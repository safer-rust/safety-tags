//! Generate typed views for declared safety properties.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Ident, Lit, Result, Token, bracketed, parenthesized,
    parse::{Parse, ParseStream},
};

struct Parameter {
    name: Ident,
    role: Ident,
    default: Option<Lit>,
    variadic: bool,
}

struct Form {
    params: Vec<Parameter>,
    lowered: bool,
    infer_pointee: bool,
    method: Ident,
    variant: Option<Ident>,
    tag: Ident,
}

impl Parse for Form {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let operands;
        parenthesized!(operands in input);
        let mut params = Vec::<Parameter>::new();
        let mut infer_pointee = false;
        while !operands.is_empty() {
            let name = operands.parse()?;
            operands.parse::<Token![:]>()?;
            let role: Ident = operands.parse()?;
            let default = if operands.peek(Token![=]) {
                operands.parse::<Token![=]>()?;
                if role == "Ty" {
                    let function: Ident = operands.parse()?;
                    let args;
                    parenthesized!(args in operands);
                    let source: Ident = args.parse()?;
                    if function != "pointee"
                        || !args.is_empty()
                        || !matches!(params.as_slice(), [p] if p.role == "Target" && p.name == source)
                    {
                        return Err(syn::Error::new(
                            function.span(),
                            "expected pointee(first_target) on the second parameter",
                        ));
                    }
                    // The bound view always carries the resolved type.
                    infer_pointee = true;
                    None
                } else {
                    Some(operands.parse::<Lit>()?)
                }
            } else {
                None
            };
            if !operands.is_empty() {
                operands.parse::<Token![,]>()?;
            }
            let variadic = operands.peek(Token![...]);
            if variadic {
                operands.parse::<Token![...]>()?;
                if !operands.is_empty() || default.is_some() {
                    return Err(operands.error("a variadic operand must be last and required"));
                }
            }
            params.push(Parameter {
                name,
                role,
                default,
                variadic,
            });
        }
        let lowered = input.peek(syn::token::Bracket);
        if lowered {
            let lowering;
            bracketed!(lowering in input);
            let name: Ident = lowering.parse()?;
            if name != "index_access" || !lowering.is_empty() {
                return Err(lowering.error("expected index_access"));
            }
            if !matches!(params.as_slice(), [first, second]
                if first.role == "Target" && second.role == "Expr")
            {
                return Err(syn::Error::new(
                    name.span(),
                    "index_access requires (slice: Target, index: Expr)",
                ));
            }
        }
        input.parse::<Token![=>]>()?;
        let tag: Ident = input.parse()?;
        input.parse::<Token![::]>()?;
        let method: Ident = input.parse()?;
        let variant = if input.peek(Token![as]) {
            input.parse::<Token![as]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        input.parse::<Token![;]>()?;
        Ok(Self {
            params,
            lowered,
            infer_pointee,
            method,
            variant,
            tag,
        })
    }
}

struct Declaration {
    kind: Ident,
    forms: Vec<Form>,
}

struct Catalog {
    declarations: Vec<Declaration>,
}

fn operand_binding(
    parameter: &Parameter,
    lowered: bool,
) -> Result<(Ident, TokenStream, TokenStream)> {
    let source_name = parameter.name.to_string();
    let field = format_ident!("{}", source_name.to_lowercase());
    let (field_type, getter) = match parameter.role.to_string().as_str() {
        "Target" if lowered => (
            quote!(&'a crate::ir::ContractExpr<T, D>),
            quote!(named.expr(#source_name)),
        ),
        "Target" => (
            quote!(&'a crate::ir::PropertyArg<T, D, R>),
            quote!(named.get(#source_name)),
        ),
        "Expr" if parameter.variadic => (
            quote!(&'a [crate::ir::NumericPredicate<T, D>]),
            quote!(named.predicates(#source_name)),
        ),
        "Expr" => (
            quote!(&'a crate::ir::ContractExpr<T, D>),
            quote!(named.expr(#source_name)),
        ),
        "Lifetime" => (
            quote!(LifetimeArg<'a, R>),
            quote!(named.lifetime(#source_name)),
        ),
        "Ty" => (quote!(T), quote!(named.ty(#source_name).copied())),
        "Bool" => (quote!(bool), quote!(named.boolean(#source_name))),
        "Ident" if parameter.variadic => (quote!(Vec<&'a str>), quote!(named.idents(#source_name))),
        "Ident" => (quote!(&'a str), quote!(named.ident(#source_name))),
        _ => {
            return Err(syn::Error::new(
                parameter.role.span(),
                "no typed check operand for this role",
            ));
        }
    };
    Ok((field, field_type, getter))
}

impl Parse for Catalog {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mut declarations = Vec::new();
        while !input.is_empty() {
            let kind: Ident = input.parse()?;
            let forms_input;
            bracketed!(forms_input in input);
            let mut forms = Vec::new();
            while !forms_input.is_empty() {
                forms.push(forms_input.parse::<Form>()?);
            }
            input.parse::<Token![;]>()?;
            if !forms.is_empty() {
                declarations.push(Declaration { kind, forms });
            }
        }
        Ok(Self { declarations })
    }
}

pub(super) fn expand(input: TokenStream) -> Result<TokenStream> {
    let catalog: Catalog = syn::parse2(input)?;
    let mut views = Vec::new();
    let mut variants = Vec::new();
    let mut routes = Vec::new();
    let mut inferred = Vec::new();

    for Declaration { kind, forms } in catalog.declarations {
        if forms.iter().any(|form| form.infer_pointee) {
            inferred.push(kind.clone());
        }
        let args_type = format_ident!("{}Args", kind);
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (index, form) in forms.iter().enumerate() {
            if form.tag != kind {
                return Err(syn::Error::new(
                    form.tag.span(),
                    "check must belong to the declared tag",
                ));
            }
            let variant = form.variant.clone();
            groups.entry(variant).or_default().push((index, form));
        }
        let named_views = !groups.contains_key(&None);
        if !named_views && groups.len() > 1 {
            return Err(syn::Error::new(
                kind.span(),
                "each overload needs a named variant",
            ));
        }
        let mut form_variants = Vec::new();
        let mut form_routes = Vec::new();
        for (view, group) in groups {
            let view = view.as_ref();
            let forms: Vec<_> = group.iter().map(|(_, form)| *form).collect();
            let canonical = forms.iter().max_by_key(|form| form.params.len()).unwrap();

            let view_type = match view {
                Some(name) => format_ident!("{}{}Args", kind, name),
                None => args_type.clone(),
            };
            let method = &canonical.method;
            if forms.iter().any(|form| form.lowered != canonical.lowered) {
                return Err(syn::Error::new(
                    view_type.span(),
                    "a shared view requires the same lowering",
                ));
            }
            if let Some(view) = view {
                form_variants.push(quote! {
                    #[doc = concat!("See [`", stringify!(#kind), "::", stringify!(#method), "`].")]
                    #view(#view_type<'a, T, D, R>)
                });
            }
            let mut fields = Vec::new();
            let mut bindings = Vec::new();
            let mut initializers = Vec::new();
            let mut names = BTreeMap::new();
            if canonical.lowered || !canonical.params.iter().any(|p| p.role == "Target") {
                fields.push(quote!(__types: std::marker::PhantomData<(&'a T, &'a D, &'a R)>));
                initializers.push(quote!(__types: std::marker::PhantomData));
            }

            for parameter in &canonical.params {
                let source_name = parameter.name.to_string();
                if names.insert(source_name.clone(), ()).is_some() {
                    return Err(syn::Error::new(
                        parameter.name.span(),
                        "duplicate parameter",
                    ));
                }
                let (field, field_type, getter) = operand_binding(parameter, canonical.lowered)?;
                let mut optional = false;
                let mut declared_default = None;
                for form in &forms {
                    match form.params.iter().find(|p| p.name == parameter.name) {
                        Some(p) if p.role == parameter.role => {
                            if let Some(default) = &p.default {
                                if declared_default.is_some_and(|old| old != default) {
                                    return Err(syn::Error::new(
                                        p.name.span(),
                                        "conflicting defaults",
                                    ));
                                }
                                declared_default = Some(default);
                                optional |= matches!(default, Lit::Int(_));
                            }
                        }
                        Some(p) => {
                            return Err(syn::Error::new(p.role.span(), "parameter changes role"));
                        }
                        None => optional = true,
                    }
                }
                if optional {
                    fields.push(quote!(pub #field: Option<#field_type>));
                    bindings.push(quote!(let #field = #getter;));
                } else {
                    fields.push(quote!(pub #field: #field_type));
                    bindings.push(quote!(let #field = #getter?;));
                }
                initializers.push(quote!(#field));
                if matches!(declared_default, Some(Lit::Int(_))) {
                    let default_field = format_ident!("{}_default", field);
                    fields.push(quote!(pub #default_field: u64));
                    bindings.push(quote!(let #default_field = named.default_expr(#source_name)?;));
                    initializers.push(quote!(#default_field));
                }
            }
            for form in &forms {
                for parameter in &form.params {
                    if !names.contains_key(&parameter.name.to_string()) {
                        return Err(syn::Error::new(
                            parameter.name.span(),
                            "parameter missing from longest form",
                        ));
                    }
                }
            }
            views.push(quote! {
                #[doc = concat!("Bound operands for [`", stringify!(#kind), "`]. See [`", stringify!(#kind), "::", stringify!(#method), "`].")]
                pub struct #view_type<'a, T, D, R> {
                    #(#fields,)*
                }
            });
            let indexes = group.iter().map(|(index, _)| index);
            let value = quote!(#view_type { #(#initializers,)* });
            let result = match view {
                Some(view) => quote!(#args_type::#view(#value)),
                None => value,
            };
            form_routes.push(quote! {
                #(#indexes)|* => {
                    #(#bindings)*
                    Some(#result)
                }
            });
        }
        if named_views {
            views.push(quote! {
                #[doc = concat!("Selected signature of [`", stringify!(#kind), "`].")]
                pub enum #args_type<'a, T, D, R> {
                    #(#form_variants,)*
                }
            });
        }
        views.push(quote! {
            impl #kind {
                /// Bind a matching atomic property. Reject missing or ambiguous operands.
                pub fn from_property<T: Copy, D, R>(
                    property: &crate::ir::Property<T, D, R>,
                ) -> Option<#args_type<'_, T, D, R>> {
                    let spec = SPECS.iter().find(|spec| spec.kind == PropertyKind::#kind)?;
                    let named = spec.bind_args(property)?;
                    match named.form_index() {
                        #(#form_routes,)*
                        _ => None,
                    }
                }
            }

        });
        variants.push(quote!(#kind(#args_type<'a, T, D, R>)));
        routes.push(quote! {
            PropertyKind::#kind => Some(Self::#kind(#kind::from_property(property)?))
        });
    }

    Ok(quote! {
        impl PropertyKind {
            /// Whether the signature binder should infer an omitted second argument.
            pub(crate) const fn infer_pointee(self) -> bool {
                match self {
                    #(Self::#inferred => true,)*
                    _ => false,
                }
            }
        }

        #(#views)*

        /// Bound operands for one atom of an expanded property.
        /// Use [`crate::ir::Property::check`] for Rust predicates or
        /// [`crate::ir::Property::check_using`] to combine symbolic conditions.
        pub enum CheckRequest<'a, T, D, R> {
            #(#variants,)*
        }

        impl<'a, T: Copy, D, R> CheckRequest<'a, T, D, R> {
            /// Return `None` for compound properties, unsupported tags or invalid operands.
            pub fn from_property(property: &'a crate::ir::Property<T, D, R>) -> Option<Self> {
                let crate::ir::Property::Atom(atom) = property else { return None };
                match atom.kind {
                    #(#routes,)*
                    _ => None,
                }
            }

        }
    })
}
