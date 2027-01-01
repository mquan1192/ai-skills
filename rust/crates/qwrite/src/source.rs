//! The text files the checks read, in any encoding `qlib::enc` knows. A file is never written back from here.
use qlib::enc::{self, Enc};
use qlib::err::QErr;
use std::path::Path;

/// Why a file that opens is still not read; it follows the file name in the messages.
pub const UNKNOWN: &str = "not text in an encoding q reads (UTF-8, UTF-16 with a BOM, Shift_JIS, EUC-JP, ISO-2022-JP)";

/// `UNKNOWN`, or for an Office file the command that shows its text.
fn unknown(path: &str) -> String {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    if ["docx", "pptx", "xlsx"].contains(&ext.as_str()) {
        return format!("a .{ext} file, not text. Fix: q review doc-scan {path} --text shows its text; save it as a text file without the [place] marks");
    }
    UNKNOWN.to_owned()
}

/// The text without its BOM, line ends as they are.
pub fn read(path: &str) -> Result<(String, Enc), QErr> {
    enc::read_any(Path::new(path))?.ok_or_else(|| QErr::failed(unknown(path)))
}

/// `read` for the commands whose error line does not name the file itself.
pub fn read_named(path: &str) -> Result<String, QErr> {
    let text = enc::read_any(Path::new(path))?.ok_or_else(|| QErr::failed(format!("{path}: {}", unknown(path))))?;
    Ok(text.0)
}
