//! Bind the two safety tags used by the index example.
use quote::ToTokens;
pub use safety_tags::spec::{Allocated, IndexInBound, Init, NonOverlap};
use safety_tags::spec::{CheckKind, PropertyKind, find_spec};
use safety_tags::syntax::{self, AttrProperty, Condition};
use syn::{BinOp, Expr, ItemFn, Lit, parse_quote};

fn take_clause(function: &mut ItemFn, name: &str) -> AttrProperty {
    let mut clauses = function.attrs.iter().enumerate().filter_map(|(i, attr)| {
        syntax::parse_contract_attr(&attr.to_token_stream().to_string(), name)
            .unwrap()
            .map(|clause| (i, clause))
    });
    let (i, clause) = clauses.next().expect("missing contract attribute");
    assert!(clauses.next().is_none(), "expected one {name} clause");
    function.attrs.remove(i);
    clause
}

// This adapter handles only the two single-signature predicates below.
// Memory queries require a verifier-specific implementation.
fn predicate(clause: &AttrProperty) -> PropertyKind {
    let spec = find_spec(&clause.tag).expect("unknown safety tag");
    assert_eq!(
        spec.checks,
        &[CheckKind::Predicate],
        "expected a single Rust predicate"
    );
    spec.kind
}

// Restrict ValidNum to a scalar comparison. Arbitrary Rust expressions
// could introduce side effects or change the contract's arithmetic.
fn scalar_comparison(expr: &Expr) -> bool {
    let Expr::Binary(test) = expr else {
        return false;
    };
    matches!(
        test.op,
        BinOp::Eq(_) | BinOp::Ne(_) | BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_)
    ) && matches!(&*test.left, Expr::Path(p) if p.path.is_ident("len"))
        && matches!(&*test.right, Expr::Lit(lit) if matches!(lit.lit, Lit::Int(_)))
}

pub fn bind(mut function: ItemFn, check_index: fn(&Expr, &Expr) -> Expr) -> (ItemFn, Expr, Expr) {
    let pre = take_clause(&mut function, "requires");
    let post = take_clause(&mut function, "ensures");
    let requires = match (predicate(&pre), pre.args.as_slice(), pre.condition) {
        (PropertyKind::ValidNum, [test], None) if scalar_comparison(test) => test.clone(),
        _ => panic!("expected ValidNum comparing len to an integer literal"),
    };
    let check = match (predicate(&post), post.args.as_slice()) {
        (PropertyKind::IndexInBound, [Expr::Path(index), Expr::Path(len)])
            if index.path.is_ident("index") && len.path.is_ident("len") =>
        {
            check_index(&parse_quote!(*#index), &parse_quote!(#len))
        }
        _ => panic!("expected IndexInBound(index, len)"),
    };
    let ensures = match post.condition {
        Some(Condition::Return(true)) => parse_quote!(!result || (#check)),
        Some(Condition::Return(false)) => parse_quote!(result || (#check)),
        Some(Condition::Entry(_)) => panic!("unsupported entry guard"),
        None => check,
    };
    (function, requires, ensures)
}
