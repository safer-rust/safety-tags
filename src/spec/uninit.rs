impl super::Uninit {
    /// The host checks whether producing an uninitialized value is valid for
    /// this type. Missing type or layout evidence leaves the hazard unresolved.
    pub fn check_bound<'a, T, D, R>(
        args: &super::UninitArgs<'a, T, D, R>,
        permits_uninit: impl FnOnce(&T) -> Option<bool>,
    ) -> Option<bool> {
        permits_uninit(&args.t)
    }
}
