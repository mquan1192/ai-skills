//! Shared helpers of the q-write integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

pub use qlib::pyjson::{self, Value};

/// A scratch folder, removed at the end of the test.
pub struct Tmp(PathBuf);

impl Tmp {
    pub fn new() -> Tmp {
        static N: AtomicUsize = AtomicUsize::new(0);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let name = format!("qwrite-test-{}-{}-{nanos}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir(&dir).unwrap();
        Tmp(dir)
    }

    pub fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }

    pub fn write(&self, name: &str, data: impl AsRef<[u8]>) -> String {
        let path = self.path(name);
        std::fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `q write <argv>` -> (stdout, stderr, code).
pub fn run(argv: &[&str]) -> (String, String, i32) {
    // the capture buffer is one per process: one command at a time
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let argv: Vec<String> = std::iter::once("write").chain(argv.iter().copied()).map(str::to_owned).collect();
    qlib::out::capture(|| qwrite::dispatch(&argv))
}

pub fn json(s: &str) -> Value {
    pyjson::loads(s).unwrap_or_else(|e| panic!("not JSON ({e}): {s}"))
}

/// Rule codes of the `FAIL X:` / `CHECK X:` lines (mail, translate, glossary).
pub fn rules(out: &str) -> BTreeSet<String> {
    out.lines()
        .filter(|l| l.starts_with("FAIL ") || l.starts_with("CHECK "))
        .map(|l| l.split_whitespace().nth(1).unwrap().trim_end_matches(':').to_owned())
        .collect()
}

/// Rule codes of the lines after the summary line (report, storyline).
pub fn rules_after_summary(out: &str) -> BTreeSet<String> {
    out.lines()
        .skip(1)
        .filter(|l| l.starts_with("FAIL") || l.starts_with("CHECK"))
        .map(|l| l.split_whitespace().nth(1).unwrap().to_owned())
        .collect()
}

/// A Word file: paragraphs as (style id, text), then one table. Returns its path.
pub fn docx(d: &Tmp, name: &str, paras: &[(&str, &str)], rows: &[&[&str]]) -> String {
    let run = |t: &str| format!("<w:r><w:t>{t}</w:t></w:r>");
    let mut body = String::new();
    for (style, t) in paras {
        body += &format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{}</w:p>", run(t));
    }
    if !rows.is_empty() {
        body += "<w:tbl>";
        for row in rows {
            let cells: String = row.iter().map(|c| format!("<w:tc><w:p>{}</w:p></w:tc>", run(c))).collect();
            body += &format!("<w:tr>{cells}</w:tr>");
        }
        body += "</w:tbl>";
    }
    docx_xml(d, name, &body)
}

/// A Word file with this XML as its body.
pub fn docx_xml(d: &Tmp, name: &str, body: &str) -> String {
    let ns = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
    // the style ids of a Japanese or Vietnamese Word
    let styles = format!("<w:styles {ns}><w:style w:styleId=\"1\"><w:name w:val=\"heading 1\"/></w:style></w:styles>");
    let member = |name: &str, xml: String| qlib::zipx::Member { name: name.to_owned(), data: xml.into_bytes(), deflate: false, mode: None };
    let members = [
        member("word/document.xml", format!("<w:document {ns}><w:body>{body}</w:body></w:document>")),
        member("word/styles.xml", styles),
    ];
    d.write(name, qlib::zipx::to_bytes(&members).unwrap())
}
