pub fn first(v: &[u32]) -> u32 {
    assert!(!v.is_empty(), "slice must not be empty");
    unsafe { *v.as_ptr() }
}

pub struct Handle {
    raw: *mut u8,
}

// handles move between threads
unsafe impl Send for Handle {}

pub fn second(v: &[u32]) -> u32 {
    assert!(v.len() > 1, "slice needs two items, got {}", v.len());
    // SAFETY: the length was checked above.

    let x = unsafe { *v.as_ptr().add(1) };
    x
}
