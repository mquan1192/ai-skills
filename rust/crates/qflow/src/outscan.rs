//! Port of plugins/q-flow/scripts/cardflow/outscan.py @b900e0a37dc4 (RS-07).
//!
//! Scans a deliverable before `[DONE]` or before it is sent. Read only. Two kinds of finding, reported as
//! `<file>:<line>  <code>`; the value or word that matched is NEVER printed:
//!
//! - `SECRET-<rule>`: credentials, found with the secret rules of the gate (`core::SECRET_RULES`);
//! - `WORD`: a word of the user's private word list, a plain text file outside the shared files: one word per line,
//!   `#` starts a comment. Its path is config `outscan.words_file` (default `.workflow/local/outscan-words.txt`,
//!   relative to the project root; an absolute path is accepted). No such file: the word scan is skipped and the
//!   summary says so. ASCII-only words match as whole words (no letter or digit around), other words as substrings;
//!   both ignore case.
//!
//! Files: a folder is listed with `core::path_list_under` (zones.ignore names are skipped; a link inside stops the
//! command with exit 2). Text is UTF-8, or UTF-16 with a byte order mark. `.docx` / `.xlsx` / `.pptx`: every `.xml`
//! part, text per paragraph / cell, reported as `<file>!<part>:<n>`. What cannot be scanned (binary with a NUL byte,
//! pdf / old Office / archives, larger than `outscan.max_kb` KB, default 5120) is listed as "NOT SCANNED" with the
//! reason and the summary says PARTIAL; images and programs hold no text and are only counted.
//!
//! Output: at most 40 lines; `--out FILE` writes the full report to a NEW file inside the project; `--json` prints one
//! JSON object. Exit code: 0 no hit (also when some files were not scanned), 1 at least one hit, 2 cannot run.

use crate::core::{self, CFG_REL, Project, message_of, out, prop, s};
use crate::trash;
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::{Kind, QErr, finish};
use qlib::pyjson::{self, Map, Value};
use qlib::re::{self, Re, StaticRe, flags};
use qlib::{fs as qfs, html, obj, re_static, text, zipx};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const DEFAULT_WORDS_FILE: &str = ".workflow/local/outscan-words.txt";
const DEFAULT_MAX_KB: u64 = 5120;
/// Lines of a summary on the screen.
pub const MAX_LINES: usize = 40;
/// Characters of a JSON answer on the screen.
pub const MAX_CHARS: usize = 30000;
const JSON_ITEMS: usize = 200;
const MEDIA_EXT: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "tif", "tiff", "exe", "dll", "pdb", "obj", "lib", "mp4", "mp3",
    "wav", "pyc", "gcda", "gcno",
];
const DOC_BIN_EXT: &[&str] = &["pdf", "xls", "doc", "ppt", "vsdx", "zip", "7z", "gz", "rar", "msg"];
const OFFICE_EXT: &[&str] = &["docx", "xlsx", "pptx", "xlsm", "docm", "pptm"];
/// The elements that hold one paragraph, shared string or cell.
const UNITS: &[&str] = &["w:p", "a:p", "si", "c"];

re_static!(BREAK_RE, r"<(?:w:tab|w:br|w:cr|a:br)\b[^>]*/>");
re_static!(TAG_RE, r"<[^>]*>");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&BREAK_RE, &TAG_RE]
}

const HELP_TEXT: &str = include_str!("data/help/outscan.txt");
const SPEC: Spec = Spec::new(
    "q flow outscan",
    &[Opt::flag("help").short('h'), Opt::flag("json"), Opt::value("out")],
    &[Pos::one_or_more("path")],
);

/// "Cannot run" (exit code 2); the message includes the fix.
fn usage<T>(text: impl Into<String>) -> Result<T, QErr> {
    Err(QErr::usage(text))
}

/// The Python class name of a file error, as the messages show it.
pub fn error_class(e: &io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::PermissionDenied => "PermissionError",
        ErrorKind::NotFound => "FileNotFoundError",
        ErrorKind::AlreadyExists => "FileExistsError",
        ErrorKind::IsADirectory => "IsADirectoryError",
        ErrorKind::NotADirectory => "NotADirectoryError",
        _ => "OSError",
    }
}

/// The options of a command that used plain argparse. `Err(code)`: the help or the usage error is printed.
pub fn options(spec: &Spec, help: &str, argv: &[String]) -> Result<Args, i32> {
    match args::parse(spec, argv) {
        Ok(Some(a)) if !a.flag("help") => Ok(a),
        Err(e) if !argv.iter().any(|w| w == "-h" || w == "--help") => Err(finish(Err(e))),
        _ => {
            qlib::out::text(help);
            Err(0)
        }
    }
}

// ---------------------------------------------------------------- word list

/// One private word. There is no `Debug`: a word must not reach any output.
pub struct Word {
    rx: Re,
    whole: bool,
}

impl Word {
    /// The edges of a whole word are tested by hand: as look-arounds they would need the back-tracking engine, and its
    /// step limit would turn a hit in a very long line into "no match".
    fn found(&self, line: &str) -> bool {
        let free = |b: Option<&u8>| !b.is_some_and(u8::is_ascii_alphanumeric);
        let mut at = 0;
        while let Some(m) = self.rx.search_at(line, at) {
            let (before, after) = (line.as_bytes().get(..m.start()), line.as_bytes().get(m.end()..));
            if !self.whole || (free(before.and_then(<[u8]>::last)) && free(after.and_then(<[u8]>::first))) {
                return true;
            }
            at = m.start() + m.as_str().chars().next().map_or(1, char::len_utf8);
        }
        false
    }
}

pub fn word_regex(word: &str) -> Result<Word, QErr> {
    let w = text::strip(word);
    let mut pattern = String::new();
    for c in w.chars() {
        // Python's re.I takes these four letters as one; the regex crate does not
        if "iI\u{130}\u{131}".contains(c) {
            pattern.push_str("[iI\u{130}\u{131}]");
        } else {
            pattern.push_str(&re::escape(c.encode_utf8(&mut [0; 4])));
        }
    }
    let rx = Re::new(&pattern, flags::I).map_err(|_| QErr::usage("a line of the word file is too long."))?;
    Ok(Word { rx, whole: w.chars().all(|c| matches!(c, ' '..='~')) })
}

/// The words and the status text with the path as written. The words themselves are never reported.
pub fn load_words(project: &Project) -> Result<(Vec<Word>, String), QErr> {
    let raw = s(prop(prop(Some(&project.cfg), "outscan"), "words_file"));
    let value = Some(text::strip(&raw)).filter(|v| !v.is_empty()).unwrap_or(DEFAULT_WORDS_FILE);
    let path = if Path::new(value).has_root() { PathBuf::from(value) } else { core::join(&project.root, value) };
    if !path.is_file() {
        return Ok((
            Vec::new(),
            format!("no word file ({value}): the private word scan was skipped, credentials only"),
        ));
    }
    let data = match fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            return usage(format!(
                "word file '{value}' cannot be read ({}); fix the file or the config key outscan.words_file.",
                error_class(&e)
            ));
        }
    };
    let (list, known) = core::decode_foreign(&data);
    if !known {
        return usage(format!("word file '{value}' has a text encoding that is not known; save it as UTF-8."));
    }
    let words = list
        .split('\n')
        .map(text::strip)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(word_regex)
        .collect::<Result<Vec<Word>, QErr>>()?;
    let status = if words.is_empty() {
        format!("word file '{value}' holds no word: the private word scan found nothing to look for")
    } else {
        format!("word file '{value}': {} word(s)", words.len())
    };
    Ok((words, status))
}

pub fn max_bytes(project: &Project) -> Result<u64, QErr> {
    let raw = prop(prop(Some(&project.cfg), "outscan"), "max_kb");
    let t = s(raw);
    if t.is_empty() {
        return Ok(DEFAULT_MAX_KB * 1024);
    }
    let kb = if matches!(raw, Some(Value::Bool(_))) { None } else { text::py_float(&t) };
    match kb.filter(|kb| *kb > 0.0) {
        Some(kb) => Ok((kb * 1024.0) as u64),
        None => usage(format!("{CFG_REL}: outscan.max_kb must be a positive number (KB).")),
    }
}

// ---------------------------------------------------------------- scanning

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hit {
    pub file: String,
    pub line: usize,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub file: String,
    pub why: String,
}

/// One run: what to look for, and what was found so far.
struct Scan {
    words: Vec<Word>,
    limit: u64,
    hits: Vec<Hit>,
    skipped: Vec<Skipped>,
    files: usize,
    media: usize,
}

impl Scan {
    fn skip(&mut self, file: &str, why: impl Into<String>) {
        self.skipped.push(Skipped { file: file.to_owned(), why: why.into() });
    }

    fn scan_text(&mut self, file: &str, t: &str) {
        let hit = |line, code| Hit { file: file.to_owned(), line, code };
        self.hits.extend(core::find_secrets_in_text(t).into_iter().map(|(n, rule)| hit(n, format!("SECRET-{rule}"))));
        // a word that is nowhere in the text is in no line: only the others are tried line by line
        let t = t.replace("\r\n", "\n");
        let live: Vec<&Word> = self.words.iter().filter(|w| w.found(&t)).collect();
        if live.is_empty() {
            return;
        }
        for (i, line) in t.split('\n').enumerate() {
            if live.iter().any(|w| w.found(line)) {
                self.hits.push(hit(i + 1, "WORD".into()));
            }
        }
    }

    /// Every `.xml` / `.rels` part. The size limit holds for the unpacked size of each part; one part is in memory at a
    /// time, and `zipx` stops with an error when a part unpacks to more than the archive says (a zip bomb).
    fn scan_office(&mut self, full: &Path, shown: &str) -> Result<(), QErr> {
        let data = qfs::read_bytes(full)?;
        let count = entry_count(&data);
        let mut zip = zipx::Archive::from_bytes(data)?;
        let mut parts = zip.infos()?;
        if count.is_some_and(|n| n != parts.len()) {
            return usage("two parts have one name"); // only one of them can be read
        }
        parts.sort_by(|a, b| a.name.cmp(&b.name));
        for part in parts.iter().filter(|p| p.name.ends_with(".xml") || p.name.ends_with(".rels")) {
            let name = format!("{shown}!{}", part.name);
            if part.size > self.limit {
                self.skip(&name, format!("part larger than {} KB", self.limit / 1024));
                continue;
            }
            let xml = core::decode_text(&zip.read(&part.name)?);
            self.scan_text(&name, &office_units(&xml).join("\n"));
        }
        Ok(())
    }

    fn scan_file(&mut self, full: &Path, shown: &str) {
        let ext = extension(full);
        if MEDIA_EXT.contains(&ext.as_str()) {
            self.media += 1;
            return;
        }
        if DOC_BIN_EXT.contains(&ext.as_str()) {
            return self.skip(shown, format!("{ext} file (text not readable here)"));
        }
        let Ok(md) = fs::metadata(full) else {
            return self.skip(shown, "cannot be read");
        };
        if md.len() > self.limit {
            return self.skip(shown, format!("larger than {} KB (outscan.max_kb)", self.limit / 1024));
        }
        if OFFICE_EXT.contains(&ext.as_str()) {
            match self.scan_office(full, shown) {
                Ok(()) => self.files += 1,
                Err(_) => self.skip(shown, "Office file cannot be opened (password or damaged)"),
            }
            return;
        }
        let Ok(data) = fs::read(full) else {
            return self.skip(shown, "cannot be read");
        };
        let utf16 = data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff");
        if !utf16 && data.iter().take(8192).any(|b| *b == 0) {
            return self.skip(shown, "binary file (NUL byte)");
        }
        self.files += 1;
        let (t, known) = core::decode_foreign(&data);
        if !known {
            self.skip(shown, "text encoding not known: only its ASCII characters were checked; save it as UTF-8");
        }
        self.scan_text(shown, &t);
    }
}

/// The number of parts in the end record of a zip file; `None` when it is not written there (zip64).
fn entry_count(data: &[u8]) -> Option<usize> {
    let end = data.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let n = data.get(end + 10..end + 12).and_then(|b| <[u8; 2]>::try_from(b).ok()).map(u16::from_le_bytes)?;
    (n != u16::MAX).then_some(usize::from(n))
}

/// `os.path.splitext(path)[1].lower()` without the dot (dots at the start of a name start no extension).
fn extension(full: &Path) -> String {
    let name = core::file_name(full);
    name.trim_start_matches('.').rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

/// The text of a piece of XML: a break is a space, other tags are nothing.
fn plain(xml: &str) -> String {
    let cut =
        |rx: &StaticRe, t: &str, by: &str| rx.get().map_or_else(|| t.to_owned(), |r| r.sub_fn(t, 0, |_| by.into()));
    html::unesc(&cut(&TAG_RE, &cut(&BREAK_RE, xml, " "), "")).replace(['\r', '\n'], " ")
}

/// Byte ranges `(start, body start, body end, end)` of the units: `<(w:p|a:p|si|c)\b(?:[^>]*[^/>])?>(.*?)</\1>`.
/// Written by hand: the back-reference needs the back-tracking engine, whose step limit loses the text of a large part.
/// One pass: a closing tag or a `>` that is not ahead any more is not looked for again.
fn unit_spans(xml: &str) -> Vec<(usize, usize, usize, usize)> {
    let closing: Vec<(String, usize)> = UNITS
        .iter()
        .filter_map(|tag| {
            let close = format!("</{tag}>");
            xml.rfind(&close).map(|last| (close, last))
        })
        .collect();
    let (mut spans, mut at, mut gt) = (Vec::new(), 0, 0);
    while let Some(start) = find_from(xml, '<', at) {
        at = start + 1;
        let rest = xml.get(at..).unwrap_or("");
        let Some((close, last, name_end)) = closing.iter().find_map(|(close, last)| {
            let tag = close.get(2..close.len() - 1)?;
            let after = rest.strip_prefix(tag)?.chars().next()?;
            (!after.is_alphanumeric() && after != '_').then_some((close, *last, at + tag.len()))
        }) else {
            continue;
        };
        if gt < name_end {
            match find_from(xml, '>', name_end) {
                Some(p) => gt = p,
                None => break,
            }
        }
        let empty_element = gt > name_end && xml.as_bytes().get(gt - 1) == Some(&b'/');
        if empty_element || gt >= last {
            continue;
        }
        let Some(end) = xml.get(gt + 1..).and_then(|r| r.find(close.as_str())).map(|p| gt + 1 + p) else { continue };
        at = end + close.len();
        spans.push((start, gt + 1, end, at));
    }
    spans
}

fn find_from(t: &str, c: char, at: usize) -> Option<usize> {
    t.get(at..)?.find(c).map(|p| at + p)
}

/// The text of a part: one item per paragraph / shared string / cell, or per element when it holds none. Text between
/// the units (a paragraph goes on after its text box; the header line of a sheet) follows at the end, so that it is
/// scanned too and the numbers of the units stay.
pub fn office_units(xml: &str) -> Vec<String> {
    let spans = unit_spans(xml);
    if spans.is_empty() {
        return xml.replace("><", ">\n<").split('\n').map(plain).collect();
    }
    let (mut units, mut rest, mut at) = (Vec::with_capacity(spans.len()), Vec::new(), 0);
    let mut gap = |from: usize, to: usize| {
        let t = plain(xml.get(from..to).unwrap_or(""));
        if !text::strip(&t).is_empty() {
            rest.push(t);
        }
    };
    for (start, from, to, end) in spans {
        gap(at, start);
        units.push(plain(xml.get(from..to).unwrap_or("")));
        at = end;
    }
    gap(at, xml.len());
    units.append(&mut rest);
    units
}

// ---------------------------------------------------------------- report

/// The result of a scan. `by_code` is in the order of the sorted hits.
#[derive(Debug, Clone)]
pub struct Report {
    pub scanned: usize,
    pub hits: Vec<Hit>,
    pub skipped: Vec<Skipped>,
    pub media: usize,
    pub words: String,
}

pub fn run_scan(root: &Path, paths: &[String]) -> Result<Report, QErr> {
    let project = Project::new(root)?;
    let (words, status) = load_words(&project)?;
    let limit = max_bytes(&project)?;
    let mut scan = Scan { words, limit, hits: Vec::new(), skipped: Vec::new(), files: 0, media: 0 };
    for arg in paths {
        let full = qfs::abspath(Path::new(arg));
        if full.is_file() {
            scan.scan_file(&full, arg);
        } else if full.is_dir() {
            for f in core::path_list_under(&full, &project.zone_ignore()?)? {
                scan.scan_file(&f.full, &format!("{}/{}", arg.trim_end_matches(['/', '\\']), f.rel));
            }
        } else {
            return usage(format!("path not found: {arg}. Give an existing file or folder."));
        }
    }
    let Scan { mut hits, skipped, files, media, .. } = scan;
    hits.sort();
    Ok(Report { scanned: files, hits, skipped, media, words: status })
}

impl Report {
    fn hit_files(&self) -> usize {
        self.hits.iter().map(|h| h.file.split('!').next()).collect::<BTreeSet<_>>().len()
    }

    /// Hits per code, in the order of their first hit.
    fn by_code(&self) -> Vec<(&str, usize)> {
        let mut found: Vec<(&str, usize)> = Vec::new();
        for h in &self.hits {
            match found.iter_mut().find(|(code, _)| *code == h.code) {
                Some((_, n)) => *n += 1,
                None => found.push((&h.code, 1)),
            }
        }
        found
    }

    fn summary_line(&self) -> String {
        let mut extra = String::new();
        if !self.skipped.is_empty() {
            extra += &format!(", {} file(s) NOT scanned (check by hand)", self.skipped.len());
        }
        if self.media > 0 {
            extra += &format!(", {} image / program file(s) without text", self.media);
        }
        if !self.hits.is_empty() {
            let mut codes = self.by_code();
            codes.sort_unstable();
            let codes: Vec<String> = codes.iter().map(|(code, n)| format!("{code} {n}")).collect();
            return format!(
                "outscan: FAIL - {} hit(s) in {} file(s) ({}); {} file(s) scanned{extra}",
                self.hits.len(),
                self.hit_files(),
                codes.join(", "),
                self.scanned
            );
        }
        let label = if self.skipped.is_empty() { "OK" } else { "PARTIAL" };
        format!("outscan: {label} - {} file(s) scanned, 0 hit{extra}", self.scanned)
    }

    fn body_lines(&self) -> Vec<String> {
        let hits = self.hits.iter().map(|h| format!("{}:{}  {}", h.file, h.line, h.code));
        hits.chain(self.skipped.iter().map(|x| format!("NOT SCANNED: {}  {}", x.file, x.why))).collect()
    }

    fn full_text(&self) -> String {
        let mut lines = vec![format!("note: {}", self.words)];
        lines.extend(self.body_lines());
        lines.push(self.summary_line());
        lines.join("\n")
    }

    fn screen_lines(&self, out_path: &str) -> Vec<String> {
        let mut lines = vec![format!("note: {}", self.words)];
        let items = self.body_lines();
        let show = items.len().min(MAX_LINES - 3); // the note, the summary and the line "more"
        lines.extend(items.iter().take(show).cloned());
        if items.len() > show {
            let rest = if out_path.is_empty() { "rerun with --out <file>" } else { out_path };
            lines.push(format!("... {} more line(s); full report: {rest}", items.len() - show));
        } else if !out_path.is_empty() {
            lines.push(format!("full report: {out_path}"));
        }
        lines.push(self.summary_line());
        lines
    }

    /// The JSON object with the first `hits` and `skipped` items.
    fn json(&self, hits: usize, skipped: usize) -> Map<String, Value> {
        let result = if !self.hits.is_empty() {
            "hit"
        } else if !self.skipped.is_empty() {
            "partial"
        } else {
            "ok"
        };
        let hit = |h: &Hit| obj! { "file" => h.file.clone(), "line" => h.line, "code" => h.code.clone() };
        let skip = |x: &Skipped| obj! { "file" => x.file.clone(), "why" => x.why.clone() };
        let by_code: Map<String, Value> = self.by_code().into_iter().map(|(k, n)| (k.to_owned(), n.into())).collect();
        let doc = [
            ("result", Value::from(result)),
            ("scanned", self.scanned.into()),
            ("hits", self.hits.iter().take(hits).map(hit).collect()),
            ("hit_files", self.hit_files().into()),
            ("by_code", Value::Object(by_code)),
            ("skipped", self.skipped.iter().take(skipped).map(skip).collect()),
            ("media", self.media.into()),
            ("words", self.words.clone().into()),
        ];
        doc.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn render_json(&self, out_path: &str) -> String {
        let (mut hits, mut skipped) = (self.hits.len().min(JSON_ITEMS), self.skipped.len().min(JSON_ITEMS));
        loop {
            let mut doc = self.json(hits, skipped);
            doc.insert("hits_total".into(), self.hits.len().into());
            doc.insert("skipped_total".into(), self.skipped.len().into());
            if hits < self.hits.len() || skipped < self.skipped.len() {
                let more = if out_path.is_empty() {
                    "rerun with --out <file> for the full report".into()
                } else {
                    format!("full report: {out_path}")
                };
                doc.insert("more".into(), more.into());
            }
            let t = dumps(doc);
            if text::len(&t) <= MAX_CHARS || (hits == 0 && skipped == 0) {
                return t;
            }
            (hits, skipped) = (hits / 2, skipped / 2);
        }
    }
}

/// `json.dumps(doc, ensure_ascii=False, indent=1)`.
pub fn dumps(doc: Map<String, Value>) -> String {
    pyjson::dumps(&Value::Object(doc), pyjson::Opts::utf8().indent(1))
}

// ---------------------------------------------------------------- --out

/// Full path for `--out` under the rules of `trash scan --out`: a file inside the project, reached through no link, not
/// in a place the project protects, in a folder that exists. It must be a NEW file: an existing file is refused, so a
/// report never replaces something else.
pub fn new_out_file(root: &Path, arg: &str) -> Result<PathBuf, QErr> {
    if text::strip(arg).is_empty() {
        return usage("--out is empty; give a new file name inside the project.");
    }
    let shown = trash::shown(arg);
    let project = match trash::Project::new(root) {
        Ok(p) => p,
        Err(e) => return usage(format!("--out cannot be checked ({}).", e.0)),
    };
    let full = qfs::abspath(Path::new(arg));
    let inside = [&project.root, &project.base].into_iter().find_map(|b| trash::under(&full, b).map(|rel| (rel, b)));
    let Some((rel, base)) = inside else {
        return usage(format!(
            "--out '{shown}' must be a file inside the project; give a path such as .workflow/report.txt."
        ));
    };
    let rel = if cfg!(windows) { rel.replace('\\', "/") } else { rel };
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return usage(format!("--out '{shown}' is the project root; give a file name."));
    }
    if let Some(reason) = trash::protection(&project, &parts.join("/")) {
        return usage(format!("--out '{shown}': {reason}."));
    }
    let mut cur = base.clone();
    for part in &parts {
        cur.push(part);
        if trash::is_link(&cur) {
            return usage(format!("--out '{shown}' goes through a link (symlink / junction)."));
        }
    }
    if full.is_dir() {
        return usage(format!("--out '{shown}' is a folder; give a file name."));
    }
    if !full.parent().is_some_and(Path::is_dir) {
        return usage(format!("--out '{shown}': the folder does not exist."));
    }
    if core::lexists(&full) {
        return usage(format!(
            "--out '{shown}' already exists; give a new file name (the report never replaces a file)."
        ));
    }
    Ok(full)
}

/// Creates `path` with `body`; a file that appeared after the check is refused. `arg` = the path as given.
pub fn write_new(path: &Path, arg: &str, body: &str) -> Result<(), QErr> {
    let write =
        || fs::OpenOptions::new().write(true).create_new(true).open(path)?.write_all(format!("{body}\n").as_bytes());
    write().map_err(|e| QErr::usage(format!("cannot write --out '{arg}' ({}); choose another file.", error_class(&e))))
}

fn report(a: &Args, root: &Path) -> Result<i32, QErr> {
    let target = a.value("out").filter(|v| !v.is_empty());
    let file = target.map(|arg| new_out_file(root, arg).map(|full| (arg, full))).transpose()?;
    let d = run_scan(root, a.pos_all("path"))?;
    let mut out_path = String::new();
    if let Some((arg, full)) = file {
        let body = if a.flag("json") { dumps(d.json(usize::MAX, usize::MAX)) } else { d.full_text() };
        write_new(&full, arg, &body)?;
        out_path = full.to_string_lossy().into_owned();
    }
    if a.flag("json") {
        out(d.render_json(&out_path));
    } else {
        d.screen_lines(&out_path).iter().for_each(out);
    }
    Ok(i32::from(!d.hits.is_empty()))
}

fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    let a = match options(&SPEC, HELP_TEXT, argv) {
        Ok(a) => a,
        Err(code) => return Ok(code),
    };
    report(&a, root).or_else(|e| {
        let why = if e.kind == Kind::Usage { e.msg } else { message_of(&e) };
        out(format!("outscan: CANNOT RUN - {why}"));
        Ok(2)
    })
}

/// `q flow outscan …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    crate::cli::run_module(argv, run)
}
