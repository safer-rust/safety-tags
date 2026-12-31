impl<T, D, R> super::UninitArgs<'_, T, D, R> {
    /// The host checks whether producing an uninitialized value is valid for
    /// this type. Missing type or layout evidence leaves the hazard unresolved.
    pub fn check(&self, permits_uninit: impl FnOnce(&T) -> Option<bool>) -> Option<bool> {
        permits_uninit(&self.t)
    }
}
