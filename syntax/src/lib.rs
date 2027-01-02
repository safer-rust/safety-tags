//! Grammar shared by the procedural macros and the runtime contract loader.
//! The host resolves address comparisons against its own predicate catalog.
pub mod numeric;

use quote::ToTokens;
use syn::visit_mut::{self, VisitMut};
use syn::{Expr, Ident, Lit, Token, Type, ext::IdentExt, parse::ParseStream};

/// Tool namespaces accepted by contract parsers and predicate declarations.
pub fn is_contract_tool(name: &Ident) -> bool {
    name == "rapx" || name == "safety"
}

pub enum Head {
    Tag(String),
    Address {
        name: Ident,
        aligned: bool,
        equal: bool,
        value: u64,
    },
}

/// A single argument in a compound body: a reference to a formal parameter, or a
/// literal (kept as source text, re-parsed as `syn::Expr` at expansion time).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CompoundArg {
    Param(usize),
    Lit(String),
}

/// The body of a compound property: a boolean tree over primitive-property
/// calls (`Call` leaves), freely nested via `And`/`Or`.  The DSL `&&`/`||`
/// grammar permits arbitrary nesting of conjunctions and disjunctions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompoundBody<T = String> {
    And(Vec<CompoundBody<T>>),
    Or(Vec<CompoundBody<T>>),
    Call { tag: T, args: Vec<CompoundArg> },
}

impl<T> CompoundBody<T> {
    /// Flatten only adjacent occurrences of the same operator.
    fn binary(and: bool, left: Self, right: Self) -> Self {
        let mut parts = Vec::new();
        for operand in [left, right] {
            match operand {
                Self::And(items) if and => parts.extend(items),
                Self::Or(items) if !and => parts.extend(items),
                other => parts.push(other),
            }
        }
        if and {
            Self::And(parts)
        } else {
            Self::Or(parts)
        }
    }
}

/// A parsed compound-property declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration<T> {
    pub name: String,
    pub params: Vec<String>,
    pub param_tys: Vec<String>,
    /// Number of leading required parameters; the rest are optional.
    pub required: usize,
    /// Unsuffixed integer defaults for the final Expr parameters, in order.
    pub defaults: Vec<u128>,
    pub body: CompoundBody<T>,
    pub doc: Vec<String>,
}

/// Type parameters in tag declarations, optionally inferred from a pointer.
pub fn type_params(input: ParseStream<'_>) -> syn::Result<Vec<(Ident, Option<Ident>)>> {
    let mut types = Vec::new();
    if input.parse::<Option<Token![<]>>()?.is_some() {
        loop {
            let ty: Ident = input.parse()?;
            let source = if input.parse::<Option<Token![=]>>()?.is_some() {
                let op: Ident = input.parse()?;
                if op != "pointee" {
                    return Err(syn::Error::new(op.span(), "expected pointee(pointer)"));
                }
                let args;
                syn::parenthesized!(args in input);
                let ptr: Ident = args.parse()?;
                if !args.is_empty() {
                    return Err(args.error("expected one pointer"));
                }
                Some(ptr)
            } else {
                None
            };
            types.push((ty, source));
            if input.parse::<Option<Token![,]>>()?.is_none() || input.peek(Token![>]) {
                break;
            }
        }
        input.parse::<Token![>]>()?;
    }
    Ok(types)
}

pub fn parse<T>(
    input: ParseStream,
    resolve: impl Fn(Head) -> syn::Result<T>,
) -> syn::Result<Vec<Declaration<T>>> {
    let mut names = std::collections::HashSet::new();
    let mut specs = Vec::new();
    while !input.is_empty() {
        let mut doc = Vec::new();
        for attr in input.call(syn::Attribute::parse_outer)? {
            if attr.path().is_ident("doc")
                && let syn::Meta::NameValue(meta) = &attr.meta
                && let Expr::Lit(value) = &meta.value
                && let syn::Lit::Str(text) = &value.lit
            {
                doc.push(text.value().trim().to_owned());
            } else {
                return Err(syn::Error::new_spanned(attr, "expected documentation"));
            }
        }
        let id = input.call(Ident::parse_any)?;
        let name = id.to_string();
        if !names.insert(name.clone()) {
            return Err(syn::Error::new(id.span(), "duplicate compound tag"));
        }
        let types = type_params(input)?;
        let args;
        syn::parenthesized!(args in input);
        let mut params = Vec::new();
        let mut param_tys = Vec::new();
        let mut required = 0;
        let mut defaults = Vec::new();
        while !args.is_empty() {
            let param = args.call(Ident::parse_any)?;
            if params.contains(&param.to_string()) {
                return Err(syn::Error::new(param.span(), "duplicate parameter"));
            }
            let ty = if args.parse::<Option<Token![:]>>()?.is_some() {
                let role = args.call(Ident::parse_any)?;
                if !matches!(role.to_string().as_str(), "Ptr" | "Expr" | "Ident") {
                    return Err(syn::Error::new(
                        role.span(),
                        "unknown compound argument role",
                    ));
                }
                role.to_string()
            } else {
                String::new()
            };
            if args.parse::<Option<Token![=]>>()?.is_some() {
                if ty != "Expr" {
                    return Err(syn::Error::new(
                        param.span(),
                        "only Expr parameters accept integer defaults",
                    ));
                }
                let value = args.parse::<syn::LitInt>()?;
                if !value.suffix().is_empty() {
                    return Err(syn::Error::new(
                        value.span(),
                        "expected an unsuffixed integer default",
                    ));
                }
                defaults.push(value.base10_parse()?);
            } else if args.parse::<Option<Token![?]>>()?.is_some() {
                if !defaults.is_empty() {
                    return Err(syn::Error::new(
                        param.span(),
                        "default parameters must come last",
                    ));
                }
            } else {
                if required != params.len() {
                    return Err(syn::Error::new(
                        param.span(),
                        "required parameter after optional parameter",
                    ));
                }
                required += 1;
            }
            params.push(param.to_string());
            param_tys.push(ty);
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
        }
        // Match the positional slots used by calls and the verifier.
        let slot = type_layout(&name).map_or(usize::from(!params.is_empty()), |(slot, _, _)| slot);
        for (i, (ty, source)) in types.into_iter().enumerate() {
            if params.contains(&ty.to_string()) {
                return Err(syn::Error::new(ty.span(), "duplicate parameter"));
            }
            if let Some(ptr) = source {
                if slot != 1 || i != 0 || required != 1 || param_tys[0] != "Ptr" || ptr != params[0]
                {
                    return Err(syn::Error::new(
                        ptr.span(),
                        "expected pointee(first_pointer)",
                    ));
                }
            } else {
                if slot + i > required {
                    return Err(syn::Error::new(
                        ty.span(),
                        "required parameter after optional parameter",
                    ));
                }
                required += 1;
            }
            params.insert(slot + i, ty.to_string());
            param_tys.insert(slot + i, "Ty".into());
        }
        if input.parse::<Option<Token![->]>>()?.is_some() {
            let output = input.parse::<Ident>()?;
            if output != "bool" {
                return Err(syn::Error::new(output.span(), "expected bool return type"));
            }
        }
        let block;
        syn::braced!(block in input);
        let expr = parse_block(&block, &params)?;
        let body = parse_body(&expr, &params, &resolve)?;
        if !block.is_empty() {
            return Err(block.error("expected a single predicate"));
        }
        specs.push(Declaration {
            name,
            params,
            param_tys,
            required,
            defaults,
            body,
            doc,
        });
    }
    Ok(specs)
}

/// Expand local bindings in declaration order, before splitting the Boolean tree.
pub fn parse_block(input: ParseStream, params: &[String]) -> syn::Result<Expr> {
    let mut names = Vec::new();
    let mut values = Vec::new();
    while input.peek(Token![let]) {
        input.parse::<Token![let]>()?;
        let id = input.parse::<Ident>()?;
        let name = id.to_string();
        if params.contains(&name) || names.contains(&name) {
            return Err(syn::Error::new(id.span(), "duplicate predicate binding"));
        }
        input.parse::<Token![=]>()?;
        names.push(name);
        values.push(input.parse::<Expr>()?);
        input.parse::<Token![;]>()?;
    }
    let mut result = input.parse::<Expr>()?;
    if !names.is_empty() {
        for i in 0..values.len() {
            let (prior, current) = values.split_at_mut(i);
            substitute(&mut current[0], &names, prior)?;
        }
        substitute(&mut result, &names, &values)?;
    }
    Ok(result)
}

/// Replace only operand names. A replacement belongs to the enclosing scope,
/// so never visit it again or rewrite the names of called functions.
pub fn substitute(expr: &mut Expr, names: &[String], values: &[Expr]) -> syn::Result<()> {
    struct Subst<'a> {
        names: &'a [String],
        values: &'a [Expr],
        error: Option<syn::Error>,
    }
    impl VisitMut for Subst<'_> {
        fn visit_expr_mut(&mut self, node: &mut Expr) {
            if let Expr::Path(path) = node
                && let Some(id) = path.path.get_ident()
                && let Some(i) = self.names.iter().position(|n| id == n)
            {
                match self.values.get(i) {
                    Some(value) => {
                        // Compound arguments make a token round trip before binding.
                        *node = match value {
                            Expr::Binary(_) | Expr::Unary(_) | Expr::If(_) | Expr::Cast(_) => {
                                syn::parse_quote!((#value))
                            }
                            _ => value.clone(),
                        };
                    }
                    None => {
                        self.error = Some(syn::Error::new(
                            id.span(),
                            format!("unbound predicate operand `{id}`"),
                        ))
                    }
                }
                return;
            }
            if let Expr::Call(call) = node {
                for arg in &mut call.args {
                    self.visit_expr_mut(arg);
                }
                return;
            }
            visit_mut::visit_expr_mut(self, node);
        }
    }
    let mut subst = Subst {
        names,
        values,
        error: None,
    };
    subst.visit_expr_mut(expr);
    subst.error.map_or(Ok(()), Err)
}

fn parse_body<T>(
    expr: &Expr,
    params: &[String],
    resolve: &impl Fn(Head) -> syn::Result<T>,
) -> syn::Result<CompoundBody<T>> {
    let expr = unparen(expr);
    if let Expr::Binary(binary) = expr
        && matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_))
    {
        return Ok(CompoundBody::binary(
            matches!(binary.op, syn::BinOp::And(_)),
            parse_body(&binary.left, params, resolve)?,
            parse_body(&binary.right, params, resolve)?,
        ));
    }
    let (tag, args) = predicate_parts(expr)?;
    let args = args
        .iter()
        .map(|expr| {
            if let Expr::Path(path) = expr
                && let Some(id) = path.path.get_ident()
                && let Some(i) = params.iter().position(|p| id == p)
            {
                CompoundArg::Param(i)
            } else {
                CompoundArg::Lit(expr.to_token_stream().to_string())
            }
        })
        .collect();
    Ok(CompoundBody::Call {
        tag: resolve(tag)?,
        args,
    })
}

pub fn unparen(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(p) = expr {
        expr = &p.expr;
    }
    expr
}

fn call(expr: &Expr) -> Option<(&syn::Ident, &syn::ExprCall)> {
    let Expr::Call(c) = unparen(expr) else {
        return None;
    };
    let Expr::Path(path) = unparen(&c.func) else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    Some((path.path.get_ident()?, c))
}

/// A memory query retains its pointer operand through binding and rebinding.
/// Allocation identifiers never become integer terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemoryOp {
    Addr,
    Alive,
    Base,
    Size,
    End,
}

// Accept the original free-function spelling for existing contracts.
fn address_operand(expr: &Expr) -> syn::Result<Option<(&Ident, &Expr)>> {
    match unparen(expr) {
        Expr::MethodCall(m) if m.method == "addr" => {
            if !m.args.is_empty() || m.turbofish.is_some() {
                return Err(syn::Error::new_spanned(m, "expected p.addr()"));
            }
            Ok(Some((&m.method, &m.receiver)))
        }
        _ => match call(expr) {
            Some((name, c)) if name == "addr" && c.args.len() == 1 => Ok(Some((name, &c.args[0]))),
            Some((name, _)) if name == "addr" => {
                Err(syn::Error::new(name.span(), "expected p.addr()"))
            }
            _ => Ok(None),
        },
    }
}

impl MemoryOp {
    pub fn parse(expr: &Expr) -> Option<(Self, &Expr)> {
        if let Some((_, ptr)) = address_operand(expr).ok()? {
            return Some((Self::Addr, ptr));
        }
        let (name, outer) = call(expr)?;
        if outer.args.len() != 1 {
            return None;
        }
        let (allocation, inner) = call(&outer.args[0])?;
        if allocation != "allocation" || inner.args.len() != 1 {
            return None;
        }
        let op = match name.to_string().as_str() {
            "alive" => Self::Alive,
            "base" => Self::Base,
            "size" => Self::Size,
            "end" => Self::End,
            _ => return None,
        };
        Some((op, &inner.args[0]))
    }
}

pub fn memory_args(expr: &Expr) -> Option<Vec<&Expr>> {
    let (name, c) = call(expr)?;
    (name == "mem").then(|| c.args.iter().collect())
}

pub fn reject_bare_operation(expr: &Expr) -> syn::Result<()> {
    if let Expr::MethodCall(method) = unparen(expr)
        && matches!(
            method.method.to_string().as_str(),
            "unwrap_if_some" | "unwrap_if_ok" | "addr"
        )
    {
        return Err(syn::Error::new(
            method.method.span(),
            "expected a predicate, found a value operation",
        ));
    }
    if let Some((name, _)) = call(expr)
        && matches!(
            name.to_string().as_str(),
            "mem"
                | "addr"
                | "allocation"
                | "base"
                | "size"
                | "end"
                | "align_of"
                | "size_of"
                | "len"
                | "iter"
                | "deref"
        )
    {
        return Err(syn::Error::new(
            name.span(),
            "expected a predicate, found a value operation",
        ));
    }
    Ok(())
}

/// Match inline comparisons to registered address predicates. Numeric comparisons
/// use the same operand binder as an explicit ValidNum call.
pub fn inline_comparison(expr: &Expr) -> syn::Result<Option<(Head, Vec<Expr>)>> {
    let expr = unparen(expr);
    if let Some((name, _)) = call(expr)
        && name == "alive"
    {
        if MemoryOp::parse(expr).is_none() {
            return Err(syn::Error::new_spanned(
                expr,
                "expected alive(allocation(p))",
            ));
        }
        return Ok(Some((
            Head::Tag("ValidNum".into()),
            vec![syn::parse_quote!(#expr == 1)],
        )));
    }
    let Expr::Binary(binary) = expr else {
        return Ok(None);
    };
    let property = |tag: &str, args| Some((Head::Tag(tag.to_owned()), args));
    if matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
        numeric::condition(expr)?;
        return Ok(property("ValidNum", vec![expr.clone()]));
    }
    if numeric::RelOp::from_binary(&binary.op).is_none() {
        return Ok(None);
    }
    if matches!(binary.op, syn::BinOp::Eq(_))
        && let Some((name, size)) = call(&binary.left)
        && name == "size_of"
    {
        if size.args.len() != 1 {
            return Err(syn::Error::new_spanned(size, "expected size_of(T)"));
        }
        // Parentheses keep an expression named `sized` distinct from the keyword.
        let rhs = &binary.right;
        let bytes = if matches!(unparen(rhs), Expr::Path(p) if p.path.is_ident("sized")) {
            syn::parse_quote!((#rhs))
        } else {
            *rhs.clone()
        };
        return Ok(property("Size", vec![size.args[0].clone(), bytes]));
    }
    let (address, alignment) = match unparen(&binary.left) {
        Expr::Binary(rem) if matches!(rem.op, syn::BinOp::Rem(_)) => {
            (&*rem.left, Some(&*rem.right))
        }
        left => (left, None),
    };
    let Some((name, ptr)) = address_operand(address)? else {
        if memory_args(&binary.left).is_some() || memory_args(&binary.right).is_some() {
            return Err(syn::Error::new_spanned(
                expr,
                "expected a supported memory snapshot equality",
            ));
        }
        return Ok(property("ValidNum", vec![expr.clone()]));
    };
    if alignment.is_none()
        && (matches!(
            binary.op,
            syn::BinOp::Lt(_) | syn::BinOp::Le(_) | syn::BinOp::Gt(_) | syn::BinOp::Ge(_)
        ) || MemoryOp::parse(&binary.right).is_some())
    {
        return Ok(property("ValidNum", vec![expr.clone()]));
    }
    let unsupported = || syn::Error::new(name.span(), "no matching address predicate");
    let Expr::Lit(syn::ExprLit {
        lit: Lit::Int(n), ..
    }) = unparen(&binary.right)
    else {
        return Err(unsupported());
    };
    let n = n.base10_parse()?;
    let equal = match binary.op {
        syn::BinOp::Eq(_) => true,
        syn::BinOp::Ne(_) => false,
        _ => return Err(unsupported()),
    };
    let mut args = vec![ptr.clone()];
    if let Some(rhs) = alignment {
        // A runtime alignment is a numeric expression, not a type argument.
        if let Expr::MethodCall(m) = unparen(rhs)
            && m.method == "align"
            && m.args.is_empty()
            && m.turbofish.is_none()
        {
            return Ok(property("ValidNum", vec![expr.clone()]));
        }
        let (_, align) = call(rhs)
            .filter(|(id, a)| *id == "align_of" && a.args.len() == 1)
            .ok_or_else(unsupported)?;
        args.push(align.args[0].clone());
    }
    Ok(Some((
        Head::Address {
            name: name.clone(),
            aligned: alignment.is_some(),
            equal,
            value: n,
        },
        args,
    )))
}

/// Convert a parsed argument `Type` back into the `Expr` form expected by the
/// property builder: plain paths stay `Expr::Path`, everything else (generics,
/// arrays, tuples, references) becomes `Expr::Verbatim`.
pub fn type_to_arg_expr(ty: Type) -> Expr {
    if let Type::Infer(infer) = ty {
        return Expr::Infer(syn::ExprInfer {
            attrs: vec![],
            underscore_token: infer.underscore_token,
        });
    }
    if let Type::Path(type_path) = &ty
        && type_path.qself.is_none()
        && type_path
            .path
            .segments
            .iter()
            .all(|s| matches!(s.arguments, syn::PathArguments::None))
    {
        return Expr::Path(syn::ExprPath {
            attrs: Vec::new(),
            qself: None,
            path: type_path.path.clone(),
        });
    }
    Expr::Verbatim(ty.to_token_stream())
}

fn type_layout(name: &str) -> Option<(usize, usize, std::ops::RangeInclusive<usize>)> {
    Some(match name {
        "ValidTransmute" | "SubsliceTransmute" => (0, 2, 0..=0),
        "ZST" | "NonZST" | "AtomicUpdate" | "NoInternalMut" | "NoPadding" | "NoRawPtr"
        | "RefSend" | "UniInternalMut" | "Uninit" => (0, 1, 0..=0),
        "Alive" | "Pinned" => (1, 1, 1..=1),
        "Size" | "TamedRawPtr" => (0, 1, 1..=1),
        "ContainNoType" => (0, 1, 1..=usize::MAX),
        "Align" | "PtrFrom" | "Ptr2Ref" | "Ptr2RefUninit" | "Drop" => (1, 1, 1..=1),
        "Allocated" => (1, 1, 1..=3),
        "ValidString" | "ZstAwareInit" | "ZstAwareInBound" => (1, 1, 2..=2),
        "InBound" | "Init" | "Typed" | "Writable" | "Owning" | "NonVolatile" | "Deref"
        | "ValidPtr" => (1, 1, 1..=2),
        "NonOverlap" => (2, 1, 2..=3),
        _ => return None,
    })
}

/// Identifier used for the keyword lifetime in the positional contract IR.
pub const STATIC_LIFETIME_IDENT: &str = "static_lifetime";

/// Insert explicit Rust generic arguments at their positions in the contract IR.
/// Both the proc macro and the runtime loader need this before binding names.
pub fn lower_types(segment: &syn::PathSegment, args: &mut Vec<Expr>) -> syn::Result<()> {
    let name = segment.ident.to_string();
    if name == "Trait" {
        return Err(syn::Error::new_spanned(
            segment,
            "use a trait bound such as T: Copy",
        ));
    }
    let (start, count, values) = match (type_layout(&name), &segment.arguments) {
        (Some(_), _) if name == "Alive" && args.len() == 2 => (1, 2, 2..=2),
        (Some(layout), _) => layout,
        // Crate-local compounds are checked against their declaration by the host.
        (None, syn::PathArguments::AngleBracketed(g)) if !g.args.is_empty() => {
            (usize::from(!args.is_empty()), g.args.len(), 0..=usize::MAX)
        }
        _ => return Ok(()),
    };
    let syn::PathArguments::AngleBracketed(generics) = &segment.arguments else {
        // Only pointer forms with a count and no competing value overload
        // can insert an inferred type before the second value.
        match (name.as_str(), args.len()) {
            ("Allocated" | "Typed" | "Init" | "Deref" | "ValidPtr", 2) => {
                args.insert(1, syn::parse_quote!(_))
            }
            (
                "Allocated" | "Typed" | "Init" | "Deref" | "ValidPtr" | "Ptr2Ref" | "Ptr2RefUninit"
                | "Drop" | "Owning" | "ValidString" | "NonVolatile",
                1,
            )
            | ("Alive", 1)
            | ("InBound" | "Writable" | "NonOverlap" | "Align", 1..=2) => {}
            _ => {
                return Err(syn::Error::new_spanned(
                    segment,
                    format!("expected {name}::<...>(...)"),
                ));
            }
        }
        return Ok(());
    };
    if generics.colon2_token.is_none()
        || generics.args.len() != count
        || !values.contains(&args.len())
    {
        return Err(syn::Error::new_spanned(
            segment,
            format!(
                "expected {name} with {count} generic argument(s) and {values:?} value arguments"
            ),
        ));
    }
    let mut generic_args = generics.args.iter().enumerate();
    if matches!(name.as_str(), "Alive" | "Pinned") {
        let Some((_, syn::GenericArgument::Lifetime(lt))) = generic_args.next() else {
            return Err(syn::Error::new_spanned(generics, "expected a lifetime"));
        };
        let id = if lt.ident == "static" {
            Ident::new(STATIC_LIFETIME_IDENT, lt.ident.span())
        } else {
            lt.ident.clone()
        };
        args.insert(start, syn::parse2(quote::quote!(#id))?);
    }
    for (i, arg) in generic_args {
        let syn::GenericArgument::Type(ty) = arg else {
            return Err(syn::Error::new_spanned(arg, "expected a type"));
        };
        args.insert(start + i, type_to_arg_expr(ty.clone()));
    }
    Ok(())
}

pub fn tag_call(call: &syn::ExprCall) -> syn::Result<&syn::PathSegment> {
    if let Expr::Path(path) = unparen(&call.func)
        && path.qself.is_none()
        && path.path.segments.len() == 1
    {
        return Ok(&path.path.segments[0]);
    }
    Err(syn::Error::new_spanned(&call.func, "expected a tag name"))
}

/// Resolve a predicate inside an expression group such as `any(...)`.
pub fn predicate_parts(expr: &Expr) -> syn::Result<(Head, Vec<Expr>)> {
    reject_bare_operation(expr)?;
    if let Some(property) = inline_comparison(expr)? {
        return Ok(property);
    }
    let Expr::Call(call) = unparen(expr) else {
        return Err(syn::Error::new_spanned(
            expr,
            "expected a tag or comparison",
        ));
    };
    let segment = tag_call(call)?;
    let mut args = call.args.iter().cloned().collect();
    lower_types(segment, &mut args)?;
    Ok((Head::Tag(segment.ident.to_string()), args))
}
