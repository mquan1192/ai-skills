/// Reads the value behind `p`.
///
/// # Safety
/// `p` is non-null and aligned, and points to an initialised `u32`.
pub unsafe fn read(p: *const u32) -> u32 {
    // SAFETY: the caller upholds the contract above.
    unsafe { *p }
}

pub fn first(v: &[u32]) -> Option<u32> {
    if v.is_empty() {
        return None;
    }
    // SAFETY: `v` is not empty, so its pointer is valid for one read;
    // the read does not outlive the borrow of `v`.
    let x = unsafe { read(v.as_ptr()) };
    Some(x)
}

pub struct Handle {
    raw: *mut u8,
}

// SAFETY: `raw` belongs to this `Handle` alone.
unsafe impl Send for Handle {}

// Writing unsafe { } in a comment is not a finding.
pub fn raw(h: &Handle) -> *mut u8 {
    h.raw
}

pub fn forms(v: &[u32; 4]) -> u32 {
    // SAFETY: the pointer comes from a reference.
    let first =
        unsafe { read(v.as_ptr()) };
    /* SAFETY: as above. */
    let second = unsafe { read(v.as_ptr()) };
    // Safety: as above.
    #[allow(unused_unsafe)]
    let third = unsafe { read(v.as_ptr()) };
    let text = "unsafe { } in a string";
    // SAFETY: as above.
    u32::max(
        unsafe { read(v.as_ptr()) },
        first + second + third + text.len() as u32,
    )
}
