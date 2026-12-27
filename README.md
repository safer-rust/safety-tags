<p align="center"><img src="https://raw.githubusercontent.com/safer-rust/safety-tags/main/logo.png" alt="safety-tags" width="60%"></p>

# safety-tags (formerly tag-std)

[![license: MPL 2.0](https://img.shields.io/badge/license-MPL%202.0-brightgreen)](./LICENSE-MPL) [![crates.io](https://img.shields.io/badge/crates.io-latest-orange)](https://crates.io/crates/safety-tags) [![docs.rs](https://img.shields.io/badge/docs-docs.rs-blue)](https://docs.rs/safety-tags)

## Project background

This project aims to provide an annotation-based approach to managing safety-related comments in unsafe Rust code. It has three main objectives:
- The annotation system should be user-friendly and compatible with existing developer workflows.
- The annotations should be syntactically checkable by the compiler, thereby enabling standardized usage.
- If sufficiently precise, the annotations could also support formal verification, for example by being extended into contracts. However, this is not required for general projects.

See the [RFC](https://github.com/rust-lang/rfcs/pull/3842), [pre-RFC](docs/pre-RFC.md) and [Rust Internals discussion](https://internals.rust-lang.org/t/pre-rfc-safety-property-system/23252) for more details.

The project is named tag-std because it was originally intended to standardize safety property annotations for unsafe code within the Rust core and standard libraries through a simple yet precise tag-based approach. We have already defined a set of [primitive safety properties](docs/primitive-sp.md) to describe the safety concerns associated with unsafe APIs in the standard library. This [webpage](https://unsafety-propagation-graph.vercel.app/) serves as an interactive visualization of unsafety propagation graph. In addition, we have developed a systematic method to detect annotation discrepancies through program analysis, demonstrating the effectiveness of safety tags. For more details, please refer to our paper:
- "[Annotating and Auditing the Safety Properties of Unsafe Rust](https://arxiv.org/abs/2504.21312)", Zihao Rao, Hongliang Tian, Xin Wang, **Hui Xu**, _arXiv:2504.21312_, 2025.

## Getting started

The safe method `SliceIndex::is_in_bounds` requires a nonzero length.
Implementors of this unsafe trait must guarantee that a `true` result
means the index is less than `len`.

```rust
#![feature(register_tool)]
#![register_tool(rapx, safety)]

/// # Safety
/// For nonzero lengths, returning true must guarantee a valid index.
pub unsafe trait SliceIndex {
    #[safety::requires(ValidNum(len > 0))]
    #[safety::ensures(IndexInBound(self, len) if return)]
    fn is_in_bounds(&self, len: usize) -> bool;
}

// SAFETY: For nonzero lengths, len - 1 is the last valid index.
#[rapx::verify]
unsafe impl SliceIndex for usize {
    fn is_in_bounds(&self, len: usize) -> bool {
        *self <= len - 1
    }
}
```

See how [RAPx and Kani](demo/README.md) verify this contract.
Run the workspace tests with `cargo +stable test --workspace --locked`.

## Reference

- [Origin of safety properties](docs/sp-origin.md)
- [Primitive safety properties](docs/primitive-sp.md)
- [Standard library contract files](contracts/)
- [Tag definitions and verification rules](docs/reference.md)
- [Integrating another verifier](docs/reference.md#using-the-rules-in-another-verifier)
