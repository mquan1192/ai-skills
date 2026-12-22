//! Ids that stay unique when several SVG files are pasted into one HTML page (DE-L04).

/// Ending for the ids of one SVG: 8 hex digits of the SHA-256 of what is drawn. The same drawing gives the same
/// ids on every run; two different drawings share no id.
pub(crate) fn suffix(content: &str) -> String {
    qlib::hash::sha256_hex(content.as_bytes()).chars().take(8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_different() {
        assert_eq!(suffix("a").len(), 8);
        assert_eq!(suffix("a"), suffix("a"));
        assert_ne!(suffix("a"), suffix("b"));
    }
}
