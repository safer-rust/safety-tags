//! Numeric contract syntax. Names and types are bound by the host.
use crate::syntax::unparen;
use syn::{Expr, Ident, Lit};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Min,
    Max,
    BitAnd,
    BitOr,
    BitXor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    Not,
    Neg,
}

impl BinOp {
    pub fn from_binary(op: &syn::BinOp) -> Option<Self> {
        use syn::BinOp as B;
        Some(match op {
            B::Add(_) => Self::Add,
            B::Sub(_) => Self::Sub,
            B::Mul(_) => Self::Mul,
            B::Div(_) => Self::Div,
            B::Rem(_) => Self::Rem,
            B::BitAnd(_) => Self::BitAnd,
            B::BitOr(_) => Self::BitOr,
            B::BitXor(_) => Self::BitXor,
            _ => return None,
        })
    }
}

pub fn index_array_prefix(indices: &Expr) -> Option<(&Expr, Option<&Expr>)> {
    match indices {
        Expr::Index(index) => {
            if let Expr::Range(range) = index.index.as_ref()
                && range.start.is_none()
                && matches!(range.limits, syn::RangeLimits::HalfOpen(_))
                && let Some(end) = &range.end
            {
                Some((index.expr.as_ref(), Some(end.as_ref())))
            } else {
                None
            }
        }
        Expr::Path(_) => Some((indices, None)),
        _ => None,
    }
}

pub use safety_tags_syntax::MemoryOp;

pub enum Term<'a> {
    Const(u128),
    Place(&'a Expr),
    Binary(BinOp, &'a Expr, &'a Expr),
    Unary(UnaryOp, &'a Expr),
    If(&'a Expr, &'a Expr, &'a Expr),
    Limit(&'a Ident, &'a Ident),
    SizeOf(&'a Ident),
    AlignOf(&'a Ident),
    Len(&'a Expr),
    Memory(MemoryOp, &'a Expr),
    StrongRefCount(&'a Expr, Vec<String>),
    RcOwnerCount(&'a Expr, &'a Ident),
}

fn ident(expr: &Expr) -> Option<&Ident> {
    let Expr::Path(path) = unparen(expr) else {
        return None;
    };
    path.path.get_ident()
}

pub fn field_path(expr: &Expr) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut base = expr;
    while let Expr::Field(field) = base {
        path.push(match &field.member {
            syn::Member::Named(id) => id.to_string(),
            syn::Member::Unnamed(i) => i.index.to_string(),
        });
        base = &field.base;
    }
    path.push(ident(base)?.to_string());
    path.reverse();
    Some(path)
}

fn tail(block: &syn::Block) -> Option<&Expr> {
    let [syn::Stmt::Expr(expr, None)] = block.stmts.as_slice() else {
        return None;
    };
    Some(expr)
}

/// Classify one node, leaving recursive binding to the caller.
pub fn term(expr: &Expr) -> Option<Term<'_>> {
    let expr = unparen(expr);
    if let Some((op, ptr)) = MemoryOp::parse(expr) {
        return Some(Term::Memory(op, ptr));
    }
    Some(match expr {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Int(n), ..
        }) => Term::Const(n.base10_parse().ok()?),
        Expr::Path(path) if path.path.get_ident().is_some() => Term::Place(expr),
        Expr::Path(path)
            if path.qself.is_none()
                && path.path.leading_colon.is_none()
                && path.path.segments.len() == 2
                && path.path.segments.iter().all(|s| s.arguments.is_none()) =>
        {
            let name = &path.path.segments[1].ident;
            if !matches!(name.to_string().as_str(), "MIN" | "MAX" | "BITS") {
                return None;
            }
            Term::Limit(&path.path.segments[0].ident, name)
        }
        Expr::Return(r) if r.expr.is_none() => Term::Place(expr),
        Expr::MethodCall(m) if m.method == "addr" => return None,
        Expr::Field(_) | Expr::MethodCall(_) => Term::Place(expr),
        Expr::Binary(b) => Term::Binary(BinOp::from_binary(&b.op)?, &b.left, &b.right),
        Expr::Unary(u) => Term::Unary(
            match u.op {
                syn::UnOp::Neg(_) => UnaryOp::Neg,
                syn::UnOp::Not(_) => UnaryOp::Not,
                _ => return None,
            },
            &u.expr,
        ),
        Expr::If(i) => {
            let Expr::Block(other) = i.else_branch.as_ref()?.1.as_ref() else {
                return None;
            };
            Term::If(&i.cond, tail(&i.then_branch)?, tail(&other.block)?)
        }
        Expr::Call(call) => return call_term(expr, call),
        _ => return None,
    })
}

fn call_term<'a>(expr: &'a Expr, call: &'a syn::ExprCall) -> Option<Term<'a>> {
    let Expr::Path(p) = call.func.as_ref() else {
        return None;
    };
    let path = &p.path.segments;
    if p.qself.is_some() {
        return None;
    }
    let last = path.last()?;
    let name = last.ident.to_string();
    if let syn::PathArguments::AngleBracketed(args) = &last.arguments {
        if !call.args.is_empty()
            || args.args.len() != 1
            || !(path.len() == 1
                || (path.len() == 3
                    && (path[0].ident == "std" || path[0].ident == "core")
                    && path[1].ident == "mem"
                    && path[0].arguments.is_none()
                    && path[1].arguments.is_none()))
        {
            return None;
        }
        let syn::GenericArgument::Type(syn::Type::Path(ty)) = &args.args[0] else {
            return None;
        };
        let id = ty.path.get_ident()?;
        return match name.as_str() {
            "size_of" => Some(Term::SizeOf(id)),
            "align_of" => Some(Term::AlignOf(id)),
            _ => None,
        };
    }
    p.path.get_ident()?;
    let args = &call.args;
    Some(match (name.as_str(), args.len()) {
        ("mem" | "Deref" | "iter", 1) => Term::Place(expr),
        ("len", 1) => Term::Len(&args[0]),
        ("size_of", 1) => Term::SizeOf(ident(&args[0])?),
        ("align_of", 1) => Term::AlignOf(ident(&args[0])?),
        ("min" | "max", 2) => Term::Binary(
            if name == "min" {
                BinOp::Min
            } else {
                BinOp::Max
            },
            &args[0],
            &args[1],
        ),
        ("strong_ref_count", 2) => Term::StrongRefCount(&args[0], field_path(&args[1])?),
        ("rc_owner_count", 2) => Term::RcOwnerCount(&args[0], ident(&args[1])?),
        _ => return None,
    })
}

pub use safety_tags_syntax::numeric::{Interval, comparison, interval, not_empty};
