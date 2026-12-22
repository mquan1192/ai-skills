//! The text files the checks read, in any encoding `qlib::enc` knows. A file is never written back from here.
use qlib::enc::{self, Enc};
use qlib::err::QErr;
use std::path::Path;

/// Why a file that opens is still not read; it follows the file name in the messages.
pub const UNKNOWN: &str = "not text in an encoding q reads (UTF-8, UTF-16 with a BOM, Shift_JIS, EUC-JP, ISO-2022-JP)";

/// The text without its BOM, line ends as they are.
pub fn read(path: &str) -> Result<(String, Enc), QErr> {
    enc::read_any(Path::new(path))?.ok_or_else(|| QErr::failed(UNKNOWN))
}

/// `read` for the commands whose error line does not name the file itself.
pub fn read_named(path: &str) -> Result<String, QErr> {
    let text = enc::read_any(Path::new(path))?.ok_or_else(|| QErr::failed(format!("{path}: {UNKNOWN}")))?;
    Ok(text.0)
}
