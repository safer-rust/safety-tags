use super::{ContainNoType, Contains, NoRawPtr};

impl ContainNoType {
    /// Checked when a type must exclude a set of named types. Unresolved fields yield no verdict.
    pub fn check(evidence: Contains) -> Option<bool> {
        match evidence {
            Contains::Yes => Some(false),
            Contains::No => Some(true),
            Contains::Maybe => None,
        }
    }
}

impl NoRawPtr {
    /// Checked when a type must contain no raw pointers, including nested fields.
    pub fn check(evidence: Contains) -> Option<bool> {
        ContainNoType::check(evidence)
    }
}

impl super::ContainNoType {
    /// Query the entire set of excluded types, including nested occurrences.
    pub fn check_bound<'a, T, D, R>(
        args: &super::ContainNoTypeArgs<'a, T, D, R>,
        contains: impl FnOnce(&T, &[&str]) -> Contains,
    ) -> Option<bool> {
        ContainNoType::check(contains(&args.t, &args.excluded))
    }
}
impl super::NoRawPtr {
    pub fn check_bound<'a, T, D, R>(
        args: &super::NoRawPtrArgs<'a, T, D, R>,
        contains_raw_pointer: impl FnOnce(&T) -> Contains,
    ) -> Option<bool> {
        NoRawPtr::check(contains_raw_pointer(&args.t))
    }
}
