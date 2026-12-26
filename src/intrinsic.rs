//! Queries whose answers depend on the verifier's memory model.

/// Storage at a pointer in the current state. The verifier must use provenance
/// and check any requested allocator before returning a region. A numeric
/// address match alone cannot establish either fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allocation {
    /// The verifier established that the storage cannot satisfy the request.
    Rejected,
    /// Accepted storage and the pointer's byte offset from its base.
    /// The offset may exceed the size. A pointer before the base is rejected.
    Region { size_bytes: u64, offset_bytes: u64 },
}

/// Initialized prefix for the requested type. Both lengths count elements.
/// The prefix must already account for type validity and any gaps.
pub struct Initialized {
    pub live: bool,
    pub maybe_uninit: bool,
    pub initialized: u64,
    pub offset: u64,
}

pub(crate) fn count<T, D>(
    expr: Option<&crate::ir::ContractExpr<T, D>>,
    default: u64,
    resolve: impl FnOnce(&crate::ir::ContractExpr<T, D>) -> Option<u64>,
) -> Option<u64> {
    match expr {
        Some(n) => resolve(n),
        None => Some(default),
    }
}
