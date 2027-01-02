//! Generate the property registry and typed views from a single set of signatures.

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
    signature: String,
    roles: Vec<Ident>,
    params: Vec<Parameter>,
    lowered: bool,
    infer_pointee: bool,
    check_links: String,
    variant: Option<Ident>,
    tag: Ident,
}

impl Parse for Form {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let signature = input.fork();
        let kind: Ident = input.parse()?;
        let lifetime = input.peek(Token![<]) && input.peek2(syn::Lifetime);
        let types = if lifetime {
            input.parse::<Token![<]>()?;
            input.parse::<syn::Lifetime>()?;
            input.parse::<Token![>]>()?;
            Vec::new()
        } else {
            safety_tags_syntax::type_params(input)?
        };
        let operands;
        parenthesized!(operands in input);
        let mut params = Vec::<Parameter>::new();
        let mut infer_pointee = false;
        while !operands.is_empty() {
            let name = operands.parse()?;
            operands.parse::<Token![:]>()?;
            let role: Ident = operands.parse()?;
            if role == "Ty" || role == "Lifetime" {
                return Err(syn::Error::new(
                    role.span(),
                    "declare type and lifetime parameters in <...>",
                ));
            }
            let default = if operands.parse::<Option<Token![=]>>()?.is_some() {
                Some(operands.parse::<Lit>()?)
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
        // The verifier stores generic arguments after the leading targets.
        let slot = params.iter().take_while(|p| p.role == "Target").count();
        if lifetime {
            params.insert(
                slot,
                Parameter {
                    name: syn::parse_quote!(lifetime),
                    role: syn::parse_quote!(Lifetime),
                    default: None,
                    variadic: false,
                },
            );
        }
        for (i, (name, source)) in types.into_iter().enumerate() {
            if let Some(source) = source {
                if slot != 1 || i != 0 || params[0].name != source {
                    return Err(syn::Error::new(
                        source.span(),
                        "expected pointee(first_target)",
                    ));
                }
                infer_pointee = true;
            }
            params.insert(
                slot + i,
                Parameter {
                    name,
                    role: syn::parse_quote!(Ty),
                    default: None,
                    variadic: false,
                },
            );
        }
        let mut tokens = TokenStream::new();
        while !signature.peek(Token![:]) {
            tokens.extend([signature.parse::<proc_macro2::TokenTree>()?]);
        }
        let signature = tokens
            .to_string()
            .replace(" < ", "<")
            .replace(" >", ">")
            .replace(" (", "(")
            .replace(" :", ":")
            .replace(" ,", ",");
        input.parse::<Token![:]>()?;
        let mut roles = vec![input.parse::<Ident>()?];
        while input.parse::<Option<Token![|]>>()?.is_some() {
            roles.push(input.parse()?);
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
        let check_link = |input: ParseStream<'_>| -> Result<String> {
            let tag: Ident = input.parse()?;
            if tag != kind {
                return Err(syn::Error::new(
                    tag.span(),
                    "check must belong to the declared tag",
                ));
            }
            input.parse::<Token![::]>()?;
            let method: Ident = input.parse()?;
            Ok(format!("[`{tag}::{method}`]"))
        };
        let check_links = if input.peek(syn::token::Bracket) {
            let checks;
            bracketed!(checks in input);
            let mut links = vec![check_link(&checks)?];
            while !checks.is_empty() {
                checks.parse::<Token![,]>()?;
                if checks.is_empty() {
                    break;
                }
                links.push(check_link(&checks)?);
            }
            links.join(", ")
        } else {
            check_link(input)?
        };
        let variant = if input.peek(Token![as]) {
            input.parse::<Token![as]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        input.parse::<Token![;]>()?;
        Ok(Self {
            signature,
            roles,
            params,
            lowered,
            infer_pointee,
            check_links,
            variant,
            tag: kind,
        })
    }
}

struct Declaration {
    docs: Vec<syn::Attribute>,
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
            let docs = input.call(syn::Attribute::parse_outer)?;
            if docs.is_empty() {
                return Err(input.error("expected a documented tag declaration"));
            }
            let mut forms = vec![input.parse::<Form>()?];
            while !input.is_empty() && !input.peek(Token![#]) {
                let form: Form = input.parse()?;
                if form.tag != forms[0].tag || form.roles != forms[0].roles {
                    return Err(syn::Error::new(
                        form.tag.span(),
                        "overloads must share a tag and roles",
                    ));
                }
                forms.push(form);
            }
            declarations.push(Declaration { docs, forms });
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
    let mut kinds = Vec::new();
    let mut markers = Vec::new();
    let mut specs = Vec::new();
    let mut contract_roles = Vec::new();
    let mut variadics = Vec::new();
    let mut defaults = Vec::new();

    for Declaration { docs, forms } in catalog.declarations {
        let kind = &forms[0].tag;
        let roles: Vec<_> = forms[0]
            .roles
            .iter()
            .map(|r| {
                if r == "Option" {
                    quote!(ContractKind::Option_)
                } else {
                    quote!(ContractKind::#r)
                }
            })
            .collect();
        let role = &roles[0];
        let role_names = forms[0]
            .roles
            .iter()
            .map(Ident::to_string)
            .collect::<Vec<_>>()
            .join(" | ");
        let mut signatures = Vec::new();
        let mut shapes = Vec::new();
        let mut names = Vec::new();
        let mut lowerings = Vec::new();
        for form in &forms {
            let signature = &form.signature;
            let checks = &form.check_links;
            signatures.push(quote!(#[doc = concat!("\n\n`", #signature, "` → ", #checks)]));
            let operands = form.params.iter().map(|p| {
                let role = &p.role;
                let name = p.name.to_string();
                if role == "Bool" {
                    quote!(ArgKind::Bool(#name))
                } else {
                    quote!(ArgKind::#role)
                }
            });
            let shape = quote!([#(#operands),*]);
            if form.params.last().is_some_and(|p| p.variadic) {
                variadics.push(quote!((Self::#kind, #shape) => true,));
            }
            let mut has_default = false;
            for (i, p) in form.params.iter().enumerate() {
                if let Some(value) = &p.default {
                    if has_default {
                        return Err(syn::Error::new(
                            p.name.span(),
                            "only one value default per form",
                        ));
                    }
                    has_default = true;
                    let role = &p.role;
                    defaults.push(quote!((Self::#kind, #shape) => Some((#i, signature::DefaultArg::#role(#value))),));
                }
            }
            let params = form.params.iter().map(|p| p.name.to_string());
            names.push(quote!(&[#(#params),*]));
            shapes.push(quote!(&#shape));
            lowerings.push(if form.lowered {
                quote!(Some(signature::FormLowering::IndexAccess))
            } else {
                quote!(None)
            });
        }
        kinds.push(quote!(#(#docs)* #(#signatures)* #[doc = concat!("\n\nRoles: `", #role_names, "`")] #kind,));
        markers.push(quote!(#(#docs)* #(#signatures)* pub struct #kind;));
        contract_roles.push(quote!(Self::#kind => &[#(#roles),*],));
        specs.push(quote!(PropertySpec {
            tag: stringify!(#kind), kind: PropertyKind::#kind,
            forms: &[#(#shapes),*], parameter_names: &[#(#names),*],
            lowerings: &[#(#lowerings),*], contract_kind: #role,
        }));

        if forms.iter().any(|form| form.infer_pointee) {
            inferred.push(kind.clone());
        }
        let args_type = format_ident!("{}Args", kind);
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for (index, form) in forms.iter().enumerate() {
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
            let checks = &canonical.check_links;
            if forms.iter().any(|form| form.lowered != canonical.lowered) {
                return Err(syn::Error::new(
                    view_type.span(),
                    "a shared view requires the same lowering",
                ));
            }
            if let Some(view) = view {
                form_variants.push(quote! {
                    #[doc = concat!("See ", #checks, ".")]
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
                #[doc = concat!("Bound operands for [`", stringify!(#kind), "`]. See ", #checks, ".")]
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
        /// Contract predicates and additional forms used by the shared IR.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum PropertyKind {
            #(#kinds)*
            /// Unresolved or missing contract.
            Unknown,
            /// Equality of memory ranges with a loop-entry snapshot.
            LoopEntryRangeEq,
            /// Disjointness of the initialized prefix of a reference array.
            NonOverlapPrefix,
        }
        #(#markers)*
        /// Property signatures in verifier operand order.
        pub static SPECS: &[PropertySpec] = &[#(#specs),*];
        impl PropertyKind {
            /// Roles accepted by this tag.
            pub const fn contract_roles(self) -> &'static [ContractKind] {
                match self {
                    #(#contract_roles)*
                    Self::Unknown => &[ContractKind::Precond],
                    Self::LoopEntryRangeEq | Self::NonOverlapPrefix => &[],
                }
            }
            pub(crate) fn is_variadic(self, form: &[ArgKind]) -> bool {
                match (self, form) { #(#variadics)* _ => false }
            }
            pub(crate) fn default_arg(self, form: &[ArgKind]) -> Option<(usize, signature::DefaultArg)> {
                match (self, form) { #(#defaults)* _ => None }
            }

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
