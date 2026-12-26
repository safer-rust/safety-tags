use vstd::prelude::*;

verus! {

// The verifier has already identified the allocation and accepted its storage.
proof fn check_allocation_extent(base: int, size: int, start: int, bytes: int) {
    let end = start + bytes;
    let limit = base + size;
    let covered = safety_tags_verus::allocated_interval!(base, start, end, limit);
    assert(covered == (0 <= bytes && base <= start && bytes <= size - (start - base)));
}

proof fn check_initialized_prefix(len: int, count: int, initialized: int)
    requires 0 <= count,
{
    let covered = safety_tags_verus::initialized_prefix!(len, count, initialized);
    let limit = if len < initialized { len } else { initialized };
    assert(covered == (count <= limit));
}

proof fn check_overlap(a: int, n: int, b: int, m: int) {
    let end_a = a + n;
    let end_b = b + m;
    let disjoint = safety_tags_verus::disjoint_bytes!(a, end_a, b, end_b);
    let indices = safety_tags_verus::indices_overlap!(a, end_a, b, end_b);
    assert(disjoint == (n <= 0 || m <= 0 || !indices));
    assert(indices == (b - a < n && a - b < m));
}

}
