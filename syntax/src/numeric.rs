//! Relations used by ValidNum and numeric conditions.

use crate::unparen;
use std::{fmt, ops::Not};
use syn::{
    Expr, Lit, Token,
    parse::{ParseStream, Parser},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl RelOp {
    pub fn from_binary(op: &syn::BinOp) -> Option<Self> {
        Some(match op {
            syn::BinOp::Le(_) => Self::Le,
            syn::BinOp::Lt(_) => Self::Lt,
            syn::BinOp::Ge(_) => Self::Ge,
            syn::BinOp::Gt(_) => Self::Gt,
            syn::BinOp::Eq(_) => Self::Eq,
            syn::BinOp::Ne(_) => Self::Ne,
            _ => return None,
        })
    }

    /// Comparing every index with a strict upper bound permits the exclusive
    /// endpoint to equal that bound.
    pub fn for_lhs(self, exclusive_end: bool) -> Self {
        match (self, exclusive_end) {
            (Self::Lt, true) => Self::Le,
            _ => self,
        }
    }

    /// Interpret the six relations using the host's integer primitives.
    pub fn compare<T, B: Not<Output = B>>(
        self,
        left: &T,
        right: &T,
        equal: impl FnOnce(&T, &T) -> B,
        less: impl FnOnce(&T, &T) -> B,
        at_most: impl FnOnce(&T, &T) -> B,
    ) -> B {
        match self {
            Self::Eq => equal(left, right),
            Self::Ne => !equal(left, right),
            Self::Lt => less(left, right),
            Self::Le => at_most(left, right),
            Self::Gt => less(right, left),
            Self::Ge => at_most(right, left),
        }
    }
}

impl fmt::Display for RelOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
        })
    }
}

pub fn comparison(expr: &Expr) -> Option<(&Expr, RelOp, &Expr)> {
    let Expr::Binary(b) = unparen(expr) else {
        return None;
    };
    Some((&b.left, RelOp::from_binary(&b.op)?, &b.right))
}

pub fn not_empty(expr: &Expr) -> Option<&Expr> {
    let Expr::Unary(u) = unparen(expr) else {
        return None;
    };
    let Expr::MethodCall(m) = unparen(&u.expr) else {
        return None;
    };
    (matches!(u.op, syn::UnOp::Not(_))
        && m.method == "is_empty"
        && m.args.is_empty()
        && m.turbofish.is_none())
    .then_some(&m.receiver)
}

/// Boolean structure shared by the Rust front end and verifier bindings.
/// Leaves are numeric comparisons or the supported nonempty shorthand.
pub enum Condition<'a> {
    Leaf(&'a Expr),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
}

pub fn condition(expr: &Expr) -> syn::Result<Condition<'_>> {
    let expr = unparen(expr);
    if let Expr::Binary(b) = expr {
        let left = || condition(&b.left).map(Box::new);
        let right = || condition(&b.right).map(Box::new);
        match b.op {
            syn::BinOp::And(_) => return Ok(Condition::And(left()?, right()?)),
            syn::BinOp::Or(_) => return Ok(Condition::Or(left()?, right()?)),
            _ => {}
        }
    }
    if comparison(expr).is_some() || not_empty(expr).is_some() {
        Ok(Condition::Leaf(expr))
    } else {
        Err(syn::Error::new_spanned(
            expr,
            "expected a numeric comparison",
        ))
    }
}

pub struct Interval {
    pub lower: Option<(Expr, RelOp)>,
    pub upper: Option<(Expr, RelOp)>,
}

pub fn interval(expr: &Expr) -> Option<Interval> {
    let closed = |lo: Expr, hi: Expr| Interval {
        lower: Some((lo, RelOp::Le)),
        upper: Some((hi, RelOp::Le)),
    };
    match unparen(expr) {
        Expr::Array(a) if a.elems.len() == 2 => {
            Some(closed(a.elems[0].clone(), a.elems[1].clone()))
        }
        Expr::Lit(lit) => match &lit.lit {
            Lit::Int(_) => Some(closed(expr.clone(), expr.clone())),
            Lit::Str(s) => string_interval(s.value().trim()),
            _ => None,
        },
        _ => None,
    }
}

fn string_interval(s: &str) -> Option<Interval> {
    let lo = match s.as_bytes().first()? {
        b'[' => RelOp::Le,
        b'(' => RelOp::Lt,
        _ => return None,
    };
    let hi = match s.as_bytes().last()? {
        b']' => RelOp::Le,
        b')' => RelOp::Lt,
        _ => return None,
    };
    (|input: ParseStream| {
        let lower = if input.peek(Token![,]) {
            None
        } else {
            Some((input.parse()?, lo))
        };
        input.parse::<Token![,]>()?;
        let upper = if input.is_empty() {
            None
        } else {
            Some((input.parse()?, hi))
        };
        if lower.is_none() && upper.is_none() {
            return Err(input.error("empty interval"));
        }
        Ok(Interval { lower, upper })
    })
    .parse_str(&s[1..s.len() - 1])
    .ok()
}
