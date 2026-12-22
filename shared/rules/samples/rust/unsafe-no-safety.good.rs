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
