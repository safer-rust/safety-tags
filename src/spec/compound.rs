//! Built-in compounds share the syntax of user-defined `tag!` contracts.
//! The macro compiles the boolean tree and parameter references into Rust.
use safety_tags_macros::define_compounds;

define_compounds! {
    /// The type occupies zero bytes.
    ZST<T>() {
        Size::<T>(0)
    }

    /// The type occupies at least one byte.
    NonZST<T>() {
        ValidNum(size_of(T) != 0)
    }

    /// The pointer can be safely dereferenced: in-bounds and within a live allocation.
    Deref<T = pointee(p)>(p: Ptr, n: Expr = 1) {
        Allocated::<T>(p, n) && InBound::<T>(p, n)
    }

    /// A valid pointer (valid for reads/writes): non-null, and dereferenceable
    /// (in-bounds within a live allocation) — vacuously satisfied for a zero-byte access, where
    /// non-nullness alone suffices ("every non-null pointer is valid for size-0
    /// accesses"; a null pointer is *never* valid).
    ValidPtr<T = pointee(p)>(p: Ptr, n: Expr = 1) {
        NonNull(p) && (ZST::<T>() || ValidNum(n == 0) || Deref::<T>(p, n))
    }

    /// A raw pointer meets all requirements for sound `&T`/`&mut T` conversion:
    /// initialized, valid (non-null + dereferenceable), aligned, no aliasing
    /// conflict.
    Ptr2Ref<T = pointee(p)>(p: Ptr) {
        Init::<T>(p, 1) && ValidPtr::<T>(p, 1) && Align::<T>(p) && Alias(p)
    }

    /// A raw pointer meets all requirements for sound `&MaybeUninit<T>` /
    /// `&mut MaybeUninit<T>` conversion: type-valid (the content need *not* be
    /// initialized — `Init` is deliberately absent), valid (non-null +
    /// dereferenceable), aligned, no aliasing conflict.
    Ptr2RefUninit<T = pointee(p)>(p: Ptr) {
        Typed::<T>(p) && ValidPtr::<T>(p, 1) && Align::<T>(p) && Alias(p)
    }

    /// Dropping `*p` (e.g. `ManuallyDrop::drop(&mut slot)`): the pointee is a valid
    /// value (`ValidPtr`), and after the drop the freed memory must not be used
    /// again (`Alias` hazard — the `ManuallyDrop` wrapper stays live, so a later use
    /// reads through the freed allocation).
    Drop<T = pointee(p)>(p: Ptr) {
        ValidPtr::<T>(p) && Alias(p)
    }

    /// Check pointer alignment and accessible bytes required by a layout. This
    /// does not establish the allocator's full layout-fit condition.
    Layout(p: Ptr, layout: Ptr) {
        ValidNum(p % layout.align() == 0) && Allocated::<u8>(p, layout.size(), Global)
    }

    /// A pointer to an unsized value whose metadata is read (`size_of_val`,
    /// `align_of_val`, `for_value_raw`, `min_align_of_val`). Enforces non-null;
    /// the pointee's alignment/validity is not checked because the single-argument
    /// form carries no element type.
    ValidTraitObj(p: Ptr) {
        NonNull(p)
    }

    /// `InBound` with ZST-aware element counting: `0` elements when `T` is a
    /// zero-sized type (so the bounds check is vacuous and never divides by
    /// `size_of(T)`), otherwise `(end_or_len - ptr) / size_of(T)` elements.
    ZstAwareInBound<T>(ptr: Ptr, end_or_len: Expr) {
        let n = if size_of(T) == 0 { 0 } else { (end_or_len - ptr) / size_of(T) };
        InBound::<T>(ptr, n)
    }

    /// `Init` with ZST-aware element counting (the slice-iterator counterpart of
    /// [`ZstAwareInBound`]): `0` elements when `T` is zero-sized, otherwise
    /// `(end_or_len - ptr) / size_of(T)` elements.
    ZstAwareInit<T>(ptr: Ptr, end_or_len: Expr) {
        let n = if size_of(T) == 0 { 0 } else { (end_or_len - ptr) / size_of(T) };
        Init::<T>(ptr, n)
    }

    // Auto-trait contracts

    /// A raw pointer field `ptr` that is `Allocated` and `Owning` (discharged by the
    /// struct's `#[rapx::invariant(Allocated(ptr))]` / `#[rapx::invariant(Owning(ptr))]`
    /// annotations) and whose updates are read-only (`NoInternalMut`), exclusive
    /// (`UniInternalMut`), or atomic (`AtomicUpdate`).
    TamedRawPtr<T>(ptr: Ptr) {
        Allocated::<T>(ptr, 1) && Owning(ptr) && (NoInternalMut::<T>() || UniInternalMut::<T>() || AtomicUpdate::<T>())
    }
}
