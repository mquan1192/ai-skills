//! Random tokens (C-RAND-1). Source: `uuid.uuid4`, `secrets.token_hex`.

use crate::err::QErr;

fn bytes(n: usize) -> Result<Vec<u8>, QErr> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| QErr::failed(format!("random source: {e}")))?;
    Ok(b)
}

/// `secrets.token_hex(n)`: `2n` lower-case hex characters.
pub fn token_hex(n: usize) -> Result<String, QErr> {
    Ok(bytes(n)?.iter().map(|x| format!("{x:02x}")).collect())
}

/// `str(uuid.uuid4())`: `xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`.
pub fn uuid4() -> Result<String, QErr> {
    let mut b = bytes(16)?;
    if let Some(x) = b.get_mut(6) {
        *x = (*x & 0x0f) | 0x40;
    }
    if let Some(x) = b.get_mut(8) {
        *x = (*x & 0x3f) | 0x80;
    }
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let p = |a: usize, z: usize| h.get(a..z).unwrap_or("");
    Ok(format!("{}-{}-{}-{}-{}", p(0, 8), p(8, 12), p(12, 16), p(16, 20), p(20, 32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes() -> Result<(), QErr> {
        assert_eq!(token_hex(4)?.len(), 8);
        let u = uuid4()?;
        assert_eq!(u.len(), 36);
        assert_eq!(u.get(14..15), Some("4"));
        assert!(matches!(u.get(19..20), Some("8" | "9" | "a" | "b")));
        Ok(())
    }
}
