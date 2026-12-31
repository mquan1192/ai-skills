//! What a page was written from: `q kb stamp` keeps, at the end of the page, a hash of every source that the page cites,
//! and `q kb verify` compares them with the files of today. So the pages to look at again are named one by one: a function
//! that only moved is told apart from one that changed.
//!
//! ```text
//! <!-- kb-sources 1 2026-12-31 0123456789
//! 5d1e… src/store.rs:10-42 | Store::open      the body of a function
//! 77ab… src/store.rs:100-120                  lines outside one function
//! 90cd… docs/rules.pdf                        a whole file
//! -->
//! ```

use crate::code::{self, body, body_hash};
use crate::core::{KErr, Res, Row, Store, decode, decode_link, int, owned, s, safe_path, strs};
use crate::codemap::calls::is_callable;
use crate::rx::{self, slashes};
use crate::{codelinks, notes};
use qlib::proc::{self, Opts};
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags};
use qlib::text::{code_lines, slice, splitlines, strip};
use qlib::time::Clock;
use qlib::{fs, hash, obj, re_static};
use rusqlite::params;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

const FORMAT: &str = "1";
/// A larger file is no source that somebody read as a whole: it is not hashed.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// Lines cited in a type of more lines than this are kept as lines: another method of the type may change freely.
const TYPE_LINES: i64 = 60;
/// Work that the search for moved lines may take: windows × lines.
const MAX_WORK: usize = 4_000_000;
const QUOTE_CHARS: usize = 12;

re_static!(LINK, r"(?<!!)\[[^\]]*\]\((?:<([^>]+)>|([^)\s]+))[^)]*\)");
// A line that names what the page was written from.
re_static!(SOURCE_LINE, r"^\s*(?:[-*>]\s*)?\**(?:sources?|nguồn|出典|ソース|参照元)\**\s*[:：]", flags::I);
re_static!(QUOTE, "[\u{201c}\"]([^\u{201c}\u{201d}\"]+)[\u{201d}\"]|「([^」]+)」|«([^»]+)»");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 3] {
    [&LINK, &SOURCE_LINE, &QUOTE]
}

/// One line of the block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub hash: String,
    pub path: String,
    pub lines: Option<(i64, i64)>,
    pub symbol: Option<String>,
}

impl Source {
    fn text(&self) -> String {
        let lines = self.lines.map_or_else(String::new, |(a, b)| format!(":{a}-{b}"));
        let symbol = self.symbol.as_ref().map_or_else(String::new, |n| format!(" | {n}"));
        format!("{} {}{lines}{symbol}", self.hash, self.path)
    }

    fn parse(line: &str) -> Option<Source> {
        let (hash, rest) = strip(line).split_once(' ')?;
        if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let (place, symbol) = rest.split_once(" | ").map_or((rest, None), |(p, n)| (p, Some(n.to_owned())));
        let span = place.rsplit_once(':').and_then(|(p, l)| {
            let (a, b) = l.split_once('-')?;
            Some((p, (a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
        });
        let (path, lines) = span.map_or((place, None), |(p, l)| (p, Some(l)));
        Some(Source { hash: hash.to_owned(), path: path.to_owned(), lines, symbol })
    }
}

/// The block of a page: the day and commit it was written at, and its sources.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub day: String,
    pub commit: String,
    pub sources: Vec<Source>,
}

pub fn read_stamp(text: &str) -> Option<Stamp> {
    let lines = splitlines(text, false);
    // two branches that were joined can leave two blocks: the last one counts
    let (from, to) = notes::blocks(&lines).pop()?;
    let mut head = lines.get(from)?.split_whitespace().skip(2);
    if head.next() != Some(FORMAT) {
        return None; // written by a newer version
    }
    let day = head.next().unwrap_or("").to_owned();
    let commit = head.next().unwrap_or("").to_owned();
    let sources = lines.iter().take(to).skip(from + 1).filter_map(|l| Source::parse(l)).collect();
    Some(Stamp { day, commit, sources })
}

/// The page with this block at its end, in place of an older one; the line ends of the page stay.
fn with_stamp(text: &str, stamp: &Stamp) -> String {
    let lines = splitlines(text, true);
    let old = notes::blocks(&lines);
    let kept: String = lines.iter().enumerate().filter(|(i, _)| !old.iter().any(|(a, b)| (a..=b).contains(&i))).map(|x| *x.1).collect();
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let kept = kept.trim_end();
    if stamp.sources.is_empty() {
        return format!("{kept}{eol}");
    }
    let head = format!("<!-- kb-sources {FORMAT} {} {}", stamp.day, stamp.commit);
    let mut out = vec![kept.to_owned(), String::new(), strip(&head).to_owned()];
    out.extend(stamp.sources.iter().map(Source::text));
    out.push("-->".to_owned());
    out.join(eol) + eol
}

fn file_hash(store: &Store, path: &str) -> Option<String> {
    let file = safe_path(&store.root, path).ok()?;
    let small = std::fs::metadata(&file).ok().filter(|m| m.is_file() && m.len() <= MAX_BYTES).is_some();
    let raw = if small { std::fs::read(&file).ok()? } else { return None };
    Some(slice(&hash::sha256_hex(&unix_ends(raw)), 0, Some(16)).to_owned())
}

/// `\r\n` as `\n`: git writes one or the other, depending on the machine, for the same version of a file.
fn unix_ends(raw: Vec<u8>) -> Vec<u8> {
    if !raw.windows(2).any(|w| w == b"\r\n") {
        return raw;
    }
    let next = raw.iter().skip(1).map(Some).chain([None]);
    raw.iter().zip(next).filter(|(a, b)| !(**a == b'\r' && *b == Some(&b'\n'))).map(|x| *x.0).collect()
}

/// The text of a file that a page cites; `None` when it cannot be read as text (PDF, Office file, picture).
fn text_of(store: &Store, path: &str) -> Option<String> {
    let raw = std::fs::read(safe_path(&store.root, path).ok()?).ok()?;
    if raw.iter().take(4096).any(|b| *b == 0) || raw.starts_with(b"%PDF") {
        return None;
    }
    decode(&raw)
}

// ---------------------------------------------------------------- writing

/// The function or small type that holds these lines: `(name, first line, last line, hash of the body)`.
fn holder(store: &Store, path: &str, (from, to): (i64, i64)) -> Res<Option<(String, i64, i64, String)>> {
    let sql = "SELECT s.name AS name, s.kind AS kind, s.start AS start, s.end AS end, s.body AS body FROM code_symbols s \
               JOIN code_files f ON f.id=s.file WHERE f.path=?1 AND s.start<=?2 AND s.end>=?3 ORDER BY s.end-s.start, s.id LIMIT 1";
    let Some(row) = store.row(sql, params![path, from, to])? else { return Ok(None) };
    let (start, end) = (int(&row, "start").unwrap_or(0), int(&row, "end").unwrap_or(0));
    let function = is_callable(s(&row, "kind"));
    // two functions of one name in a file cannot be told apart later
    let same = store.row("SELECT count(*) AS n FROM code_symbols s JOIN code_files f ON f.id=s.file WHERE f.path=? AND s.name=?", params![path, s(&row, "name")])?;
    let one = same.and_then(|r| int(&r, "n")) == Some(1);
    Ok((one && (function || end - start < TYPE_LINES)).then(|| (owned(&row, "name"), start, end, owned(&row, "body"))))
}

fn lines_hash(text: &str, (from, to): (i64, i64)) -> Option<String> {
    let lines = code_lines(text, false);
    let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
    (from >= 1 && to >= from && to <= lines.len()).then(|| body(&lines, from, to))
}

/// Documents that a page names and that are no pages of the KB: links and paths in backticks to other files, and Markdown
/// files named on a "Source:" line. Second: those that are not there.
fn documents(store: &Store, page: &str, text: &str) -> (Vec<String>, Vec<String>) {
    let (mut out, mut gone): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let blank = notes::without_block(text);
    let lines = splitlines(&blank, false);
    for (line, fenced) in lines.iter().zip(notes::fenced(&lines)) {
        if fenced || !codelinks::alias_declarations(line).is_empty() {
            continue;
        }
        let source_line = rx::hit(&SOURCE_LINE, line);
        let links = rx::all(&LINK, line).into_iter().map(|m| (m.group(1).or(m.group(2)).unwrap_or("").to_owned(), true));
        let ticks = rx::all(&codelinks::BACKTICK, line).into_iter().map(|m| strip(m.group_str(1)).to_owned());
        for (written, link) in links.chain(ticks.map(|t| (t, false))) {
            match document(store, page, &written, source_line) {
                Some(found) => rx::push_new(&mut out, found),
                None if !link && spaced_code(store, &written) => rx::push_new(&mut gone, written),
                // a name in backticks without a folder may be any word with a point in it
                None if (link || written.contains('/')) && names_document(&written, source_line) => rx::push_new(&mut gone, written),
                None => {}
            }
        }
    }
    (out, gone)
}

/// The path of a code file with a space in it: in backticks the engine reads no such reference, only in a link.
fn spaced_code(store: &Store, written: &str) -> bool {
    let path = written.rsplit_once(':').filter(|(_, l)| l.starts_with(|c: char| c.is_ascii_digit())).map_or(written, |(p, _)| p);
    let path = slashes(path);
    path.contains(' ') && path.contains('/') && codelinks::is_code_path(&path) && safe_path(&store.root, &path).is_ok_and(|f| f.is_file())
}

/// Is this the path of a file that is neither code nor a page?
fn names_document(written: &str, source_line: bool) -> bool {
    let path = written.split('#').next().unwrap_or("");
    let suffix = rx::suffix_fold(path);
    let kind = suffix.get(1..).is_some_and(|x| (1..=5).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphanumeric()));
    kind && !written.contains(['*', '<', '>', '|', ':', ' ']) && !written.starts_with('/') && !codelinks::is_code_path(path) && (suffix != ".md" || source_line)
}

fn document(store: &Store, page: &str, written: &str, source_line: bool) -> Option<String> {
    let written = slashes(&decode_link(written));
    let written = written.split('#').next().unwrap_or("");
    let suffix = rx::suffix_fold(written);
    if suffix.len() < 2 || written.contains(['*', '<', '>', '|', ':']) || codelinks::is_code_path(written) || suffix == ".md" && !source_line {
        return None;
    }
    let beside = crate::core::beside(page, written);
    [beside, rx::normpath(written)].into_iter().find(|p| {
        p != page && !p.starts_with('/') && store.scope.allowed(p, false).unwrap_or(false) && safe_path(&store.root, p).is_ok_and(|f| f.is_file())
    })
}

/// The sources of a page as they are now, and those that cannot be hashed: gone, too few lines, too large. The index must
/// be current for the page and the code it cites.
fn gather(store: &Store, page: &str, text: &str) -> Res<(Vec<Source>, Vec<String>)> {
    let sql = "SELECT DISTINCT written AS path, anchor FROM refs WHERE path=? AND relation='REFERENCES' AND resolution='NOT_FOUND' ORDER BY start, written, anchor";
    let lost = |r: &Row| if s(r, "anchor").is_empty() { owned(r, "path") } else { format!("{}:{}", s(r, "path"), s(r, "anchor").trim_start_matches('L')) };
    let mut missing: Vec<String> = store.rows(sql, params![page])?.iter().filter(|r| codelinks::is_code_path(s(r, "path"))).map(lost).collect();
    let mut out: Vec<Source> = Vec::new();
    let mut texts: HashMap<String, Option<String>> = HashMap::new();
    let mut add = |source: Source| {
        if !out.contains(&source) {
            out.push(source);
        }
    };
    let sql = "SELECT c.target_path AS path, c.start AS start, c.end AS end FROM code_spans c JOIN refs r ON r.id=c.ref_id WHERE r.path=? \
               ORDER BY c.target_path, c.start, c.end";
    let spans = store.rows(sql, params![page])?;
    for row in &spans {
        let (path, span) = (owned(row, "path"), (int(row, "start").unwrap_or(0), int(row, "end").unwrap_or(0)));
        if code::ready(store)?
            && let Some((name, start, end, hash)) = holder(store, &path, span)?
        {
            add(Source { hash, path, lines: Some((start, end)), symbol: Some(name) });
            continue;
        }
        let text = texts.entry(path.clone()).or_insert_with(|| text_of(store, &path));
        match text.as_deref().and_then(|t| lines_hash(t, span)) {
            Some(hash) => add(Source { hash, path, lines: Some(span), symbol: None }),
            None => rx::push_new(&mut missing, format!("{path}:{}-{}", span.0, span.1)),
        }
    }
    let sql = "SELECT DISTINCT e.target AS id, n.path AS path FROM edges e JOIN nodes n ON n.id=e.target \
               WHERE e.path=? AND e.relation='REFERENCES' AND e.state='CURRENT' AND n.type='CODE_FILE' ORDER BY n.path";
    let whole = store.rows(sql, params![page])?;
    let whole = whole.iter().map(|r| owned(r, "path")).filter(|p| !spans.iter().any(|x| s(x, "path") == p));
    let (named, gone) = documents(store, page, text);
    for path in whole.chain(named) {
        match file_hash(store, &path) {
            Some(hash) => add(Source { hash, path, lines: None, symbol: None }),
            None => rx::push_new(&mut missing, path),
        }
    }
    gone.into_iter().for_each(|g| rx::push_new(&mut missing, g));
    Ok((out, missing))
}

/// The short name of the current commit; empty outside a git repository.
fn commit(store: &Store) -> String {
    let Some(git) = proc::which("git") else { return String::new() };
    let opts = Opts { cwd: Some(store.root.clone()), timeout: Some(Duration::from_secs(10)), ..Opts::default() };
    let out = proc::run(&git, &["-c", "core.fsmonitor=false", "rev-parse", "--short=10", "HEAD"], &opts);
    let text = out.ok().filter(|o| o.code == Some(0)).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    text.filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or_default()
}

/// `q kb stamp <page>...`: the caller has just compared these pages with their sources.
pub fn stamp(store: &Store, pages: &[String], apply: bool) -> Res<Row> {
    let (day, commit) = (Clock::system().today_iso(), commit(store));
    let mut list = Vec::new();
    let mut work: Vec<(std::path::PathBuf, Vec<u8>)> = Vec::new();
    for page in pages {
        let page = rx::normpath(&slashes(strip(page)));
        let known = store.row("SELECT hash FROM files WHERE path=? AND category='markdown'", params![page])?;
        let Some(known) = known.filter(|_| rx::suffix_fold(&page) == ".md") else {
            return Err(KErr::q(format!("Not a page of the index: {page}; run qkb update after you wrote it")));
        };
        if store.scope.category(&page).is_none() || page.starts_with(".qkb/") {
            return Err(KErr::q(format!("A page of a data pack is read-only: {page}")));
        }
        if store.source_status(&page, s(&known, "hash")) != "CURRENT" {
            return Err(KErr::q(format!("The index is older than {page}; run qkb update first")));
        }
        let file = safe_path(&store.root, &page)?;
        let raw = std::fs::read(&file)?;
        let Ok(text) = String::from_utf8(raw.clone()) else {
            return Err(KErr::q(format!("Only UTF-8 pages can be stamped: {page}")));
        };
        if let Some(line) = notes::broken(&splitlines(&text, false)) {
            let message = "The kb-sources comment of this page has other text in it or no end; repair or delete it by hand, then stamp again";
            return Err(KErr::q(format!("{message}: {page}:{}", line + 1)));
        }
        let (sources, missing) = gather(store, &page, &text)?;
        let old_code = sources.iter().filter(|x| codelinks::is_code_path(&x.path)).find_map(|x| {
            let hash = store.row("SELECT hash FROM files WHERE path=?", params![x.path]).ok()??;
            (store.source_status(&x.path, s(&hash, "hash")) != "CURRENT").then(|| x.path.clone())
        });
        if let Some(path) = old_code {
            return Err(KErr::q(format!("The index is older than {path}; run qkb update first")));
        }
        let functions = sources.iter().filter(|x| x.symbol.is_some()).count();
        let spans = sources.iter().filter(|x| x.symbol.is_none() && x.lines.is_some()).count();
        let same = read_stamp(&text).is_some_and(|old| old.sources == sources);
        let new = if same { text.clone() } else { with_stamp(&text, &Stamp { day: day.clone(), commit: commit.clone(), sources: sources.clone() }) };
        let changed = new != text;
        if changed && !sources.is_empty() && read_stamp(&new).is_none_or(|x| x.sources != sources) {
            let message = "The end of this page stands inside a code fence that is never closed, so a stamp there would be text of the page; close the fence, then stamp again";
            return Err(KErr::q(format!("{message}: {page}")));
        }
        if changed && std::fs::metadata(&file)?.permissions().readonly() {
            return Err(KErr::q(format!("The page is read-only: {page}")));
        }
        if changed {
            work.push((file, new.into_bytes()));
        }
        list.push(obj! {"path" => page, "functions" => functions, "lines" => spans, "files" => sources.len() - functions - spans, "written" => changed && apply,
            "sources" => sources.iter().map(Source::text).collect::<Vec<_>>(), "not_hashed" => missing});
    }
    if apply {
        for (file, bytes) in &work {
            fs::atomic_rewrite(file, bytes).map_err(|e| KErr::q(e.to_string()))?;
        }
    }
    let next: Vec<&str> = if apply && !work.is_empty() { vec!["qkb update"] } else { Vec::new() };
    let note = "Stamp a page only after you compared it with these sources";
    let mut out = Row::new();
    out.insert("dry_run".into(), Value::Bool(!apply));
    out.insert("pages".into(), Value::from(list));
    out.insert("changed".into(), Value::from(work.len()));
    out.insert("next".into(), Value::from(next));
    out.insert("note".into(), Value::from(note));
    Ok(out)
}

// ---------------------------------------------------------------- checking

#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    Current,
    /// The same text at other lines, or in another file.
    Moved(String),
    Changed,
    Gone,
}

/// Where text with this hash stands now, when it is `count` lines long.
fn find_lines(text: &str, count: usize, want: &str) -> Option<usize> {
    let lines = code_lines(text, false);
    if count == 0 || count > lines.len() || lines.len().saturating_mul(count) > MAX_WORK {
        return None;
    }
    let hit = |w: &[&str]| body_hash(w.iter().copied()) == want;
    lines.windows(count).position(hit).map(|i| i + 1)
}

struct Checker<'a> {
    store: &'a Store,
    texts: HashMap<String, Option<String>>,
    files: HashMap<String, Option<String>>,
    code: bool,
}

impl Checker<'_> {
    fn text(&mut self, path: &str) -> Option<&str> {
        let store = self.store;
        self.texts.entry(path.to_owned()).or_insert_with(|| text_of(store, path)).as_deref()
    }

    fn state(&mut self, source: &Source) -> Res<State> {
        let there = safe_path(&self.store.root, &source.path).is_ok_and(|f| f.is_file());
        if let (Some(name), true) = (&source.symbol, self.code) {
            let sql = "SELECT f.path AS path, s.start AS start, s.end AS end, s.body AS body FROM code_symbols s JOIN code_files f ON f.id=s.file \
                       WHERE s.short=? AND s.name=? ORDER BY f.path, s.start";
            let found = self.store.rows(sql, params![crate::codemap::calls::short(name), name])?;
            let here = found.iter().find(|r| s(r, "path") == source.path);
            let same = |r: &&Row| s(r, "body") == source.hash;
            let place = |r: &Row| format!("{}:{}-{}", s(r, "path"), int(r, "start").unwrap_or(0), int(r, "end").unwrap_or(0));
            if let Some(r) = here {
                let lines = (int(r, "start").unwrap_or(0), int(r, "end").unwrap_or(0));
                return Ok(match same(&r) {
                    true if source.lines == Some(lines) => State::Current,
                    true => State::Moved(place(r)),
                    false => State::Changed,
                });
            }
            return Ok(found.iter().find(same).map_or(State::Gone, |r| State::Moved(place(r))));
        }
        if !there {
            return Ok(State::Gone);
        }
        if let Some(lines) = source.lines {
            let Some(text) = self.text(&source.path) else { return Ok(State::Changed) };
            if lines_hash(text, lines).as_deref() == Some(&source.hash) {
                return Ok(State::Current);
            }
            let count = usize::try_from(lines.1 - lines.0 + 1).unwrap_or(0);
            let now = find_lines(text, count, &source.hash).map(|at| format!("{}:{at}-{}", source.path, at + count - 1));
            return Ok(now.map_or(State::Changed, State::Moved));
        }
        let store = self.store;
        let now = self.files.entry(source.path.clone()).or_insert_with(|| file_hash(store, &source.path));
        Ok(if now.as_deref() == Some(&source.hash) { State::Current } else { State::Changed })
    }

    /// Quotations with their source on the same line: `> "text" — path`. `(right, wrong, sources that are no text)`.
    fn quotes(&mut self, page: &str, text: &str, wrong: &mut Vec<Value>) -> (usize, usize) {
        let (mut right, mut unread) = (0, 0);
        for (i, line) in splitlines(text, false).into_iter().enumerate() {
            if !line.trim_start().starts_with('>') {
                continue;
            }
            let quoted: Vec<String> = rx::all(&QUOTE, line).iter().map(|m| squeeze(m.group(1).or(m.group(2)).or(m.group(3)).unwrap_or(""))).filter(|q| q.chars().count() >= QUOTE_CHARS).collect();
            if quoted.is_empty() {
                continue;
            }
            let links = rx::all(&LINK, line).into_iter().map(|m| m.group(1).or(m.group(2)).unwrap_or("").to_owned());
            let ticks = rx::all(&codelinks::BACKTICK, line).into_iter().map(|m| strip(m.group_str(1)).to_owned());
            let Some(source) = links.chain(ticks).find_map(|w| document(self.store, page, &w, true)) else { continue };
            let Some(body) = self.text(&source).map(squeeze) else {
                unread += quoted.len();
                continue;
            };
            for q in quoted {
                if body.contains(&q) {
                    right += 1;
                } else {
                    wrong.push(obj! {"path" => page, "line" => i + 1, "source" => source.as_str()});
                }
            }
        }
        (right, unread)
    }
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `sources` part of `verify`: a report, never an error.
pub fn check(store: &Store, top: usize) -> Res<Value> {
    let mut c = Checker { store, texts: HashMap::new(), files: HashMap::new(), code: code::ready(store)? };
    let citing: BTreeMap<String, ()> = store
        .rows("SELECT DISTINCT path FROM edges WHERE relation='REFERENCES' AND target IN (SELECT id FROM nodes WHERE type='CODE_FILE')", [])?
        .iter()
        .map(|r| (owned(r, "path"), ()))
        .collect();
    let (mut stamped, mut unstamped, mut counts) = (0, Vec::new(), [0_usize; 4]);
    let (mut rewrite, mut wrong) = (Vec::new(), Vec::new());
    let (mut right, mut unread) = (0, 0);
    let packs = strs(&store.cfg, "knowledge_paths").into_iter().filter(|p| p.starts_with(".qkb/")).map(|p| format!("{p}/")).collect::<Vec<_>>();
    for row in store.rows("SELECT path FROM files WHERE category='markdown' ORDER BY path", [])? {
        let page = s(&row, "path");
        if packs.iter().any(|p| page.starts_with(p.as_str())) || store.scope.is_history(page) {
            continue;
        }
        let Some(text) = store.scope.load(page).ok().and_then(|x| x.text) else { continue };
        let quotes = c.quotes(page, &text, &mut wrong);
        (right, unread) = (right + quotes.0, unread + quotes.1);
        let Some(stamp) = read_stamp(&text) else {
            if citing.contains_key(page) {
                unstamped.push(page.to_owned());
            }
            continue;
        };
        stamped += 1;
        let (mut weight, mut changes) = (0, Vec::new());
        for source in &stamp.sources {
            let state = c.state(source)?;
            let (slot, key, now) = match &state {
                State::Current => (0, "", None),
                State::Moved(now) => (1, "moved", Some(now.as_str())),
                State::Changed => (2, "changed", None),
                State::Gone => (3, "gone", None),
            };
            if let Some(n) = counts.get_mut(slot) {
                *n += 1;
            }
            if slot > 0 {
                weight += if slot == 1 { 1 } else if source.lines.is_some() { 100 } else { 10 };
                let lines = source.lines.map_or_else(String::new, |(a, b)| format!(":{a}-{b}"));
                changes.push(obj! {"state" => key, "source" => format!("{}{lines}", source.path), "symbol" => source.symbol.as_deref(), "now" => now});
            }
        }
        if !changes.is_empty() {
            rewrite.push((weight, obj! {"path" => page, "stamped" => stamp.day, "commit" => stamp.commit, "changes" => changes}));
        }
    }
    rewrite.sort_by_key(|x| std::cmp::Reverse(x.0));
    let [current, moved, changed, gone] = counts;
    let shown: Vec<Value> = rewrite.iter().take(top).map(|x| x.1.clone()).collect();
    Ok(obj! {"pages" => stamped, "unstamped" => unstamped.len(), "current" => current, "moved" => moved, "changed" => changed, "gone" => gone,
        "rewrite_count" => rewrite.len(), "rewrite" => shown,
        "quotes" => obj! {"right" => right, "wrong" => wrong.len(), "not_checked" => unread, "list" => wrong.into_iter().take(top).collect::<Vec<_>>()}})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(line: &str) -> Source {
        Source::parse(line).unwrap()
    }

    #[test]
    fn a_line_of_the_block_comes_back_as_it_was_written() {
        for line in [
            "0123456789abcdef src/my file.rs:10-42 | Store::open",
            "0123456789abcdef src/a.rs:100-120",
            "0123456789abcdef docs/rules: part 1.pdf",
        ] {
            assert_eq!(source(line).text(), line);
        }
        assert_eq!(Source::parse("no hash here"), None);
    }

    #[test]
    fn a_new_stamp_takes_the_place_of_the_old_one() {
        let one = Stamp { day: "2026-01-02".into(), commit: "0123456789".into(), sources: vec![source("0123456789abcdef src/a.rs")] };
        let two = Stamp { day: "2026-02-03".into(), commit: String::new(), sources: one.sources.clone() };
        let first = with_stamp("# A\r\ntext\r\n", &one);
        assert!(first.ends_with("text\r\n\r\n<!-- kb-sources 1 2026-01-02 0123456789\r\n0123456789abcdef src/a.rs\r\n-->\r\n"));
        assert_eq!(read_stamp(&first), Some(one));
        let second = with_stamp(&first, &two);
        assert_eq!((second.matches("kb-sources").count(), read_stamp(&second)), (1, Some(two)));
        assert_eq!(with_stamp(&second, &Stamp::default()), "# A\r\ntext\r\n");
        assert_eq!(read_stamp("<!-- kb-sources 9\n-->\n"), None);
    }

    #[test]
    fn line_ends_do_not_change_a_file_and_only_a_line_feed_ends_a_line() {
        assert_eq!(unix_ends(b"a\r\nb\r\r\n\rc\r".to_vec()), b"a\nb\r\n\rc\r");
        assert_eq!(code_lines("a\x0cb\u{2028}c\r\nd\n", false), ["a\x0cb\u{2028}c", "d"]);
        assert_eq!(lines_hash("a\r\nb\r\n", (2, 2)), lines_hash("\x0ca\nb", (2, 2)));
        assert_eq!(lines_hash("a\nb\n", (2, 3)), None);
    }

    #[test]
    fn moved_lines_are_found_again() {
        let want = body_hash(["b", "c"].into_iter());
        assert_eq!(find_lines("x\na\nb  \nc\n", 2, &want), Some(3));
        assert_eq!(find_lines("x\na\n", 2, &want), None);
    }
}
