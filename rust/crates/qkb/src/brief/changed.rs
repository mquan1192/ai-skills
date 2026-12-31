//! `q kb brief --diff`: the functions that differ from a commit, who uses each of them outside the change, and what still
//! names a function that is gone. Both versions of a file are read as code; the line numbers of a diff are not needed.

use super::pages::{self, Place};
use super::{LISTED, Users, mentions};
use crate::code::resolve::{Resolver, Symbol, Use, Uses, is_default_mark};
use crate::code::{self, body};
use crate::codemap::calls::{self, FileCode, is_callable, short};
use crate::core::{KErr, Res, Row, Store, decode, int, s};
use crate::codemap::{Lang, STACK};
use qlib::obj;
use qlib::proc::{self, Opts};
use qlib::pyjson::Value;
use qlib::text::{code_lines, slice};
use rusqlite::params;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A diff with more code files is read only up to here; the answer says how many are left out.
const MAX_FILES: usize = 300;

/// What happened to a function between two versions of its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    pub callable: bool,
    /// Its signature before the change; empty when it is new.
    pub was: String,
    /// It was the default export of its file: others import it under any name.
    pub default: bool,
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

/// The symbols of one version by name: `(number, body hash)`.
fn symbols<'a>(code: &'a FileCode, text: &str) -> BTreeMap<&'a str, Vec<(usize, String)>> {
    let lines = code_lines(text, false);
    let mut out: BTreeMap<&str, Vec<(usize, String)>> = BTreeMap::new();
    for (i, sym) in code.syms.iter().enumerate() {
        out.entry(&sym.name).or_default().push((i, body(&lines, sym.begin, sym.end)));
    }
    out
}

fn plain(sig: &str) -> String {
    sig.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which old symbol became which new one, for symbols of one name (overloads, two `impl` blocks with a `fmt`): the same
/// body first, then the same signature, then the order in the file.
fn pairs(a: &FileCode, b: &FileCode, old: &[(usize, String)], new: &[(usize, String)]) -> (Vec<(usize, Option<usize>)>, Vec<usize>) {
    let mut free: Vec<Option<&(usize, String)>> = old.iter().map(Some).collect();
    let mut found: Vec<Option<usize>> = vec![None; new.len()];
    let sig = |code: &FileCode, i: usize| code.syms.get(i).map(|s| plain(&s.sig)).unwrap_or_default();
    let old_sigs: Vec<String> = old.iter().map(|x| sig(a, x.0)).collect();
    for step in 0..3 {
        // `(what must agree, place in the list)` of the old ones that are still free
        let mut open: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for (k, x) in free.iter().enumerate() {
            if let Some(x) = x {
                let key = match step { 0 => x.1.as_str(), 1 => old_sigs.get(k).map_or("", String::as_str), _ => "" };
                open.entry(key).or_default().push_back(k);
            }
        }
        for (slot, x) in found.iter_mut().zip(new).filter(|(slot, _)| slot.is_none()) {
            let own = if step == 1 { sig(b, x.0) } else { String::new() };
            let key = match step { 0 => x.1.as_str(), _ => own.as_str() };
            if let Some(k) = open.get_mut(key).and_then(VecDeque::pop_front) {
                *slot = free.get_mut(k).and_then(Option::take).map(|x| x.0);
            }
        }
    }
    (new.iter().map(|x| x.0).zip(found).collect(), free.into_iter().flatten().map(|x| x.0).collect())
}

/// The text without the marks of a merge that is not finished, and without its second side; nothing when it has no marks.
fn first_side(text: &str) -> Option<String> {
    let mark = |l: &str, sign: &str| l.strip_prefix(sign).is_some_and(|r| r.is_empty() || r.starts_with([' ', '\r']));
    let lines: Vec<&str> = text.split('\n').collect();
    let has = |sign: &str| lines.iter().any(|l| mark(l, sign));
    if !(has("<<<<<<<") && has("=======") && has(">>>>>>>")) {
        return None;
    }
    let (mut first, mut second) = (false, false);
    let kept = lines.iter().map(|l| {
        if !first && !second && mark(l, "<<<<<<<") {
            first = true;
        } else if first && (mark(l, "|||||||") || mark(l, "=======")) {
            (first, second) = (false, true);
        } else if second && mark(l, ">>>>>>>") {
            second = false;
        } else if !second {
            return *l;
        }
        ""
    });
    Some(kept.collect::<Vec<_>>().join("\n"))
}

/// What differs between two versions of one file. A type counts only when its own lines changed, not a member of it.
/// `None`: too large, or packed code.
pub fn compare(path: &str, old: &str, new: &str) -> Option<Vec<Change>> {
    let Some(lang) = code::lang_of(path) else { return Some(Vec::new()) };
    if code::unreadable(old) || code::unreadable(new) {
        return None;
    }
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    let (a, b) = (calls::read(&old, lang), calls::read(&new, lang));
    let (before, after) = (symbols(&a, &old), symbols(&b, &new));
    let span = |code: &FileCode, i: usize| code.syms.get(i).map(|x| (crate::core::line_no(x.begin), crate::core::line_no(x.end)));
    let hash = |list: &[(usize, String)], i: usize| list.iter().find(|x| x.0 == i).map(|x| x.1.clone());
    let mut out = Vec::new();
    let names: BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
    for name in names {
        let list = |of: &BTreeMap<&str, Vec<(usize, String)>>| of.get(name).cloned().unwrap_or_default();
        let (olds, news) = (list(&before), list(&after));
        let (matched, gone) = pairs(&a, &b, &olds, &news);
        for (i, known) in matched {
            let Some(sym) = b.syms.get(i) else { continue };
            let was = known.and_then(|k| a.syms.get(k));
            let state = match (was, known) {
                (Some(was), _) if plain(&was.sig) != plain(&sym.sig) => State::Signature,
                (Some(_), Some(k)) if hash(&olds, k) != hash(&news, i) => State::Body,
                (Some(_), _) => continue,
                _ => State::New,
            };
            let spans = [span(&b, i), known.and_then(|k| span(&a, k))].into_iter().flatten().collect();
            let was = was.map(|x| x.sig.clone()).unwrap_or_default();
            out.push(Change { path: path.to_owned(), name: sym.name.clone(), state, line: sym.line, callable: is_callable(&sym.kind), was, default: false, spans });
        }
        for sym in gone.into_iter().filter_map(|i| Some((i, a.syms.get(i)?))) {
            let ((i, sym), state) = (sym, State::Removed);
            let spans = span(&a, i).into_iter().collect();
            let default = a.imports.iter().any(|x| is_default_mark(x) && x.name == sym.name);
            out.push(Change { path: path.to_owned(), name: name.to_owned(), state, line: sym.line, callable: is_callable(&sym.kind), was: sym.sig.clone(), default, spans });
        }
    }
    let mut out = without_outer(out);
    out.sort_by_key(|x| (x.state, x.line));
    Some(out)
}

/// Leaves out a changed type or function when the change is one of a member or an inner function that is listed as well.
fn without_outer(all: Vec<Change>) -> Vec<Change> {
    let mut outer: HashSet<&str> = HashSet::new();
    // lines of one version only: the new one stands first, except for a symbol that is gone
    let mut lines: [Vec<(i64, i64)>; 2] = [Vec::new(), Vec::new()];
    for c in &all {
        for (i, _) in c.name.match_indices([':', '.']) {
            outer.extend(c.name.get(..i));
        }
        let version = usize::from(c.state == State::Removed);
        lines.get_mut(version).into_iter().for_each(|l| l.extend(c.spans.first()));
    }
    lines.iter_mut().for_each(|l| l.sort_unstable());
    let holds = |own: Option<&(i64, i64)>, list: &[(i64, i64)]| {
        own.is_some_and(|o| list.iter().skip(list.partition_point(|x| x.0 < o.0)).take_while(|x| x.0 <= o.1).any(|x| x.1 <= o.1 && x != o))
    };
    let keep: Vec<bool> = all.iter().map(|c| {
        c.state != State::Body || !outer.contains(c.name.as_str()) && !lines.iter().enumerate().any(|(v, list)| holds(c.spans.get(v), list))
    }).collect();
    all.into_iter().zip(keep).filter(|x| x.1).map(|x| x.0).collect()
}

/// Places in the files of today that still name a function that is gone. The index may be older than the files.
fn still_named(store: &Store, r: &Resolver<'_>, change: &Change) -> Res<(Vec<Value>, bool)> {
    let name = short(&change.name);
    let elsewhere = r.named(name)?.iter().any(|s| s.short() == name && !(s.file.path == change.path && s.name == change.name));
    let mut texts: HashMap<i64, Option<String>> = HashMap::new();
    let mut out = Vec::new();
    for site in r.sites_of_name(name)? {
        let file = r.file(site.file)?;
        if site.name != name || code::lang_of(&change.path).map(Lang::family) != Some(file.lang.family()) {
            continue;
        }
        let text = texts.entry(site.file).or_insert_with(|| store.scope.read(&file.path).ok().map(|x| x.0));
        let Some(text) = text else { continue };
        let holds = |line: &str| mentions::holds(line, name);
        let lines = code_lines(text, false);
        let near = usize::try_from(site.line).unwrap_or(0).saturating_sub(1);
        let at = Some(near).filter(|i| lines.get(*i).is_some_and(|l| holds(l))).or_else(|| lines.iter().position(|l| holds(l)));
        if let Some(at) = at {
            let place = obj! {"path" => file.path.as_str(), "line" => at + 1};
            if !out.contains(&place) {
                out.push(place);
            }
        }
    }
    // `import store from "./s"` names the function by the file
    if change.default {
        for (path, alias) in r.default_importers_of(&change.path)? {
            let line = store.scope.read(&path).ok().and_then(|x| code_lines(&x.0, false).iter().position(|l| mentions::holds(l, &alias)));
            let place = obj! {"path" => path.as_str(), "line" => line.unwrap_or(0) + 1};
            if line.is_some() && !out.contains(&place) {
                out.push(place);
            }
        }
    }
    Ok((out, elsewhere))
}

/// The users of the changed functions that are still there, asked for in one go: in generated code every type has the same
/// method names, and each name is called thousands of times.
struct Asked {
    at: HashMap<(String, String), usize>,
    symbols: Vec<Rc<Symbol>>,
    uses: Uses,
}

fn ask(r: &Resolver<'_>, changes: &[Change]) -> Res<Asked> {
    let (mut at, mut symbols) = (HashMap::new(), Vec::new());
    for c in changes.iter().filter(|c| matches!(c.state, State::Signature | State::Body)) {
        let key = (c.path.clone(), c.name.clone());
        if at.contains_key(&key) {
            continue;
        }
        let Some(file) = r.file_at(&c.path)? else { continue };
        if let Some(symbol) = r.of_file(file.id)?.iter().find(|s| s.name == c.name) {
            at.insert(key, symbols.len());
            symbols.push(symbol.clone());
        }
    }
    let uses = r.uses(&symbols)?;
    Ok(Asked { at, symbols, uses })
}

fn present(store: &Store, r: &Resolver<'_>, change: &Change, files: &BTreeSet<String>, words: &[mentions::Mention], asked: &mut Asked) -> Res<(Row, Vec<String>)> {
    let mut row = super::row(obj! {"name" => change.name.as_str(), "path" => change.path.as_str(), "line" => change.line, "state" => change.state.key()});
    if change.state == State::Removed {
        let (places, elsewhere) = still_named(store, r, change)?;
        row.insert("still_named".into(), Value::from(places.len()));
        row.insert("language".into(), Value::from(code::lang_of(&change.path).map_or("", Lang::title)));
        row.insert("name_exists_elsewhere".into(), Value::from(elsewhere));
        let named = |path: &str| places.iter().any(|p| p.get("path").and_then(Value::as_str) == Some(path));
        let left: Vec<mentions::Mention> = words.iter().filter(|m| !named(&m.path)).cloned().collect();
        if !left.is_empty() {
            row.insert("named_in".into(), mentions::present(&left, 6));
        }
        row.insert("list".into(), Value::from(places.into_iter().take(6).collect::<Vec<_>>()));
        return Ok((row, Vec::new()));
    }
    let Some(file) = r.file_at(&change.path)? else { return Ok((row, Vec::new())) };
    let mut users = Users::default();
    let (mut unclear, mut unclear_files) = (0, HashSet::new());
    let at = asked.at.get(&(change.path.clone(), change.name.clone())).copied();
    if let Some((at, symbol)) = at.and_then(|i| Some((i, asked.symbols.get(i)?.clone()))) {
        (unclear, unclear_files) = asked.uses.same_name_of.get_mut(at).map(std::mem::take).unwrap_or_default();
        let list = asked.uses.lists.get_mut(at).map(std::mem::take).unwrap_or_default();
        let inside: Vec<&Use> = list.iter().filter(|u| files.contains(&u.file.path)).collect();
        let place = |u: &&Use| obj! {"path" => u.file.path.as_str(), "line" => u.site.line};
        let within = obj! {"places" => inside.iter().map(|u| u.site.count).sum::<i64>(), "list" => inside.iter().take(LISTED).map(place).collect::<Vec<_>>()};
        row.insert("in_change".into(), within);
        users.add(list, |u| files.contains(&u.file.path));
        if let Some(note) = super::unseen(store, &symbol)? {
            row.insert("not_seen".into(), Value::from(note));
        }
        if change.state == State::Signature {
            let mut bound = r.contracts(&symbol, &change.was)?;
            bound.retain(|s| !files.contains(&s.file.path));
            super::contracts(&mut row, &bound);
        }
    }
    // what is neither followed nor counted: types in signatures, handlers in a table, templates
    let mut counted: HashSet<String> = files.clone().into_iter().collect();
    for id in &unclear_files {
        counted.insert(r.file(*id)?.path.clone());
    }
    let left: Vec<mentions::Mention> = words.iter().filter(|m| !users.files.contains_key(&m.path) && !counted.contains(&m.path)).cloned().collect();
    if !left.is_empty() {
        row.insert("named_in".into(), mentions::present(&left, 6));
    }
    let mut shown = users.present(&file.dir, 4);
    if let Some(shown) = shown.as_object_mut() {
        shown.insert("same_name".into(), Value::from(unclear));
        shown.insert("same_name_files".into(), Value::from(unclear_files.len()));
    }
    let tests = users.files.iter().filter(|f| f.1.test).map(|f| f.0.clone()).collect();
    row.insert("used_by".into(), shown);
    Ok((row, tests))
}

/// The commit that the working files are compared with. `a..b` and `a...b` are how people name the changes of a branch:
/// they are taken when they end at the files of now.
fn commit_of(store: &Store, base: &str) -> Res<String> {
    let bad = || KErr::q("--base takes a commit, branch or tag; the change always ends at the files of now, so a range may only end at HEAD");
    if base.starts_with('-') || base.contains([':', ' ', '\0']) {
        return Err(bad());
    }
    let one = |args: &[&str]| git(store, args).map(|b| String::from_utf8_lossy(&b).trim().to_owned());
    let (from, end, fork) = match (base.split_once("..."), base.split_once("..")) {
        (Some((a, b)), _) => (a, b, true),
        (_, Some((a, b))) => (a, b, false),
        _ => (base, "", false),
    };
    if !matches!(end, "" | "HEAD" | "@") || from.is_empty() {
        return Err(bad());
    }
    let commit = one(&["rev-parse", "--verify", "--quiet", &format!("{from}^{{commit}}")])?;
    let commit = if fork { one(&["merge-base", &commit, "HEAD"])? } else { commit };
    if commit.is_empty() || !commit.bytes().all(|b| b.is_ascii_hexdigit()) { Err(bad()) } else { Ok(commit) }
}

/// A file that differs from a commit.
#[derive(Debug, Clone, Copy)]
struct Differs {
    /// The commit holds it.
    held: bool,
    /// Git knows it: it is no new file that nobody added yet.
    tracked: bool,
}

/// The files that differ from a commit, without other repositories inside this one.
fn changed_files(store: &Store, commit: &str) -> Res<BTreeMap<String, Differs>> {
    let new = list(&git(store, &["ls-files", "--others", "--exclude-standard", "-z"])?);
    let mut out: BTreeMap<String, Differs> = new.into_iter().map(|p| (p, Differs { held: false, tracked: false })).collect();
    let words = list(&git(store, &["diff", "--no-ext-diff", "--no-renames", "--ignore-submodules=all", "--name-status", "--relative", "-z", commit, "--"])?);
    for [state, path] in words.as_chunks::<2>().0 {
        out.insert(path.clone(), Differs { held: state != "A" && state != "U", tracked: true });
    }
    // a file that became a folder is gone; another repository was never a file
    let folders: Vec<String> = out.iter().filter(|x| store.root.join(x.0).is_dir()).map(|x| x.0.clone()).collect();
    for path in folders {
        let was_file = git(store, &["cat-file", "-t", &format!("{commit}:./{path}")]).is_ok_and(|t| t.starts_with(b"blob"));
        if !was_file {
            out.remove(&path);
        }
    }
    Ok(out)
}

/// Both versions of every file, compared several at a time on threads with room for deeply nested code.
fn compare_all(files: &[(String, String, String)]) -> Res<Vec<Option<Vec<Change>>>> {
    let done: Mutex<Vec<(usize, Option<Vec<Change>>)>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some((i, (path, old, new))) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, files.get(i)?))) {
            let found = compare(path, old, new);
            if let Ok(mut list) = done.lock() {
                list.push((i, found));
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8).min(files.len());
    std::thread::scope(|scope| -> Res<()> {
        for _ in 0..threads {
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work)?;
        }
        Ok(())
    })?;
    let mut done = done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    done.sort_by_key(|x| x.0);
    Ok(done.into_iter().map(|x| x.1).collect())
}

/// Where the names of the changed symbols stand as a word, by the place of the change in the list.
fn words_left(store: &Store, changes: &[Change], files: &[&str]) -> Res<HashMap<usize, Vec<mentions::Mention>>> {
    let mut asked: BTreeMap<&str, (Lang, Vec<usize>)> = BTreeMap::new();
    for (i, c) in changes.iter().enumerate().filter(|x| x.1.state != State::New) {
        if let Some(lang) = code::lang_of(&c.path) {
            asked.entry(lang.key()).or_insert((lang, Vec::new())).1.push(i);
        }
    }
    let mut out = HashMap::new();
    for (lang, list) in asked.into_values() {
        let names: Vec<&str> = list.iter().filter_map(|i| changes.get(*i)).map(|c| short(&c.name)).collect();
        let mut distinct = names.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let found = mentions::find(store, lang, &distinct, &[], files)?;
        for (i, name) in list.into_iter().zip(names) {
            let at = distinct.binary_search(&name).ok().and_then(|k| found.get(k)).cloned();
            out.insert(i, at.unwrap_or_default());
        }
    }
    Ok(out)
}

/// The brief of a change: the working files against `base`.
pub fn brief(store: &Store, base: &str) -> Res<Row> {
    super::ready(store)?;
    let commit = commit_of(store, base)?;
    let all = changed_files(store, &commit)?;
    let total = all.len();
    let mut code_files: Vec<(String, Differs)> = all.into_iter().filter(|p| code::lang_of(&p.0).is_some()).collect();
    // a folder of a tool that nobody ignored must not push out the change itself
    code_files.sort_by_key(|(path, how)| (store.scope.category(path).is_none(), !how.tracked));
    let left = code_files.len().saturating_sub(MAX_FILES);
    code_files.truncate(MAX_FILES);
    let r = Resolver::new(store);
    let (mut versions, mut unread, mut old_index, mut broken) = (Vec::new(), Vec::new(), 0, Vec::new());
    let mut conflicts: Vec<String> = Vec::new();
    for (path, how) in code_files {
        let old = if how.held { git(store, &["show", "--no-textconv", &format!("{commit}:./{path}")]).ok() } else { Some(Vec::new()) };
        let new = match std::fs::read(store.root.join(&path)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && !store.root.join(&path).is_dir() => None,
            read => Some(read.unwrap_or_default()),
        };
        // the encodings that the index knows
        let (Some(old), Some(new)) = (old.and_then(|o| decode(&o)), new.and_then(|n| decode(&n))) else {
            broken.push(path);
            continue;
        };
        if store.scope.category(&path).is_none() {
            unread.push(path.clone());
        } else {
            let hash = store.row("SELECT hash FROM files WHERE path=?", params![path])?;
            let known = hash.map_or("BROKEN", |h| store.source_status(&path, s(&h, "hash")));
            let gone = !store.root.join(&path).is_file();
            old_index += usize::from(if gone { r.file_at(&path)?.is_some() } else { known != "CURRENT" });
        }
        let new = match first_side(&new) {
            Some(one) => {
                conflicts.push(path.clone());
                one
            }
            None => new,
        };
        versions.push((path, old, new));
    }
    let compared = compare_all(&versions)?;
    let code_files: Vec<String> = versions.into_iter().map(|v| v.0).collect();
    let mut not_read: Vec<&str> = code_files.iter().zip(&compared).filter(|x| x.1.is_none()).map(|x| x.0.as_str()).collect();
    not_read.extend(broken.iter().map(String::as_str));
    let changes: Vec<Change> = compared.iter().flatten().flatten().cloned().collect();
    let files: BTreeSet<String> = code_files.iter().cloned().collect();
    let words = words_left(store, &changes, &code_files.iter().map(String::as_str).collect::<Vec<_>>())?;
    let mut asked = ask(&r, &changes)?;
    let (mut rows, mut tests) = (Vec::new(), BTreeSet::new());
    // overloads and generated code: functions of one name in one file have the same users
    let mut known: HashMap<(&str, &str, State), (Row, Vec<String>)> = HashMap::new();
    for (i, change) in changes.iter().enumerate().filter(|c| c.1.state != State::New) {
        let key = (change.path.as_str(), change.name.as_str(), change.state);
        let (mut row, found) = match known.entry(key) {
            Entry::Occupied(e) => e.get().clone(),
            Entry::Vacant(e) => e.insert(present(store, &r, change, &files, words.get(&i).map_or(&[], Vec::as_slice), &mut asked)?).clone(),
        };
        row.insert("line".into(), Value::from(change.line));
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
    let known: HashSet<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    places.extend(code_files.iter().filter(|p| !known.contains(p.as_str())).map(|p| Place { path: p.clone(), lines: Vec::new() }));
    let mut names: Vec<String> = changes.iter().filter(|c| c.state != State::New).map(|c| c.name.clone()).collect();
    names.sort();
    names.dedup();
    let told = pages::about(store, &places, &names)?;
    let count = |state: State| changes.iter().filter(|c| c.state == state).count();
    let mut out = super::row(obj! {"base" => base, "files" => total, "code_files" => code_files.len() + broken.len() + left, "left_out" => left,
        "not_indexed" => unread, "not_read" => not_read, "merge_conflicts" => conflicts, "commit" => slice(&commit, 0, Some(10)), "count" => obj! {"removed" => count(State::Removed), "signature" => count(State::Signature),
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
        compare(path, old, new).unwrap().into_iter().map(|c| (c.name, c.state.key())).collect()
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

    /// Two `impl` blocks with a `fmt` each: the changed one is named, not the one that only moved.
    #[test]
    fn symbols_of_one_name_are_paired_by_their_text() {
        let show = |name: &str, text: &str| format!("impl Show for {name} {{\n    fn fmt(&self) -> u8 {{\n        {text}\n    }}\n}}\n");
        let old = format!("{}{}", show("A", "1"), show("A", "2"));
        let new = format!("{}{}", show("A", "2"), show("A", "3"));
        let found = compare("x.rs", &old, &new).unwrap();
        assert_eq!(found.iter().map(|c| (c.state.key(), c.line)).collect::<Vec<_>>(), [("body", 7)]);
    }

    #[test]
    fn packed_code_is_said_and_deep_code_is_read() {
        assert!(compare("a.js", "", &format!("var a={};", "f(1);".repeat(40_000))).is_none());
        let deep = format!("fn a() {{ {}0{} }}\n", "(".repeat(20_000), ")".repeat(20_000));
        let files = [("a.rs".to_owned(), String::new(), deep), ("b.rs".to_owned(), String::new(), "fn b() {}\n".to_owned())];
        let done = compare_all(&files).unwrap();
        assert_eq!((done.len(), done[1].as_ref().unwrap()[0].name.as_str()), (2, "b"));
    }
}
