//! Safety contracts for Rust and reusable predicates for verification tools.
//!
//! A safety tag names a property such as pointer alignment or a valid slice index.
//! This crate defines the tags and their checks. The verifier resolves program
//! values and proves that the checks hold.
//!
//! # Declare a contract
//!
//! The safe method below belongs to an unsafe trait. For a nonzero length,
//! implementors must guarantee that a `true` result implies `*self < len`.
//! A `false` result makes no promise about the index.
//!
//! ```text
//! pub unsafe trait SliceIndex {
//!     #[safety::requires(ValidNum(len > 0))]
//!     #[safety::ensures(IndexInBound(self, len) if return)]
//!     fn is_in_bounds(&self, len: usize) -> bool;
//! }
//! ```
//!
//! [RAPx](https://github.com/safer-rust/safety-tags/blob/main/demo/rapx/src/lib.rs)
//! reads these annotations and checks the `unsafe impl`. The
//! [Kani harness](https://github.com/safer-rust/safety-tags/blob/main/tests/kani/proof.rs)
//! expresses the same contract with a conditional assertion using
//! the Rust predicates directly.
//!
//! ```
//! use safety_tags::spec::IndexInBound;
//!
//! assert!(IndexInBound::check_index(3, 4));
//! assert!(!IndexInBound::check_index(4, 4));
//! ```
//!
//! # Integrate a verifier
//!
//! Use [`spec`] for the tag catalog and predicate implementations.
//! To process source annotations, parse `safety::` or `rapx::` attributes with
//! [`syntax`] and resolve their operands with [`bind`] to build [`ir`] properties.
//! [`ir::Property::check`] passes each [`spec::CheckRequest`] to your verifier.
//! This example handles constant addresses and returns `None` for other inputs.
//!
//! ```
//! use safety_tags::{PropertyKind, ir::{ContractExpr, Property, PropertyArg},
//!     spec::CheckRequest};
//!
//! let p = Property::<u8, u8, u8>::new_atom(PropertyKind::NonNull,
//!     vec![PropertyArg::Expr(ContractExpr::Const(42))]);
//! let verdict = p.check(|request| {
//!     let CheckRequest::NonNull(args) = request else { return None };
//!     args.check(|p| match p.expr()? {
//!         ContractExpr::Const(address) => (*address).try_into().ok(),
//!         _ => None,
//!     })
//! });
//! assert_eq!(verdict, Some(true));
//! ```

//!
//! For symbolic values, use [`ir::Property::check_using`] to combine conditions
//! for your solver. See the [contract reference](https://github.com/safer-rust/safety-tags/blob/main/docs/reference.md)
//! for the inputs required by each check.

pub mod bind;
pub mod intrinsic;
pub mod ir;
pub mod json;
pub mod logic;
pub mod spec;
pub mod syntax;

// Preserve the public imports used by contract authors and verifier backends.
pub use bind::{expand, invariants};
pub use logic::{formula, layout, numeric, ownership, predicate, strings};
pub use syntax::{compound, expression};

/// Loop source forms and their binding operations.
pub mod loops {
    pub use crate::bind::loops::*;
    pub use crate::syntax::loops::*;
}

pub use safety_tags_macros::{requires, tag};
pub use spec::{ArgKind, ContractKind, PropertyKind, PropertySpec};

/// The `Ident` a contract uses for the `'static` lifetime. `'static` is a Rust
/// keyword, so after the leading `'` is stripped it cannot be a plain ident
/// token; the attribute and JSON parsers map it to this name.
pub const STATIC_LIFETIME_IDENT: &str = "static_lifetime";

/// Whether a contract lifetime ident is the keyword-safe `'static` placeholder.
pub fn is_static_lifetime_ident(name: &str) -> bool {
    name == STATIC_LIFETIME_IDENT
}
