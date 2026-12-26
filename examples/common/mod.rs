//! Lower the two attributes on is_in_bounds to verifier expressions.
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

pub struct Example {
    pub function: syn::ItemFn,
    pub requires: String,
    pub ensures: String,
}

pub fn example(source: &str) -> Example {
    let mut function: syn::ItemFn = syn::parse_str(source).unwrap();
    let attributes = std::mem::take(&mut function.attrs);
    let clause = |name| {
        let mut clauses = attributes.iter().filter_map(|attr| {
            syntax::parse_contract_attr(&attr.to_token_stream().to_string(), name).unwrap()
        });
        let clause = clauses.next().expect("missing contract attribute");
        assert!(clauses.next().is_none(), "expected one {name} clause");
        lower(clause).unwrap_or_else(|| panic!("unsupported {name} clause"))
    };
    Example {
        function,
        requires: clause("requires"),
        ensures: clause("ensures"),
    }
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
