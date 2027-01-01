impl super::Uninit {
    /// Preserve a failed type validity query as unknown.
    pub fn check<E>(validity: Result<bool, E>) -> Option<bool> {
        validity.ok()
    }
}
