//! Check examples/common/is_in_bounds.rs with Kani.
#[path = "../common/mod.rs"]
mod common;

use quote::ToTokens;

fn main() {
    let common::Example {
        function,
        requires,
        ensures,
    } = common::example(include_str!("../common/is_in_bounds.rs"));
    let name = &function.sig.ident;
    let source = function.to_token_stream();
    println!(
        r#"{source}

#[kani::proof]
fn check_is_in_bounds() {{
    let (value, len): (usize, usize) = kani::any();
    let index = &value;
    kani::assume({requires});
    let result = {name}(index, len);
    assert!({ensures});
}}"#
    );
}
