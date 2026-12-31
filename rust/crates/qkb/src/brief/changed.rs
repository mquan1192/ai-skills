//! `q kb brief --diff`: the functions that differ from a commit, who uses each of them outside the change, and what still
//! names a function that is gone. Both versions of a file are read as code; the line numbers of a diff are not needed.

use super::pages::{self, Place};
use super::{LISTED, Users};
use crate::code::resolve::{Resolver, Symbol};
use crate::code::{self, body};
use crate::codemap::calls::{self, FileCode, short};
use crate::core::{KErr, Res, Row, Store, int, s};
use crate::rx::{self, is_word};
use qlib::obj;
use qlib::proc::{self, Opts};
use qlib::pyjson::Value;
use qlib::text::splitlines;
use rusqlite::params;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Duration;

/// A diff with more code files is read only up to here; the answer says how many are left out.
const MAX_FILES: usize = 300;
const MAX_BYTES: usize = 3 * 1024 * 1024;

/// What happened to a function between two versions of its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Removed,
    Signature,
    Body,
    New,
}

impl State {
    pub fn key(self) -> &'static str {
        match self {
            State::Removed => "removed",
            State::Signature => "signature",
            State::Body => "body",
            State::New => "new",
        }
    }
}

/// A function or type that differs; the lines are those of the new version, or of the old one when it is gone.
#[derive(Debug, Clone)]
pub struct Change {
    pub path: String,
    pub name: String,
    pub state: State,
    pub line: usize,
    /// Its signature before the change; empty when it is new.
    pub was: String,
    /// Its lines in both versions.
    pub spans: Vec<(i64, i64)>,
}

fn git(store: &Store, args: &[&str]) -> Res<Vec<u8>> {
    let program = proc::which("git").ok_or_else(|| KErr::q("git is not on the PATH: --diff needs it"))?;
    let fixed = ["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"];
    let opts = Opts { cwd: Some(store.root.clone()), timeout: Some(Duration::from_secs(30)), ..Opts::default() };
    let words: Vec<&str> = fixed.iter().chain(args).copied().collect();
    let out = proc::run(&program, &words, &opts).map_err(|e| KErr::q(e.to_string()))?;
    if out.code == Some(0) { Ok(out.stdout) } else { Err(KErr::q("git found no such commit, or this folder is not in a git repository")) }
}

fn list(bytes: &[u8]) -> Vec<String> {
    bytes.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect()
}

/// `(symbol, body hash)` by name and order, for one version.
fn symbols(code: &FileCode, text: &str) -> BTreeMap<(String, usize), (usize, String)> {
    let lines: Vec<&str> = splitlines(text, false);
    let mut order: HashMap<&str, usize> = HashMap::new();
    let mut out = BTreeMap::new();
    for (i, sym) in code.syms.iter().enumerate() {
        let n = order.entry(&sym.name).or_insert(0);
        out.insert((sym.name.clone(), *n), (i, body(&lines, sym.begin, sym.end)));
        *n += 1;
    }
    out
}

/// What differs between two versions of one file. A type counts only when its own lines changed, not a member of it.
pub fn compare(path: &str, old: &str, new: &str) -> Vec<Change> {
    let Some(lang) = code::lang_of(path) else { return Vec::new() };
    if old.len().max(new.len()) > MAX_BYTES {
        return Vec::new();
    }
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    let (a, b) = (calls::read(&old, lang), calls::read(&new, lang));
    let (before, after) = (symbols(&a, &old), symbols(&b, &new));
    let span = |code: &FileCode, i: usize| code.syms.get(i).map(|x| (crate::core::line_no(x.begin), crate::core::line_no(x.end)));
    let plain = |sig: &str| sig.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for (key, (i, hash)) in &after {
        let Some(sym) = b.syms.get(*i) else { continue };
        let known = before.get(key);
        let state = match known.and_then(|k| Some((a.syms.get(k.0)?, &k.1))) {
            None => State::New,
            Some((was, _)) if plain(&was.sig) != plain(&sym.sig) => State::Signature,
            Some((_, h)) if h != hash => State::Body,
            Some(_) => continue,
        };
        let spans = [span(&b, *i), known.and_then(|k| span(&a, k.0))].into_iter().flatten().collect();
        let was = known.and_then(|k| a.syms.get(k.0)).map(|x| x.sig.clone()).unwrap_or_default();
        out.push(Change { path: path.to_owned(), name: sym.name.clone(), state, line: sym.line, was, spans });
    }
    for (key, (i, _)) in before.iter().filter(|x| !after.contains_key(x.0)) {
        let Some(sym) = a.syms.get(*i) else { continue };
        let spans = span(&a, *i).into_iter().collect();
        out.push(Change { path: path.to_owned(), name: key.0.clone(), state: State::Removed, line: sym.line, was: sym.sig.clone(), spans });
    }
    let child = |outer: &Change, c: &Change| {
        c.name.strip_prefix(outer.name.as_str()).is_some_and(|rest| rest.starts_with([':', '.']))
            || c.name != outer.name && {
                // lines of one version only: the new one stands first, except for a symbol that is gone
                let own = outer.spans.get(usize::from(c.state == State::Removed));
                own.zip(c.spans.first()).is_some_and(|(o, x)| o.0 <= x.0 && x.1 <= o.1 && o != x)
            }
    };
    let keep: Vec<bool> = out.iter().map(|c| c.state != State::Body || !out.iter().any(|o| child(c, o))).collect();
    let mut out: Vec<Change> = out.into_iter().zip(keep).filter(|x| x.1).map(|x| x.0).collect();
    out.sort_by_key(|x| (x.state, x.line));
    out
}

/// Places in the files of today that still name a function that is gone. The index may be older than the files.
fn still_named(store: &Store, r: &Resolver<'_>, change: &Change) -> Res<(Vec<Value>, bool)> {
    let name = short(&change.name);
    let elsewhere = r.named(name)?.iter().any(|s| s.short() == name && !(s.file.path == change.path && s.name == change.name));
    let mut texts: HashMap<i64, Option<String>> = HashMap::new();
    let mut out = Vec::new();
    for site in r.sites_of_name(name)? {
        let file = r.file(site.file)?;
        if site.name != name || code::lang_of(&change.path) != Some(file.lang) {
            continue;
        }
        let text = texts.entry(site.file).or_insert_with(|| store.scope.read(&file.path).ok().map(|x| x.0));
        let Some(text) = text else { continue };
        let holds = |line: &str| {
            rx::places(name, line).any(|at| {
                let end = |c: Option<char>| c.is_none_or(|c| !is_word(c));
                end(line.get(..at).and_then(|t| t.chars().next_back())) && end(line.get(at + name.len()..).and_then(|t| t.chars().next()))
            })
        };
        let lines = splitlines(text, false);
        let near = usize::try_from(site.line).unwrap_or(0).saturating_sub(1);
        let at = Some(near).filter(|i| lines.get(*i).is_some_and(|l| holds(l))).or_else(|| lines.iter().position(|l| holds(l)));
        if let Some(at) = at {
            let place = obj! {"path" => file.path.as_str(), "line" => at + 1};
            if !out.contains(&place) {
                out.push(place);
            }
        }
    }
    Ok((out, elsewhere))
}

fn present(store: &Store, r: &Resolver<'_>, change: &Change, files: &BTreeSet<String>) -> Res<(Row, Vec<String>)> {
    let mut row = super::row(obj! {"name" => change.name.as_str(), "path" => change.path.as_str(), "line" => change.line, "state" => change.state.key()});
    if change.state == State::Removed {
        let (places, elsewhere) = still_named(store, r, change)?;
        row.insert("still_named".into(), Value::from(places.len()));
        row.insert("name_exists_elsewhere".into(), Value::from(elsewhere));
        row.insert("list".into(), Value::from(places.into_iter().take(6).collect::<Vec<_>>()));
        return Ok((row, Vec::new()));
    }
    let Some(file) = r.file_at(&change.path)? else { return Ok((row, Vec::new())) };
    let own: Vec<Rc<Symbol>> = r.of_file(file.id)?.into_iter().filter(|s| s.name == change.name).collect();
    let mut users = Users::default();
    if let Some(symbol) = own.first() {
        users.add(r.uses(symbol)?, |u| files.contains(&u.file.path));
        if change.state == State::Signature {
            let mut bound = r.contracts(symbol, &change.was)?;
            bound.retain(|s| !files.contains(&s.file.path));
            super::contracts(&mut row, &bound);
        }
    }
    let shown = users.present(&file.dir, 4);
    let tests = users.files.iter().filter(|f| f.1.test).map(|f| f.0.clone()).collect();
    row.insert("used_by".into(), shown);
    Ok((row, tests))
}

/// The brief of a change: the working files against `base`.
pub fn brief(store: &Store, base: &str) -> Res<Row> {
    super::ready(store)?;
    if base.starts_with('-') || base.contains(':') {
        return Err(KErr::q("--base takes a commit, branch or tag"));
    }
    let mut paths = list(&git(store, &["diff", "--no-ext-diff", "--no-renames", "--name-only", "--relative", "-z", base, "--"])?);
    paths.extend(list(&git(store, &["ls-files", "--others", "--exclude-standard", "-z"])?));
    paths.sort();
    paths.dedup();
    let total = paths.len();
    let mut code_files: Vec<String> = paths.into_iter().filter(|p| code::lang_of(p).is_some()).collect();
    let left = code_files.len().saturating_sub(MAX_FILES);
    code_files.truncate(MAX_FILES);
    let r = Resolver::new(store);
    let files: BTreeSet<String> = code_files.iter().cloned().collect();
    let (mut changes, mut unread, mut old_index) = (Vec::new(), Vec::new(), 0);
    for path in &code_files {
        // the old version of a new file does not exist
        let old = git(store, &["show", "--no-textconv", &format!("{base}:./{path}")]).unwrap_or_default();
        let new = std::fs::read(store.root.join(path)).unwrap_or_default();
        changes.extend(compare(path, &String::from_utf8_lossy(&old), &String::from_utf8_lossy(&new)));
        if store.scope.category(path).is_none() {
            unread.push(path.as_str());
        } else {
            let hash = store.row("SELECT hash FROM files WHERE path=?", params![path])?;
            let known = hash.map_or("BROKEN", |h| store.source_status(path, s(&h, "hash")));
            let gone = !store.root.join(path).exists();
            old_index += usize::from(if gone { r.file_at(path)?.is_some() } else { known != "CURRENT" });
        }
    }
    let (mut rows, mut tests) = (Vec::new(), BTreeSet::new());
    for change in changes.iter().filter(|c| c.state != State::New) {
        let (row, found) = present(store, &r, change, &files)?;
        rows.push(row);
        tests.extend(found);
    }
    let reach = |row: &Row| {
        let used = row.get("used_by").and_then(|u| u.get("files")).and_then(Value::as_i64).unwrap_or(0);
        (int(row, "still_named").unwrap_or(0), used)
    };
    rows.sort_by_key(|row| std::cmp::Reverse((s(row, "state") == "removed" && reach(row).0 > 0, s(row, "state") == "signature", reach(row))));
    let place = |c: &Change| Place { path: c.path.clone(), lines: c.spans.clone() };
    let mut places: Vec<Place> = changes.iter().map(place).collect();
    places.extend(code_files.iter().filter(|p| !changes.iter().any(|c| c.path == **p)).map(|p| Place { path: p.clone(), lines: Vec::new() }));
    let mut names: Vec<String> = changes.iter().filter(|c| c.state != State::New).map(|c| c.name.clone()).collect();
    names.sort();
    names.dedup();
    let told = pages::about(store, &places, &names)?;
    let count = |state: State| changes.iter().filter(|c| c.state == state).count();
    let mut out = super::row(obj! {"base" => base, "files" => total, "code_files" => code_files.len() + left, "left_out" => left,
        "not_indexed" => unread, "count" => obj! {"removed" => count(State::Removed), "signature" => count(State::Signature),
        "body" => count(State::Body), "new" => count(State::New)},
        "new" => changes.iter().filter(|c| c.state == State::New).take(LISTED).map(|c| c.name.as_str()).collect::<Vec<_>>(),
        "changes" => rows.iter().take(LISTED * 2).cloned().map(Value::Object).collect::<Vec<_>>(),
        "tests" => tests.iter().take(LISTED).map(String::as_str).collect::<Vec<_>>(), "test_files" => tests.len()});
    super::finish(store, &mut out, &told)?;
    if old_index > 0 {
        out.insert("index_older_for".into(), Value::from(old_index));
        if let Some(next) = out.get_mut("next").and_then(Value::as_array_mut) {
            next.insert(0, Value::from("qkb update"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(path: &str, old: &str, new: &str) -> Vec<(String, &'static str)> {
        compare(path, old, new).into_iter().map(|c| (c.name, c.state.key())).collect()
    }

    #[test]
    fn a_change_is_named_by_its_function() {
        let old = "pub fn a(x: u8) -> u8 {\n    x\n}\n\npub fn b() {}\n\npub fn c() {}\n";
        let new = "pub fn a(x: u16) -> u8 {\n    0\n}\n\npub fn b() {\n    c();\n}\n\npub fn d() {}\n";
        let want = [("c", "removed"), ("a", "signature"), ("b", "body"), ("d", "new")];
        assert_eq!(states("src/x.rs", old, new), want.map(|(n, s)| (n.to_owned(), s)));
    }

    #[test]
    fn moved_lines_and_other_line_ends_are_no_change() {
        let old = "pub fn a() {\n    b();\n}\n";
        assert!(states("x.rs", old, &format!("// note\n\n{old}")).is_empty());
        assert!(states("x.rs", old, &old.replace('\n', "\r\n")).is_empty());
        assert!(states("x.txt", old, "").is_empty());
    }

    #[test]
    fn a_class_is_not_reported_for_a_change_in_its_method() {
        let old = "class Order:\n    def f(self):\n        return 1\n\n    def g(self):\n        return 1\n";
        let new = "class Order:\n    def f(self):\n        return 2\n\n    def g(self):\n        return 1\n";
        assert_eq!(states("x.py", old, new), [("Order.f".to_owned(), "body")]);
    }
}
