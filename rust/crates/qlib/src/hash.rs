//! SHA-256, the only hash of the tree (`hashlib.sha256`, 30 calls).

use crate::err::QErr;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `hashlib.sha256(b).hexdigest()`.
pub fn sha256_hex(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

/// SHA-256 of a file, read in blocks.
pub fn sha256_file(path: &Path) -> Result<String, QErr> {
    sha256_read(std::fs::File::open(path)?)
}

/// SHA-256 of what a reader gives, in blocks.
pub fn sha256_read(mut f: impl Read) -> Result<String, QErr> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(buf.get(..n).unwrap_or(&[]));
    }
    Ok(hex(&h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digest() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_read(&b"abc"[..]).unwrap(), sha256_hex(b"abc"));
    }
}
