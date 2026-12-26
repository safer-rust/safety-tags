//! Check the handwritten verifier examples against the safety-tags rules.
mod logic;

use logic::{Condition, RustExpr};
use quote::ToTokens;
use safety_tags::{
    bind::{self, Numbers},
    ir::{ContractExpr, ContractPlace, PropertyArg, guard_return},
    spec::{
        CheckHost, ComparisonOperands, IndexInBoundArgs, IndexInBoundEvidence, ValidNumArgs,
        ValidNumEvidence, find_spec,
    },
    syntax::{self, AttrProperty},
};

fn function(path: &str, name: &str) -> syn::ItemFn {
    let source = std::fs::read_to_string(path).unwrap();
    syn::parse_file(&source)
        .unwrap()
        .items
        .into_iter()
        .find_map(|item| match item {
            syn::Item::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {name} in {path}"))
}

fn condition(function: &syn::ItemFn, name: &str) -> syn::Expr {
    let mut clauses = function.attrs.iter().filter_map(|attr| {
        syntax::parse_contract_attr(&attr.to_token_stream().to_string(), name).unwrap()
    });
    let clause = clauses.next().expect("missing contract attribute");
    assert!(clauses.next().is_none(), "expected one {name} clause");
    let text = lower(clause).unwrap_or_else(|| panic!("unsupported {name} clause"));
    let mut expr = syn::parse_str(&text).unwrap();
    // Compare expression trees independently of redundant grouping in the renderer.
    struct Ungroup;
    impl syn::visit_mut::VisitMut for Ungroup {
        fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
            *expr = syntax::unparen(expr).clone();
            syn::visit_mut::visit_expr_mut(self, expr);
        }
    }
    syn::visit_mut::VisitMut::visit_expr_mut(&mut Ungroup, &mut expr);
    expr
}

#[test]
fn same_contract_and_body_in_all_three_examples() {
    let target = |path| {
        let mut f = function(path, "is_in_bounds");
        f.attrs
            .retain(|attr| attr.path().segments[0].ident == "safety");
        f
    };
    let rapx = target("examples/rapx/src/lib.rs");
    assert_eq!(target("examples/kani/range.rs"), rapx);
    assert_eq!(target("examples/verus/range.rs"), rapx);
}

#[test]
fn kani_assumes_requires_and_asserts_ensures() {
    let target = function("examples/kani/range.rs", "is_in_bounds");
    let requires = condition(&target, "requires");
    let ensures = condition(&target, "ensures");
    let proof = function("examples/kani/proof.rs", "check_is_in_bounds");
    let expected: syn::Block = syn::parse_quote!({
        let (value, len): (usize, usize) = kani::any();
        let index = &value;
        kani::assume(#requires);
        let result = range::is_in_bounds(index, len);
        assert!(#ensures);
    });
    assert_eq!(*proof.block, expected);
}

#[test]
fn verus_spec_matches_safety_tags() {
    let target = function("examples/verus/range.rs", "is_in_bounds");
    let requires = condition(&target, "requires");
    let ensures = condition(&target, "ensures");
    let expected: syn::Attribute = syn::parse_quote!(
        #[verus_spec(result => requires #requires, ensures #ensures,)]
    );
    assert!(
        target.attrs.contains(&expected),
        "expected {}",
        expected.to_token_stream()
    );
}

fn lower(clause: AttrProperty) -> Option<String> {
    let atom = bind::primitive(
        find_spec(&clause.tag)?,
        &clause.args,
        &Host,
        |_, _| false,
        |_, expr| Host.number(expr).map(PropertyArg::Expr),
        |_, _| None,
    )
    .ok()?;
    let mut properties = vec![atom];
    match clause.condition {
        Some(syntax::Condition::Return(expected)) => guard_return(expected, &mut properties),
        Some(syntax::Condition::Entry(_)) => return None,
        None => {}
    }
    let Condition(condition) = properties.pop()?.check_with(&RustExpr, &Host)?;
    Some(condition)
}

struct Host;
type Expr = ContractExpr<(), ()>;

fn arg(index: usize) -> Expr {
    Expr::Place(ContractPlace::arg(index))
}

impl Numbers<(), ()> for Host {
    fn place(&self, expr: &syn::Expr) -> Option<Expr> {
        let syn::Expr::Path(path) = expr else {
            return None;
        };
        match path.path.get_ident()?.to_string().as_str() {
            "index" => Some(arg(0)),
            "len" => Some(arg(1)),
            _ => None,
        }
    }

    fn ty(&self, _: &syn::Ident) -> Option<()> {
        None
    }
    fn limit(&self, _: &syn::Ident, _: &syn::Ident) -> Option<Expr> {
        None
    }
}

impl CheckHost<(), (), (), String> for Host {
    fn resolve_index_in_bound(
        &self,
        args: &IndexInBoundArgs<'_, (), (), ()>,
    ) -> Option<IndexInBoundEvidence<String>> {
        (args.index.expr()? == &arg(0) && args.len == &arg(1)).then(|| {
            IndexInBoundEvidence::Element {
                index: "*index".into(),
                len: "len".into(),
            }
        })
    }

    fn resolve_valid_num(
        &self,
        args: &ValidNumArgs<'_, (), (), ()>,
    ) -> Option<ValidNumEvidence<String>> {
        let [test] = args.condition else { return None };
        let Expr::Const(value) = test.rhs else {
            return None;
        };
        // guard_return encodes a boolean return test as a comparison with 0 or 1.
        let (lhs, rhs) = if test.lhs == arg(1) {
            ("len", value.to_string())
        } else if test.lhs == Expr::Place(ContractPlace::local(0, vec![])) && value <= 1 {
            ("result", (value == 1).to_string())
        } else {
            return None;
        };
        Some(ValidNumEvidence {
            operands: vec![ComparisonOperands {
                lhs: lhs.into(),
                rhs,
                exclusive_end: false,
            }],
        })
    }
}
