//! Parsing utilities for contract attributes under `safety` or `rapx`.
//!
//! Parses raw `#[rapx::<name>(...)]` attributes (`requires` / `hazard` / `option` / `invariant` /
//! `ensures`) and the scoped paths of loop annotations.
//!
//! The supported shape is:
//!
//! ```text
//! #[rapx::<name>(property_call if condition, kind = "...")]
//! ```
//!
//! where `kind = "..."` (a string literal) applies to the property in the same
//! attribute. `if ...` is only valid in `ensures`: the property is promised
//! if an entry property holds or a return value matches a boolean or variant guard.

pub mod compound;
pub mod expression;
pub mod loops;

use syn::{
    Expr, Lit, Result as SynResult, Token,
    parse::{Parse, ParseStream},
};

/// The raw syntactic form of a property call `tag(arg0, arg1, ...)` parsed
/// from an attribute — the *unevaluated* stage, before semantic resolution
/// into a bound property.
#[derive(Debug, Clone)]
pub struct AttrProperty {
    /// The property name extracted from the call target.
    pub tag: String,
    /// The positional arguments passed to the property call.
    pub args: Vec<Expr>,
    /// Optional `kind` metadata associated with this property.
    pub kind: Option<String>,
    /// Optional premise from `if ...` in an `ensures` attribute.
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone)]
pub enum Condition<P = Box<AttrProperty>, E = P> {
    Entry(P),
    /// The opposite variant discharges the guarantee at function exit.
    Exit(E),
    Return(bool),
}

/// Variant queries on arguments are entry premises. A return query is an
/// exit implication, so its first alternative checks the opposite variant.
pub(crate) fn variant_guard(expr: &Expr) -> Option<(&Expr, &'static str, bool)> {
    let Expr::MethodCall(call) = unparen(expr) else {
        return None;
    };
    if !call.args.is_empty() || call.turbofish.is_some() {
        return None;
    }
    let receiver = unparen(&call.receiver);
    let mut root = receiver;
    while let Expr::Field(field) = root {
        root = unparen(&field.base);
    }
    let exit = match root {
        Expr::Return(r) if r.expr.is_none() => true,
        Expr::Path(p) if p.path.get_ident().is_some() => false,
        _ => return None,
    };
    let method = match (call.method.to_string().as_str(), exit) {
        ("is_some", false) | ("is_none", true) => "is_some",
        ("is_none", false) | ("is_some", true) => "is_none",
        ("is_ok", false) | ("is_err", true) => "is_ok",
        ("is_err", false) | ("is_ok", true) => "is_err",
        _ => return None,
    };
    Some((receiver, method, exit))
}

/// Only a positive guard on the same place permits the shorthand `unwrap()`.
fn guarded_payload(args: &mut [Expr], receiver: &Expr, projection: &str) {
    use syn::visit_mut::{self, VisitMut};
    struct Rewrite<'a>(&'a Expr, &'a str);
    impl VisitMut for Rewrite<'_> {
        fn visit_expr_method_call_mut(&mut self, call: &mut syn::ExprMethodCall) {
            if call.method == "unwrap"
                && call.args.is_empty()
                && call.turbofish.is_none()
                && unparen(&call.receiver) == self.0
            {
                call.method = syn::Ident::new(self.1, call.method.span());
            }
            visit_mut::visit_expr_method_call_mut(self, call);
        }
    }
    for arg in args {
        Rewrite(receiver, projection).visit_expr_mut(arg);
    }
}

/// Both JSON and attribute guards accept the same boolean return expressions.
pub struct ReturnGuard(pub bool);

impl Parse for ReturnGuard {
    fn parse(input: ParseStream<'_>) -> SynResult<Self> {
        let negated = input.parse::<Option<Token![!]>>()?.is_some();
        input.parse::<Token![return]>()?;
        if input.peek(Token![==]) {
            input.parse::<Token![==]>()?;
        } else if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
        } else {
            return Ok(Self(!negated));
        }
        Ok(Self(input.parse::<syn::LitBool>()?.value != negated))
    }
}

impl Parse for AttrProperty {
    /// Parse a single property item from an attribute argument list.
    ///
    /// Supported forms:
    /// - `T: Copy`
    /// - `NonNull(x)`
    /// - `NonNull(x), kind = "precond"`
    /// - `Align::<T>(return) if Align::<T>(p)`
    fn parse(input: ParseStream<'_>) -> SynResult<Self> {
        let mut property = parse_property_head(input)?;

        if input.peek(Token![if]) {
            input.parse::<Token![if]>()?;
            let fork = input.fork();
            property.condition = Some(
                if let Ok(expr) = fork.parse::<Expr>()
                    && let Some((receiver, method, exit)) = variant_guard(&expr)
                {
                    use syn::parse::discouraged::Speculative;
                    input.advance_to(&fork);
                    match (method, exit) {
                        ("is_ok", false) | ("is_err", true) => {
                            guarded_payload(&mut property.args, receiver, "unwrap_if_ok")
                        }
                        ("is_some", false) | ("is_none", true) => {
                            guarded_payload(&mut property.args, receiver, "unwrap_if_some")
                        }
                        _ => {}
                    }
                    let test = Box::new(AttrProperty {
                        tag: method.into(),
                        args: vec![receiver.clone()],
                        kind: None,
                        condition: None,
                    });
                    if exit {
                        Condition::Exit(test)
                    } else {
                        Condition::Entry(test)
                    }
                } else if input.peek(Token![return]) || input.peek(Token![!]) {
                    Condition::Return(input.parse::<ReturnGuard>()?.0)
                } else {
                    Condition::Entry(Box::new(parse_property_head(input)?))
                },
            );
        }
        while input.peek(Token![,]) {
            let fork = input.fork();
            let _: Token![,] = fork.parse()?;
            if !(fork.peek(syn::Ident) && fork.peek2(Token![=])) {
                break;
            }
            let _: Token![,] = input.parse()?;
            let ident: syn::Ident = input.parse()?;
            let _: Token![=] = input.parse()?;

            if ident == "kind" {
                if property.kind.is_some() {
                    return Err(syn::Error::new(ident.span(), "duplicate contract kind"));
                }
                let value: Expr = input.parse()?;
                if let Expr::Lit(ref expr_lit) = value
                    && let Lit::Str(ref kind) = expr_lit.lit
                {
                    property.kind = Some(kind.value());
                } else {
                    return Err(syn::Error::new_spanned(
                        value,
                        "RAPx attribute kind must be a string literal",
                    ));
                }
            } else {
                return Err(syn::Error::new(
                    ident.span(),
                    "unsupported named RAPx attribute argument",
                ));
            }
        }

        Ok(property)
    }
}

pub fn parse_outer_attr(input: ParseStream<'_>) -> SynResult<syn::Attribute> {
    input
        .call(syn::Attribute::parse_outer)?
        .into_iter()
        .next()
        .ok_or_else(|| input.error("expected an outer attribute"))
}

/// Parse the common tool path before binding operands in the function or loop scope.
pub fn scoped_attribute(text: &str, scope: &[&str]) -> SynResult<Option<(String, syn::Attribute)>> {
    let attr = syn::parse::Parser::parse_str(parse_outer_attr, text)?;
    Ok(scoped_name(&attr, scope).map(|name| (name, attr)))
}

/// Match a contract tool prefix and the exact scope before the final name.
fn scoped_name(attr: &syn::Attribute, scope: &[&str]) -> Option<String> {
    let mut segments = attr.path().segments.iter();
    if !safety_tags_syntax::is_contract_tool(&segments.next()?.ident) {
        return None;
    }
    for &expected in scope {
        if segments.next().is_none_or(|s| s.ident != expected) {
            return None;
        }
    }
    match (segments.next(), segments.next()) {
        (Some(name), None) => Some(name.ident.to_string()),
        _ => None,
    }
}

/// Both function and trait declarations use the same property grammar.
pub fn parse_contract_attr(attr_str: &str, expected_name: &str) -> SynResult<Option<AttrProperty>> {
    let attr = syn::parse::Parser::parse_str(parse_outer_attr, &strip_lifetime_ticks(attr_str))?;
    let syn::Meta::List(list) = &attr.meta else {
        return Ok(None);
    };
    let mut property = if scoped_name(&attr, &[]).as_deref() == Some(expected_name) {
        attr.parse_args::<AttrProperty>()?
    } else if expected_name == "requires"
        && scoped_name(&attr, &["requires"]).as_deref() == Some("any")
    {
        // Share the full alternative grammar, including per-arm contract kinds.
        let args = &list.tokens;
        syn::parse2(quote::quote!(any(#args)))?
    } else {
        return Ok(None);
    };
    if expected_name == "option" || property.kind.as_deref() == Some("option") {
        return Err(syn::Error::new_spanned(
            &attr,
            "Option requires another alternative in any(...)",
        ));
    }
    if expected_name == "hazard" {
        if property.kind.is_some() {
            return Err(syn::Error::new_spanned(&attr, "duplicate contract kind"));
        }
        property.kind = Some(expected_name.into());
    }
    Ok(Some(property))
}

/// Backward-compatible name for the contract parser.
pub use parse_contract_attr as parse_rapx_attr;

use safety_tags_syntax::Head;
pub use safety_tags_syntax::unparen;
pub(crate) use safety_tags_syntax::{memory_args, reject_bare_operation};

/// Resolve against the address predicates declared by this build, including
/// built-in compounds compiled by the procedural macro.
pub(crate) fn resolve_head(head: Head) -> SynResult<String> {
    match head {
        Head::Tag(tag) => Ok(tag),
        Head::Address {
            name,
            aligned,
            equal,
            value,
        } => address_tag(aligned, equal, value)
            .map(str::to_owned)
            .map_err(|error| syn::Error::new(name.span(), error)),
    }
}

pub(crate) const fn address_tag(
    aligned: bool,
    equal: bool,
    value: u64,
) -> Result<&'static str, &'static str> {
    use crate::predicate::{AddressPredicate, Comparison};
    let mut found = None;
    let mut i = 0;
    while i < crate::spec::SPECS.len() {
        let spec = &crate::spec::SPECS[i];
        i += 1;
        let comparison = match spec.kind.addr_predicate() {
            Some(AddressPredicate::Address(c)) if !aligned => c,
            Some(AddressPredicate::Remainder(c)) if aligned => c,
            _ => continue,
        };
        let matches = match comparison {
            Comparison::Eq(n) => equal && n == value,
            Comparison::Ne(n) => !equal && n == value,
        };
        if matches {
            if found.is_some() {
                return Err("ambiguous inline predicate");
            }
            found = Some(spec.tag);
        }
    }
    match found {
        Some(tag) => Ok(tag),
        None => Err("no matching address predicate"),
    }
}

fn check_generics(segment: &syn::PathSegment) -> SynResult<()> {
    if !segment.arguments.is_none()
        && let Some(spec) = crate::spec::find_spec(&segment.ident.to_string())
        && !spec
            .forms
            .iter()
            .any(|form| form.contains(&crate::ArgKind::Ty))
    {
        return Err(syn::Error::new_spanned(
            segment,
            "unexpected type arguments",
        ));
    }
    Ok(())
}

pub fn predicate_parts(expr: &Expr) -> SynResult<(String, Vec<Expr>)> {
    if let Expr::Verbatim(tokens) = expr {
        let property = syn::parse2::<AttrProperty>(tokens.clone())?;
        return Ok((property.tag, property.args));
    }
    if let Expr::Call(call) = unparen(expr)
        && let Ok(segment) = safety_tags_syntax::tag_call(call)
    {
        check_generics(segment)?;
    }
    let (head, args) = safety_tags_syntax::predicate_parts(expr)?;
    Ok((resolve_head(head)?, args))
}

/// Recover an explicitly annotated alternative, leaving ordinary Rust
/// expressions and tuple groups untouched.
pub(crate) fn alternative(
    expr: &Expr,
) -> SynResult<(std::borrow::Cow<'_, Expr>, Option<&'static str>)> {
    use std::borrow::Cow;
    use syn::parse::Parser;
    let Expr::Verbatim(tokens) = expr else {
        return Ok((Cow::Borrowed(expr), None));
    };
    let parse = |input: ParseStream<'_>| {
        let branch = parse_alternative_term(input)?;
        if input.is_empty() {
            return Ok((Cow::Borrowed(expr), None));
        }
        input.parse::<Token![:]>()?;
        let role: syn::Ident = input.parse()?;
        let kind = match role.to_string().as_str() {
            "Option" => "option",
            "Precond" => "precond",
            "Hazard" => "hazard",
            _ => {
                return Err(syn::Error::new(
                    role.span(),
                    "expected Precond, Hazard or Option",
                ));
            }
        };
        Ok((Cow::Owned(branch), Some(kind)))
    };
    parse.parse2(tokens.clone())
}

/// A bound consumes its own colon before an optional alternative role.
fn parse_bound(input: ParseStream<'_>) -> SynResult<Option<(syn::Type, syn::Ident)>> {
    use syn::parse::discouraged::Speculative;
    let fork = input.fork();
    if let Ok(ty) = fork.parse::<syn::Type>()
        && fork.peek(Token![:])
        && !fork.peek(Token![::])
    {
        input.advance_to(&fork);
        input.parse::<Token![:]>()?;
        return Ok(Some((ty, input.parse()?)));
    }
    Ok(None)
}

fn parse_alternative_term(input: ParseStream<'_>) -> SynResult<Expr> {
    if let Some((ty, bound)) = parse_bound(input)? {
        return Ok(Expr::Verbatim(quote::quote!(#ty : #bound)));
    }
    // A conjunction containing a bound is not a Rust tuple expression.
    if input.peek(syn::token::Paren) && input.fork().parse::<Expr>().is_err() {
        let content;
        let paren_token = syn::parenthesized!(content in input);
        return Ok(Expr::Tuple(syn::ExprTuple {
            attrs: Vec::new(),
            paren_token,
            elems: content.parse_terminated(parse_alternative_term, Token![,])?,
        }));
    }
    input.parse()
}

/// Parse a trait bound, a comparison or a property call.
fn parse_property_head(input: ParseStream<'_>) -> SynResult<AttrProperty> {
    if let Some((ty, bound)) = parse_bound(input)? {
        return Ok(AttrProperty {
            tag: "Trait".into(),
            args: vec![
                safety_tags_syntax::type_to_arg_expr(ty),
                syn::parse_quote!(#bound),
            ],
            kind: None,
            condition: None,
        });
    }
    let fork = input.fork();
    if let Ok(expr) = fork.parse::<Expr>() {
        reject_bare_operation(&expr)?;
        if let Some((head, mut args)) = safety_tags_syntax::inline_comparison(&expr)? {
            use syn::parse::discouraged::Speculative;
            input.advance_to(&fork);
            let tag = resolve_head(head)?;
            if tag == "ValidNum" {
                // Leave named arguments such as kind = "precond" for AttrProperty.
                while input.peek(Token![,]) {
                    let next = input.fork();
                    next.parse::<Token![,]>()?;
                    let term = next.parse::<Expr>()?;
                    if matches!(term, Expr::Assign(_)) {
                        break;
                    }
                    safety_tags_syntax::numeric::condition(&term)?;
                    args.push(term);
                    input.advance_to(&next);
                }
            }
            return Ok(AttrProperty {
                tag,
                args,
                kind: None,
                condition: None,
            });
        }
    }
    let path: syn::Path = input.parse()?;
    let segment = path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new_spanned(&path, "missing property name"))?;

    let tag = segment.ident.to_string();
    let content;
    syn::parenthesized!(content in input);

    let mut args: Vec<Expr> = Vec::new();
    while !content.is_empty() {
        let arg = if tag == "any" {
            parse_alternative_term(&content)?
        } else {
            content.parse()?
        };
        if tag == "any" && content.peek(Token![:]) {
            content.parse::<Token![:]>()?;
            let role: syn::Ident = content.parse()?;
            // A role suffix is contract syntax, not a Rust expression.
            args.push(Expr::Verbatim(quote::quote!(#arg : #role)));
        } else {
            args.push(arg);
        }
        if content.is_empty() {
            break;
        }
        content.parse::<Token![,]>()?;
    }

    check_generics(segment)?;
    safety_tags_syntax::lower_types(segment, &mut args)?;
    Ok(AttrProperty {
        tag,
        args,
        kind: None,
        condition: None,
    })
}

pub(crate) const LIFETIME_PREFIX: &str = "__rapx_lifetime_";

/// Strips the leading `'` from Rust lifetime tokens so that `syn` can
/// parse them as regular identifier expressions inside attribute arguments.
/// Keep lifetime operands distinct from count expressions until binding.
///
/// String literals (`"..."`) and char literals (`'x'`) are copied verbatim so
/// their contents are never altered.
fn strip_lifetime_ticks(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' => {
                out.push('"');
                i += 1;
                while i < chars.len() {
                    let c = chars[i];
                    out.push(c);
                    i += 1;
                    if c == '\\' && i < chars.len() {
                        out.push(chars[i]);
                        i += 1;
                    } else if c == '"' {
                        break;
                    }
                }
            }
            '\'' => {
                // `'static` is a Rust keyword, so it cannot be parsed as a
                // plain ident after the tick is stripped. Map it to a
                // non-keyword token that `resolve_region_name` recognises.
                let rest: String = chars[i + 1..].iter().collect();
                if rest.starts_with("static")
                    && chars
                        .get(i + 1 + "static".len())
                        .is_none_or(|&c| !c.is_ascii_alphanumeric() && c != '_')
                {
                    out.push_str(crate::STATIC_LIFETIME_IDENT);
                    i += 1 + "static".len();
                    continue;
                }
                let len = match chars.get(i + 1) {
                    Some('\\') if chars.get(i + 3) == Some(&'\'') => 4,
                    Some(_) if chars.get(i + 2) == Some(&'\'') => 3,
                    _ => 0,
                };
                if len > 0 {
                    out.extend(&chars[i..i + len]);
                    i += len;
                } else {
                    out.push_str(LIFETIME_PREFIX);
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// A typed snapshot of the shared receiver, taken before the call.
pub struct ReceiverSnapshot;

impl Parse for ReceiverSnapshot {
    fn parse(input: ParseStream<'_>) -> SynResult<Self> {
        input.parse::<Token![return]>()?;
        input.parse::<Token![=]>()?;
        let read: Expr = input.parse()?;
        if !matches!(memory_args(&read).as_deref(), Some([Expr::Path(p)]) if p.qself.is_none() && p.path.is_ident("self"))
        {
            return Err(syn::Error::new_spanned(read, "expected mem(self)"));
        }
        input.parse::<Token![@]>()?;
        let snapshot = input.parse::<syn::Ident>()?;
        if snapshot != "fn_entry" {
            return Err(syn::Error::new(snapshot.span(), "expected fn_entry"));
        }
        Ok(Self)
    }
}

pub struct InheritedEnsures(pub syn::Path);

impl Parse for InheritedEnsures {
    fn parse(input: ParseStream<'_>) -> SynResult<Self> {
        let method = input.call(syn::Path::parse_mod_style)?;
        input.parse::<Token![,]>()?;
        input.parse::<ReceiverSnapshot>()?;
        Ok(Self(method))
    }
}

/// Whether contract source text names the `return` place.
pub fn mentions_return(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|word| word == "return")
}
