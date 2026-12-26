# safety-tags (formerly tag-std)

## Project background

This project aims to provide an annotation-based approach to managing safety-related comments in unsafe Rust code. It has three main objectives:
- The annotation system should be user-friendly and compatible with existing developer workflows.
- The annotations should be syntactically checkable by the compiler, thereby enabling standardized usage.
- If sufficiently precise, the annotations could also support formal verification, for example by being extended into contracts. However, this is not required for general projects.

See the [RFC](https://github.com/rust-lang/rfcs/pull/3842), [pre-RFC](docs/pre-RFC.md) and [Rust Internals discussion](https://internals.rust-lang.org/t/pre-rfc-safety-property-system/23252) for more details.

The project is named tag-std because it was originally intended to standardize safety property annotations for unsafe code within the Rust core and standard libraries through a simple yet precise tag-based approach. We have already defined a set of [primitive safety properties](docs/primitive-sp.md) to describe the safety concerns associated with unsafe APIs in the standard library. This [webpage](https://unsafety-propagation-graph.vercel.app/) serves as an interactive visualization of unsafety propagation graph. In addition, we have developed a systematic method to detect annotation discrepancies through program analysis, demonstrating the effectiveness of safety tags. For more details, please refer to our paper:
- "[Annotating and Auditing the Safety Properties of Unsafe Rust](https://arxiv.org/abs/2504.21312)", Zihao Rao, Hongliang Tian, Xin Wang, **Hui Xu**, _arXiv:2504.21312_, 2025.

With the static linter [safety-tool](https://github.com/safer-rust/safety-tags/tree/backup/safety-tool), we are also exploring the application of this approach to Rust projects beyond the standard library, including [Rust-for-Linux](https://github.com/rust-for-linux) and [Asterinas](https://github.com/asterinas/asterinas). You can find all of our contributions and fixes in [track-record](https://github.com/safer-rust/track-record).

## Getting started

This function requires a nonzero length so that `len - 1` is safe.
If it returns `true`, the index must be less than `len`.

```rust
#![feature(register_tool)]
#![register_tool(rapx, safety)]

#[rapx::verify]
#[safety::requires(ValidNum(len > 0))]
#[safety::ensures(IndexInBound(index, len) if return)]
pub fn is_in_bounds(index: &usize, len: usize) -> bool {
    *index <= len - 1
}
```

See how [RAPx, Kani and Verus](examples/README.md) verify this contract.
Run the workspace tests with `cargo +stable test --workspace --locked`.

## Reference

- [Origin of safety properties](docs/sp-origin.md)
- [Standard library contracts](contracts)
- [Tag definitions and verification rules](docs/reference.md)
- [Integrating another verifier](docs/reference.md#using-the-rules-in-another-verifier)
