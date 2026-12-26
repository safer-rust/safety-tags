use super::{ContainNoType, RefSend};

impl RefSend {
    /// Checked when shared access requires all interior mutation to be synchronized.
    pub fn check(evidence: super::Contains) -> Option<bool> {
        ContainNoType::check(evidence)
    }
}

impl<T, D, R> super::RefSendArgs<'_, T, D, R> {
    pub fn check(&self, unsynchronized: impl FnOnce(&T) -> super::Contains) -> Option<bool> {
        RefSend::check(unsynchronized(&self.t))
    }
}
