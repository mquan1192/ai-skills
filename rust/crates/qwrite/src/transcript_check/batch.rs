//! `transcript-check batch MEDIA TRANSCRIPTS`: which recordings of a folder still need work, in the order of their
//! names, so that a run that stopped goes on with the right file.

use super::checks::{self, Scope, units};
use super::{media, read, stamp};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::{obj, out};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const MAX_ROWS: usize = 25;
const MEDIA: [&str; 40] = [
    "mp4", "m4v", "mkv", "mov", "webm", "avi", "wmv", "ts", "3gp", "mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "wma", "amr",
    "mka", "mts", "mpg", "mpeg", "m2v", "m2ts", "vob", "ogv", "flv", "m4b", "oga",
    "weba", "aif", "aiff", "aifc", "caf", "mp2", "ac3", "wv", "ape", "dss", "ds2",
];
/// Kinds of files named in the line about what was left out.
const MAX_KINDS: usize = 8;
/// Best first: the form that tells most.
const TEXTS: [&str; 5] = ["json", "srt", "vtt", "txt", "tsv"];

const SPEC: Spec = Spec::new(
    "q write transcript-check batch",
    &[
        Opt::value("todo").help("write the recordings that still need work, one path per line"),
        Opt::flag("force").help("replace an existing --todo file"),
        Opt::flag("all").help("no limit on the lines"),
        Opt::flag("json"),
    ],
    &[Pos::one("media"), Pos::one("transcripts")],
);

struct Found {
    path: PathBuf,
    /// Folder below the top.
    at: String,
    /// Name in lower case, with (`full`) and without the extension.
    full: String,
    stem: String,
    ext: String,
}

/// Does the name of a file say that it is a recording?
pub fn is_media(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| MEDIA.contains(&e.to_lowercase().as_str()))
}

/// What a folder holds besides the files that were asked for.
#[derive(Default)]
struct Rest {
    /// Files of other kinds, by extension.
    kinds: BTreeMap<String, usize>,
    /// Folders that are only linked there.
    linked: Vec<String>,
}

fn files(top: &str, kinds: &[&str], rest: &mut Rest) -> Result<Vec<Found>, QErr> {
    let root = Path::new(top);
    if !root.is_dir() {
        return Err(QErr::usage(format!("q write transcript-check batch: '{top}' is no folder")));
    }
    let mut all = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| QErr::failed(format!("{}: {e}", dir.display())))?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            if kind.is_dir() {
                todo.push(entry.path());
                continue;
            }
            if kind.is_symlink() && entry.path().is_dir() {
                rest.linked.push(qlib::fs::as_posix(&entry.path()));
                continue;
            }
            // one form of accents: macOS writes file names decomposed
            let full = qlib::text::nfc(&name).to_lowercase();
            let (stem, ext) = full.rsplit_once('.').unwrap_or((&full, ""));
            if !kinds.contains(&ext) {
                *rest.kinds.entry(ext.to_owned()).or_default() += 1;
                continue;
            }
            let at = dir.strip_prefix(root).map(qlib::fs::as_posix).unwrap_or_default();
            let at = if at == "." { String::new() } else { at };
            all.push(Found { path: entry.path(), at, stem: stem.to_owned(), ext: ext.to_owned(), full: full.clone() });
        }
    }
    all.sort_by(|a, b| (&a.at, &a.full).cmp(&(&b.at, &b.full)));
    Ok(all)
}

/// `lesson 1.mp4` owns `lesson 1.json`, `lesson 1.mp4.srt`, `lesson 1.vi.srt` and `lesson 1.mp4.vi.srt`, but not
/// `lesson 1.ogg.srt`, which is the text of another recording.
fn belongs(text: &Found, media: &Found) -> bool {
    let tag = |r: &str| {
        (2..=8).contains(&r.len()) && !MEDIA.contains(&r) && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    [&media.full, &media.stem]
        .into_iter()
        .any(|name| text.stem.strip_prefix(name.as_str()).is_some_and(|r| r.is_empty() || r.strip_prefix('.').is_some_and(tag)))
}

/// A list that this command wrote: every line is one of the recordings.
fn is_list(path: &str, recordings: &[Found]) -> bool {
    let known: HashSet<String> = recordings.iter().map(|m| qlib::fs::as_posix(&m.path)).collect();
    let list = std::fs::read(path).ok().and_then(|b| String::from_utf8(b).ok());
    list.is_some_and(|t| !t.is_empty() && t.lines().all(|l| known.contains(l)) && !is_media(Path::new(path)))
}

/// One line about what this command did not look at.
fn left_out(rest: &Rest, texts: &Rest, own: &HashSet<&str>, sheets: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let name = |k: &str| if k.is_empty() { "no extension".to_owned() } else { format!(".{k}") };
    let mut kinds: Vec<(&String, &usize)> = rest.kinds.iter().filter(|(k, _)| !own.contains(k.as_str())).collect();
    kinds.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    if !kinds.is_empty() {
        let shown: Vec<String> = kinds.iter().take(MAX_KINDS).map(|(k, n)| format!("{n} {}", name(k))).collect();
        let more = kinds.len().saturating_sub(MAX_KINDS);
        let tail = if more > 0 { format!(" and {more} more kinds") } else { String::new() };
        parts.push(format!("files that are no recording by their name: {}{tail}", shown.join(", ")));
    }
    let linked: Vec<&String> = rest.linked.iter().chain(&texts.linked).collect();
    if !linked.is_empty() {
        let shown: Vec<&str> = linked.iter().take(MAX_KINDS).map(|l| l.as_str()).collect();
        parts.push(format!("{} linked folder(s): {}", linked.len(), shown.join(", ")));
    }
    if sheets > 0 {
        parts.push(format!("{sheets} WAV beside a recording of the same name"));
    }
    parts
}

/// What is wrong with a transcript: a word for the row, and the reason.
fn fault(path: &Path, length: Option<f64>, seen: &mut HashMap<String, String>, name: &str) -> Option<(&'static str, String)> {
    let t = match read::load(&path.to_string_lossy(), None) {
        Ok(t) => t,
        Err(e) => {
            let empty = std::fs::metadata(path).is_ok_and(|m| m.len() == 0);
            return Some(if empty { ("empty", "0 bytes".to_owned()) } else { ("unreadable", e.msg) });
        }
    };
    if let Some(length) = length {
        let last = t.last();
        // a silent end is common, a tenth of the recording is not
        if length - last > (length * 0.1).max(60.0) {
            return Some(("short", format!("text ends at {} of {}", stamp(last), stamp(length))));
        }
    }
    let words: Vec<String> = t.segments.iter().flat_map(|s| units(&s.text)).collect();
    if words.len() >= 30 {
        let key = qlib::hash::sha256_hex(words.join(" ").as_bytes());
        if let Some(other) = seen.insert(key, name.to_owned()) {
            return Some(("duplicate", format!("same text as {other}")));
        }
    }
    // `lesson 1.log` holds what the engine printed while it wrote `lesson 1.txt`
    let log = read::text_of(&path.with_extension("log").to_string_lossy()).ok();
    let scope = Scope { langs: &[], speakers: None, sound: None, length, log: log.as_deref(), mixed: &[], named: false };
    let fails: Vec<checks::Finding> =
        checks::run(&t, &scope).ok()?.into_iter().filter(|f| f.level == "FAIL").collect();
    let first = fails.first()?;
    let at = first.at.map(|x| format!(" at {}", stamp(x))).unwrap_or_default();
    Some(("fail", format!("{} FAIL, first {}{at}: {}", fails.len(), first.code, first.message)))
}

struct Row {
    media: String,
    state: &'static str,
    why: String,
}

pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let (top, texts_top) = (a.pos("media").unwrap_or(""), a.pos("transcripts").unwrap_or(""));
    let (mut rest, mut texts_rest) = (Rest::default(), Rest::default());
    let recordings = files(top, &MEDIA, &mut rest)?;
    let texts = files(texts_top, &TEXTS, &mut texts_rest)?;
    if recordings.is_empty() {
        let why = left_out(&rest, &texts_rest, &HashSet::new(), 0).join("; ");
        let why = if why.is_empty() { why } else { format!(" (left out: {why})") };
        return Err(QErr::usage(format!("q write transcript-check batch: no recording in '{top}'{why}")));
    }
    if let Some(path) = a.value("todo") {
        let all: Vec<String> = recordings.iter().chain(&texts).map(|f| f.path.to_string_lossy().into_owned()).collect();
        let inputs: Vec<&str> = if is_list(path, &recordings) { Vec::new() } else { all.iter().map(String::as_str).collect() };
        super::may_write(path, &inputs, a.flag("force"))?;
    }
    let mut rows = Vec::new();
    let mut seen = HashMap::new();
    let mut unknown = 0;
    // the soundtrack that was taken out of a video is no second recording
    let sheet = |m: &Found| {
        m.ext == "wav" && recordings.iter().any(|o| o.ext != "wav" && o.at == m.at && o.stem == m.stem)
    };
    let sheets = recordings.iter().filter(|m| sheet(m)).count();
    let recordings: Vec<&Found> = recordings.iter().filter(|m| !sheet(m)).collect();
    // texts in the folder of the recordings are no surprise there
    let own: HashSet<&str> = if super::same_file(top, texts_top) { TEXTS.into_iter().chain(["log"]).collect() } else { HashSet::new() };
    let left_out = left_out(&rest, &texts_rest, &own, sheets);
    let mut taken: HashMap<&Path, String> = HashMap::new();
    for m in &recordings {
        let name = qlib::fs::as_posix(&m.path);
        let length = media::length(&m.path);
        unknown += usize::from(length.is_none());
        let alone = recordings.iter().filter(|o| o.stem == m.stem).count() == 1;
        // a longer name that also fits belongs to the other recording
        let mine = |t: &&Found| {
            belongs(t, m)
                && (t.at == m.at || alone)
                && !recordings.iter().any(|o| o.stem.len() > m.stem.len() && belongs(t, o) && (o.at == t.at || o.at == m.at))
        };
        let mut own: Vec<&Found> = texts.iter().filter(mine).collect();
        own.sort_by_key(|t| (t.at != m.at, !t.stem.starts_with(&m.full), TEXTS.iter().position(|e| *e == t.ext)));
        let Some(text) = own.first() else {
            rows.push(Row { media: name, state: "missing", why: "no transcript".to_owned() });
            continue;
        };
        // `talk.txt` can be the text of `talk.mp3` or of `talk.ogg`, not of both
        if let Some(other) = taken.insert(&text.path, name.clone()) {
            rows.push(Row { media: name, state: "duplicate", why: format!("same file as {other}: {}", qlib::fs::as_posix(&text.path)) });
            continue;
        }
        if let Some((state, why)) = fault(&text.path, length, &mut seen, &name) {
            rows.push(Row { media: name, state, why });
        }
    }
    let count = |state: &str| rows.iter().filter(|r| r.state == state).count();
    let states = ["missing", "empty", "unreadable", "short", "duplicate", "fail"];
    let good = recordings.len() - rows.len();
    if let Some(path) = a.value("todo") {
        let list: String = rows.iter().map(|r| format!("{}\n", r.media)).collect();
        super::write(path, &list)?;
    }
    if a.flag("json") {
        let list = |r: &Row| obj! {"media" => r.media.as_str(), "state" => r.state, "why" => r.why.as_str()};
        let v = obj! {
            "recordings" => recordings.len(),
            "good" => good,
            "length_unknown" => unknown,
            "left_out" => Value::Array(left_out.iter().map(|l| Value::from(l.as_str())).collect()),
            "todo" => Value::Array(rows.iter().map(list).collect())
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
        return Ok(i32::from(!rows.is_empty()));
    }
    let parts: Vec<String> = states.iter().filter(|s| count(s) > 0).map(|s| format!("{} {s}", count(s))).collect();
    let left = if parts.is_empty() { "nothing left to do".to_owned() } else { parts.join(", ") };
    out::line(&format!("transcript_check batch: {} recordings, {good} with a usable transcript; {left}", recordings.len()));
    let show = if a.flag("all") { rows.len() } else { rows.len().min(MAX_ROWS) };
    for r in rows.iter().take(show) {
        out::line(&format!("TODO {} {}: {}", r.state, r.media, r.why));
    }
    if rows.len() > show {
        out::line(&format!("and {} more: --all, or --todo FILE", rows.len() - show));
    }
    if !left_out.is_empty() {
        out::line(&format!("NOTE left out: {}", left_out.join("; ")));
    }
    if unknown > 0 {
        out::line(&format!("NOTE the length of {unknown} recording(s) could not be read (only WAV, MP4 / M4A / MOV and MKV / WebM say it): 'short' was not checked for them"));
    }
    Ok(i32::from(!rows.is_empty()))
}
