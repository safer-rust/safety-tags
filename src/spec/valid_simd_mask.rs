use super::ValidSimdMask;
use crate::ir::PropertyArg;

impl ValidSimdMask {
    /// Check integer lanes using the element type's own bit width.
    pub fn check<I: Copy + Eq + From<bool> + std::ops::Not<Output = I>>(lanes: &[I]) -> bool {
        let zero = I::from(false);
        Self::check_lanes(lanes, &zero, &!zero, I::eq).unwrap_or(false)
    }

    /// A mask is nonempty and each lane equals zero or all ones.
    /// The caller supplies equality and the bit patterns for the lane type.
    pub fn check_lanes<I, B>(
        lanes: &[I],
        zero: &I,
        all_ones: &I,
        equal: impl Fn(&I, &I) -> B,
    ) -> Option<B>
    where
        B: std::ops::BitOr<Output = B> + std::ops::BitAnd<Output = B>,
    {
        lanes
            .iter()
            .map(|lane| equal(lane, zero) | equal(lane, all_ones))
            .reduce(|a, b| a & b)
    }
}

impl super::ValidSimdMask {
    pub fn check_bound<'a, T, D, R, I: Copy + Eq + From<bool> + std::ops::Not<Output = I>>(
        args: &super::ValidSimdMaskArgs<'a, T, D, R>,
        lanes: impl FnOnce(&PropertyArg<T, D, R>) -> Option<Vec<I>>,
    ) -> Option<bool> {
        Some(ValidSimdMask::check(&lanes(args.mask)?))
    }
}
