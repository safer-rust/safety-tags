// Alignment alone permits a null address. No pointer is dereferenced.
#[safety_tags::requires(Align::<u32>(p))]
fn aligned_address(p: *const u8) {
    assert_eq!(p.addr() % align_of::<u32>(), 0);
    kani::cover!(p.is_null(), "an aligned address can be null");
}

#[kani::proof_for_contract(aligned_address)]
fn verify_align() {
    aligned_address(core::ptr::without_provenance(kani::any()));
}

// Non-nullness alone does not guarantee alignment for a word.
#[safety_tags::requires(NonNull(p))]
fn non_null_address(p: *const u8) {
    assert!(!p.is_null());
    kani::cover!(
        p.addr() % align_of::<u32>() != 0,
        "a non-null address can be misaligned"
    );
}

#[kani::proof_for_contract(non_null_address)]
fn verify_non_null() {
    non_null_address(core::ptr::without_provenance(kani::any()));
}

#[safety_tags::requires(Null(p))]
fn null_address(p: *const u8) {
    assert_eq!(p.addr(), 0);
    kani::cover!(p.is_null(), "the null precondition is reachable");
}

#[kani::proof_for_contract(null_address)]
fn verify_null() {
    null_address(core::ptr::without_provenance(kani::any()));
}

#[safety_tags::requires(Size::<u32>(bytes))]
fn word_size(bytes: usize) {
    assert_eq!(bytes, 4);
    kani::cover!(bytes == 4, "a word occupies four bytes");
}

#[kani::proof_for_contract(word_size)]
fn verify_size() {
    word_size(kani::any());
}

#[safety_tags::requires(ZST::<T>())]
fn empty_array<T>() {
    assert_eq!(size_of::<[T; 8]>(), 0);
    kani::cover!(size_of::<T>() == 0, "a zero-sized element is reachable");
}

#[kani::proof_for_contract(empty_array)]
fn verify_zst() {
    empty_array::<()>();
}

#[safety_tags::requires(NonZST::<T>())]
fn element_count<T>(bytes: usize) -> usize {
    bytes / size_of::<T>()
}

#[kani::proof_for_contract(element_count)]
fn verify_non_zst() {
    let bytes: usize = kani::any();
    assert_eq!(element_count::<u32>(bytes), bytes / 4);
}

#[safety_tags::requires(ValidNum(0 < n, n <= 8))]
fn last_index(n: usize) {
    assert!(n - 1 < 8);
    kani::cover!(n == 8, "the upper bound is inclusive");
}

#[kani::proof_for_contract(last_index)]
fn verify_valid_num() {
    last_index(kani::any());
}

#[safety_tags::requires(ValidSimdMask(mask))]
fn select_bytes(mask: [u8; 4], value: u8) {
    for index in 0..4 {
        let lane = mask[index];
        assert_eq!(lane & value, if lane == 0 { 0 } else { value });
    }
    kani::cover!(
        mask[0] == 0 && mask[1] == 255,
        "both lane values are reachable"
    );
}

#[kani::proof_for_contract(select_bytes)]
#[kani::unwind(6)]
fn verify_valid_simd_mask() {
    select_bytes(kani::any(), kani::any());
}
