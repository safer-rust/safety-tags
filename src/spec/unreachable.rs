use super::Unreachable;
use crate::formula::Logic;

impl Unreachable {
    /// False on every execution. Only an infeasible path satisfies the obligation.
    pub fn condition<D: Logic>(d: &D) -> D::Bool
    where
        D::Bool: std::ops::Not<Output = D::Bool>,
    {
        !d.truth()
    }
}

impl super::Unreachable {
    pub const fn check_bound<'a, T, D, R>(_args: &super::UnreachableArgs<'a, T, D, R>) -> bool {
        false
    }
}
