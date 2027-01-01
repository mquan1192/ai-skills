//! Code in the index: the functions and types of ten language groups, their comments, and the places that name them.
//!
//! The tables stand beside the older ones, in the same file, and are filled by `q kb update`. Call sites are kept as they
//! are written; which function a call means is worked out when somebody asks (`resolve`), so that one changed file never
//! makes the rest of the index old.

pub mod contracts;
pub mod find;
pub mod resolve;

use crate::codemap::calls::{self, FileCode, Import, short};
use crate::codemap::{Lang, STACK, Sym};
use crate::core::{Res, Store, fold, line_no, on, query};
use crate::{ident, rx, secrets};
use qlib::hash;
use qlib::pyjson::{self, Opts, Value};
use qlib::text::{slice, strip};
use rusqlite::params;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the code tables hold; another number makes the next update read every code file again.
const FORMAT: &str = "2";
/// Larger files, and files with very long lines, are generated or packed: they give no symbols.
const MAX_BYTES: usize = 3 * 1024 * 1024;
const DOC_LINES: usize = 14;
const DOC_CHARS: isize = 400;
/// Different words of one body that are searched.
const TEXT_WORDS: usize = 300;

const DDL: &str = "
CREATE TABLE IF NOT EXISTS code_files(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, lang TEXT NOT NULL,
 partial INTEGER NOT NULL, test INTEGER NOT NULL, imports TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS code_symbols(id INTEGER PRIMARY KEY, uid TEXT NOT NULL, file INTEGER NOT NULL, name TEXT NOT NULL,
 short TEXT NOT NULL COLLATE NOCASE, kind TEXT NOT NULL, line INTEGER, start INTEGER, end INTEGER, sig TEXT, doc TEXT, body TEXT, test INTEGER);
CREATE INDEX IF NOT EXISTS code_symbols_uid ON code_symbols(uid);
CREATE INDEX IF NOT EXISTS code_symbols_file ON code_symbols(file);
CREATE INDEX IF NOT EXISTS code_symbols_short ON code_symbols(short);
CREATE TABLE IF NOT EXISTS code_calls(file INTEGER NOT NULL, source INTEGER, name TEXT NOT NULL COLLATE NOCASE, qual TEXT, form TEXT, line INTEGER, n INTEGER);
CREATE INDEX IF NOT EXISTS code_calls_file ON code_calls(file);
CREATE INDEX IF NOT EXISTS code_calls_name ON code_calls(name);
CREATE TABLE IF NOT EXISTS code_imports(file INTEGER NOT NULL, name TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS code_imports_file ON code_imports(file);
CREATE INDEX IF NOT EXISTS code_imports_name ON code_imports(name);
";
const TABLES: [&str; 5] = ["code_fts", "code_symbols", "code_calls", "code_imports", "code_files"];
const FTS: &str = "CREATE VIRTUAL TABLE IF NOT EXISTS code_fts USING fts5(name, sig, doc, path, text, content='', contentless_delete=1, \
                   tokenize='porter unicode61 remove_diacritics 2')";

/// Is code read into the index of this project?
pub fn wanted(store: &Store) -> bool {
    !on(&store.cfg, "skip_code_index")
}

/// The mark that an update leaves: the format, and the time of that update, because an older program leaves the mark
/// in place when it updates the index later.
pub fn mark(at: &str) -> String {
    format!("{FORMAT} {at}")
}

/// Do the code tables belong to the last update?
pub fn ready(store: &Store) -> Res<bool> {
    let mark = store.getmeta("last_indexed")?.map(|at| mark(&at));
    Ok(mark.is_some() && store.getmeta("code_format")? == mark)
}

/// True for an index with code files whose symbols are not there yet: one update adds them.
pub fn old(store: &Store) -> Res<bool> {
    if !wanted(store) || ready(store)? {
        return Ok(false);
    }
    let paths = store.rows("SELECT path FROM files WHERE category != 'markdown'", [])?;
    Ok(paths.iter().any(|r| lang_of(crate::core::s(r, "path")).is_some()))
}

pub fn lang_of(path: &str) -> Option<Lang> {
    Lang::of_extension(&rx::suffix_fold(path))
}

/// The hash of a piece of code: line ends and spaces at line ends do not count.
pub fn body_hash<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let text = lines.map(str::trim_end).collect::<Vec<_>>().join("\n");
    slice(&hash::sha256_hex(text.as_bytes()), 0, Some(16)).to_owned()
}

/// Code that checks other code.
pub fn is_test_path(path: &str) -> bool {
    let p = path.to_lowercase();
    let name = rx::basename(&p);
    let stem = name.split('.').next().unwrap_or("");
    p.split('/').rev().skip(1).any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec" | "specs" | "testing" | "e2e"))
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || matches!(stem, "tests" | "test" | "conftest")
        || name.contains(".test.")
        || name.contains(".spec.")
        || matches!(rx::suffix(path), ".cs" | ".java" | ".kt") && (stem.ends_with("test") || stem.ends_with("tests"))
}

fn is_test_name(name: &str) -> bool {
    name.split("::").any(|p| matches!(p, "tests" | "test"))
}

/// The words of an identifier: `parseHTMLText_v2` → `parse html text v2`.
pub fn words_of(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (i, x) in c.iter().enumerate() {
        if !x.is_alphanumeric() {
            out.push(' ');
            continue;
        }
        let before = i.checked_sub(1).and_then(|k| c.get(k));
        let after = c.get(i + 1);
        let cut = x.is_uppercase() && before.is_some_and(|b| b.is_lowercase() || b.is_ascii_digit() || b.is_uppercase() && after.is_some_and(|a| a.is_lowercase()));
        if cut {
            out.push(' ');
        }
        out.extend(x.to_lowercase());
    }
    out
}

// ---------------------------------------------------------------- writing

pub fn ensure(store: &Store) -> Res<()> {
    store.db.execute_batch(DDL)?;
    Ok(store.db.execute_batch(FTS)?)
}

pub fn remove(store: &Store, path: &str) -> Res<()> {
    let rows = query(&store.db, "SELECT id FROM code_files WHERE path=?", params![path])?;
    let Some(id) = rows.first().and_then(|r| crate::core::int(r, "id")) else { return Ok(()) };
    store.run("DELETE FROM code_fts WHERE rowid IN (SELECT id FROM code_symbols WHERE file=?)", params![id])?;
    for (table, key) in [("code_symbols", "file"), ("code_calls", "file"), ("code_imports", "file"), ("code_files", "id")] {
        store.run(&format!("DELETE FROM {table} WHERE {key}=?"), params![id])?;
    }
    Ok(())
}

pub fn clear(store: &Store) -> Res<()> {
    for table in TABLES {
        store.db.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))?;
    }
    ensure(store)
}

/// Drop the code tables: `skip_code_index` was turned on.
pub fn drop_all(store: &Store) -> Res<()> {
    for table in TABLES {
        store.db.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))?;
    }
    store.run("DELETE FROM meta WHERE key='code_format'", []).map(|_| ())
}

/// One file to read.
pub struct Job<'a> {
    pub path: &'a str,
    pub text: &'a str,
}

struct Extra {
    doc: String,
    /// Hash of the body.
    body: String,
    /// The words of the body, for the search only.
    words: String,
}

struct Done {
    lang: Lang,
    code: FileCode,
    /// What is kept of the text, by symbol.
    extra: Vec<Extra>,
}

pub fn unreadable(text: &str) -> bool {
    text.len() > MAX_BYTES || text.len() > 100_000 && text.len() / (text.matches('\n').count() + 1) > 400
}

fn read(job: &Job<'_>) -> Option<Done> {
    let lang = lang_of(job.path)?;
    if text_starts_xml(job.text) {
        return None; // Qt Linguist keeps translations in .ts files
    }
    if unreadable(job.text) {
        return Some(Done { lang, code: FileCode { partial: true, ..FileCode::default() }, extra: Vec::new() });
    }
    let text = job.text.replace("\r\n", "\n");
    let code = calls::read(&text, lang);
    let lines: Vec<&str> = text.split('\n').collect();
    let words = body_words(&text, &code.syms);
    let extra = code.syms.iter().zip(words).map(|(s, words)| Extra { doc: doc(&lines, s, lang), body: body(&lines, s.begin, s.end), words }).collect();
    Some(Done { lang, code, extra })
}

/// Words that name a secret: the literal on the same line is not searched, whatever it looks like.
const SECRET_NAMES: [&str; 10] = ["password", "passwd", "pwd", "secret", "token", "credential", "api_key", "apikey", "access_key", "private_key"];

/// Does this look like letters drawn by a machine: a key, a hash, a token? Judged as a whole, before it is cut into words.
/// A name in the code itself is cut into short words more often than the text of a literal, so it needs a digit as well.
fn random(run: &str, literal: bool) -> bool {
    let count = |f: fn(&char) -> bool| run.chars().filter(f).count();
    let (letters, digits) = (count(|c| c.is_ascii_alphabetic()), count(|c| c.is_ascii_digit()));
    if letters + digits < 16 {
        return false;
    }
    if digits > 0 && run.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return true;
    }
    let mixed = run.contains(|c: char| c.is_ascii_uppercase()) && run.contains(|c: char| c.is_ascii_lowercase());
    // the words of a name have more letters than the pieces of a key
    let pieces = words_of(run).split_whitespace().count();
    let least = if literal { 42 } else { 28 };
    mixed && (literal || digits > 0) && (letters + digits) * 10 < pieces * least
}

/// A line of code without what may be a key or a password.
fn without_keys(line: &str) -> Cow<'_, str> {
    let quoted = line.contains(['"', '\'', '`']);
    let named = quoted && {
        let low = line.to_lowercase();
        // `token`, not `tokenizer`
        let ends = |at: usize| low.get(at..).is_none_or(|t| !t.starts_with(|c: char| c.is_ascii_alphabetic()));
        SECRET_NAMES.iter().any(|n| low.match_indices(n).any(|(at, _)| ends(at + n.len())))
    };
    let run = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-');
    if !named && !line.split(|c| !run(c)).any(|w| random(w, quoted)) {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(['"', '\'', '`']) {
        let sign = rest.get(at..=at).unwrap_or("");
        out.push_str(rest.get(..at).unwrap_or(""));
        let tail = rest.get(at + 1..).unwrap_or("");
        let Some(end) = tail.find(sign) else {
            // a literal that goes on: nothing of it when the line names a secret
            rest = if named { "" } else { tail };
            out.push(' ');
            continue;
        };
        let text = tail.get(..end).unwrap_or("");
        let word = !text.contains(char::is_whitespace);
        out.push(' ');
        if !(word && (named && text.len() >= 6 || text.chars().all(run) && random(text, true))) {
            out.push_str(text);
        }
        out.push(' ');
        rest = tail.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    Cow::Owned(out.split(|c| !run(c)).filter(|w| !random(w, false)).collect::<Vec<_>>().join(" "))
}

/// The words on the lines of each symbol, every one once. A line belongs to the innermost symbol around it, so that a
/// class does not answer for its methods.
fn body_words(text: &str, syms: &[Sym]) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut owner: Vec<Option<usize>> = vec![None; lines.len()];
    let mut wide_first: Vec<usize> = (0..syms.len()).collect();
    wide_first.sort_by_key(|i| syms.get(*i).map(|s| std::cmp::Reverse(s.end.saturating_sub(s.begin))));
    for i in wide_first {
        let Some(s) = syms.get(i) else { continue };
        for o in owner.iter_mut().take(s.end).skip(s.begin.saturating_sub(1)) {
            *o = Some(i);
        }
    }
    let mut seen: Vec<HashSet<String>> = vec![HashSet::new(); syms.len()];
    let mut out: Vec<String> = vec![String::new(); syms.len()];
    for (line, own) in lines.iter().zip(owner) {
        let Some((seen, out)) = own.and_then(|i| Some((seen.get_mut(i)?, out.get_mut(i)?))) else { continue };
        for w in words_of(&without_keys(line)).split_whitespace() {
            // `sha256` is a word; a longer mix of letters and digits is a key, a hash or a password
            let word = (3..=24).contains(&w.len()) && !w.starts_with(|c: char| c.is_ascii_digit()) && (w.len() <= 6 || !w.contains(|c: char| c.is_ascii_digit()));
            if word && seen.len() < TEXT_WORDS && !seen.contains(w) {
                seen.insert(w.to_owned());
                out.push_str(w);
                out.push(' ');
            }
        }
    }
    out
}

fn text_starts_xml(text: &str) -> bool {
    let head = text.trim_start_matches('\u{feff}').trim_start();
    head.starts_with("<?xml") || head.starts_with("<!DOCTYPE TS")
}

pub fn body(lines: &[&str], begin: usize, end: usize) -> String {
    body_hash(lines.iter().take(end).skip(begin.saturating_sub(1)).copied())
}

/// The comment above a symbol, or the text at the top of a Python function, on one line.
fn doc(lines: &[&str], s: &Sym, lang: Lang) -> String {
    let hash = matches!(lang, Lang::Py | Lang::Ps1);
    let is_comment = |l: &&&str| {
        let t = strip(l);
        if hash { t.starts_with('#') } else { t.starts_with(['*']) || t.starts_with("//") || t.starts_with("/*") || t.ends_with("*/") }
    };
    let above: Vec<&&str> = lines.iter().take(s.begin.saturating_sub(1)).rev().take_while(is_comment).take(DOC_LINES).collect();
    let mut text: Vec<String> = above.iter().rev().map(|l| strip(l).trim_matches(['/', '*', '#', '!', ' ', '<', '>']).to_owned()).collect();
    if lang == Lang::Py {
        let mut body = lines.iter().take(s.end).skip(s.line.saturating_sub(1)).skip_while(|l| !l.trim_end().ends_with(':')).skip(1);
        if let Some(first) = body.next().map(|l| strip(l).trim_start_matches(['r', 'R', 'u', 'f', 'b']))
            && let Some(quote) = ["\"\"\"", "'''"].into_iter().find(|q| first.starts_with(q))
        {
            let first = first.get(3..).unwrap_or("");
            if let Some((one, _)) = first.split_once(quote) {
                text.push(one.to_owned());
            } else {
                text.push(first.to_owned());
                for l in body.take(DOC_LINES) {
                    if let Some((last, _)) = l.split_once(quote) {
                        text.push(strip(last).to_owned());
                        break;
                    }
                    text.push(strip(l).to_owned());
                }
            }
        }
    }
    let text = text.join(" ");
    let text = slice(strip(&text), 0, Some(DOC_CHARS)).to_owned();
    // a comment can hold a key as well as a page can
    if text.is_empty() { text } else { secrets::mask(&text).0 }
}

fn imports_json(list: &[Import]) -> String {
    let rows: Vec<Value> = list.iter().map(|i| Value::from(vec![i.alias.as_str(), i.module.as_str(), i.name.as_str()])).collect();
    pyjson::dumps(&Value::from(rows), Opts::utf8().compact())
}

/// Read the files, several at a time, and write their rows. The old rows of a file are gone already.
pub fn write(store: &Store, jobs: &[Job<'_>]) -> Res<()> {
    let results: Mutex<Vec<(usize, Done)>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8).min(jobs.len());
    std::thread::scope(|scope| -> Res<()> {
        for _ in 0..threads {
            let work = || {
                while let Some((i, job)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, jobs.get(i)?))) {
                    if let Some(done) = read(job)
                        && let Ok(mut list) = results.lock()
                    {
                        list.push((i, done));
                    }
                }
            };
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work)?;
        }
        Ok(())
    })?;
    let mut results = results.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    results.sort_by_key(|r| r.0);
    for (i, done) in results {
        if let Some(job) = jobs.get(i) {
            write_file(store, job.path, &done)?;
        }
    }
    Ok(())
}

fn write_file(store: &Store, path: &str, done: &Done) -> Res<()> {
    let test = is_test_path(path);
    let code = &done.code;
    let row = params![path, done.lang.key(), code.partial, test, imports_json(&code.imports)];
    store.run("INSERT INTO code_files(path,lang,partial,test,imports) VALUES (?,?,?,?,?)", row)?;
    let file = store.db.last_insert_rowid();
    let names: HashSet<&str> = code.imports.iter().map(|i| i.name.as_str()).filter(|n| !matches!(*n, "" | "*" | "default")).collect();
    for name in names {
        store.run("INSERT INTO code_imports VALUES (?,?)", params![file, name])?;
    }
    let mut order: HashMap<&str, usize> = HashMap::new();
    let mut ids = Vec::with_capacity(code.syms.len());
    let path_words = words_of(path);
    for (s, Extra { doc, body, words }) in code.syms.iter().zip(&done.extra) {
        let n = order.entry(&s.name).or_insert(0);
        let uid = ident!("symbol", path, s.name.as_str(), *n);
        *n += 1;
        let (line, start, end) = (line_no(s.line), line_no(s.begin), line_no(s.end));
        let own_test = test || is_test_name(&s.name);
        store.run(
            "INSERT INTO code_symbols(uid,file,name,short,kind,line,start,end,sig,doc,body,test) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
            params![uid, file, s.name, short(&s.name), &*s.kind, line, start, end, s.sig, doc, body, own_test],
        )?;
        let id = store.db.last_insert_rowid();
        ids.push(id);
        let name = format!("{} {}", words_of(&s.name), short(&s.name).to_lowercase());
        let row = params![id, name, fold(&words_of(&s.sig)), fold(doc), path_words, fold(words)];
        store.run("INSERT INTO code_fts(rowid,name,sig,doc,path,text) VALUES (?,?,?,?,?,?)", row)?;
    }
    for c in &code.calls {
        // a name given by `use f as g` is kept as `f`
        let real = code.imports.iter().find(|i| i.alias == c.name && !matches!(i.name.as_str(), "" | "*" | "default"));
        let name = if c.qual.is_empty() { real.map_or(c.name.as_str(), |i| i.name.as_str()) } else { &c.name };
        // Java, Kotlin and PHP keep the written name too: the own package can have a type with the real name
        let written = (matches!(done.lang, Lang::Java | Lang::Kt | Lang::Php) && name != c.name).then(|| format!("={}", c.name));
        let qual = written.as_deref().unwrap_or(&c.qual);
        let source = c.source.and_then(|k| ids.get(k));
        let row = params![file, source, name, qual, c.form.key(), line_no(c.line), line_no(c.count)];
        store.run("INSERT INTO code_calls VALUES (?,?,?,?,?,?,?)", row)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_passwords_give_no_words() {
        let hidden = |line: &str| words_of(&without_keys(line)).split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(hidden("client(\"wJalrXUtnFEMIK7MDENGbPxRfiCY\")"), "client");
        assert_eq!(hidden("client(\"wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY\")"), "client");
        assert_eq!(hidden("client('5f4d9eb352fbfd1f35b90453b7d8ca76')"), "client");
        assert_eq!(hidden("db_password = \"correcthorse\""), "db password");
        assert_eq!(hidden("raise Error(\"the password is too short\")"), "raise error the password is too short");
    }

    #[test]
    fn names_and_routes_stay_searchable() {
        for line in ["router.get(\"/api/v1/orders/history\")", "let parseHTMLTextFromResponse_v2 = 1", "startHTTP2ServerWithTLS13Config()", "SELECT_ORDER_ITEMS_BY_ID", "repo.getUserByIdOrNull(id)"] {
            assert!(matches!(without_keys(line), Cow::Borrowed(_)), "{line}");
        }
    }
}
