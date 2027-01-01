use super::{ContainNoType, RefSend};

impl RefSend {
    /// Checked when shared access requires all interior mutation to be synchronized.
    pub fn check(evidence: super::Contains) -> Option<bool> {
        ContainNoType::check(evidence)
    }
}
