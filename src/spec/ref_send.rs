use super::{ContainNoType, RefSend};

impl RefSend {
    /// Checked when shared access requires all interior mutation to be synchronized.
    pub fn check(evidence: super::Contains) -> Option<bool> {
        ContainNoType::check(evidence)
    }
}

impl super::RefSend {
    pub fn check_bound<'a, T, D, R>(
        args: &super::RefSendArgs<'a, T, D, R>,
        unsynchronized: impl FnOnce(&T) -> super::Contains,
    ) -> Option<bool> {
        RefSend::check(unsynchronized(&args.t))
    }
}
