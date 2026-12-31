//! `q kb brief`: what to know before (a file, folder or symbol) and after (`--diff`) a change of code: who uses it, which
//! tests reach it, and what the KB says about it. Every use carries how far it can be trusted, and places that share only
//! the name are counted, never hidden: no use found is not proof that there is none.

pub mod changed;
pub mod mentions;
pub mod pages;
pub mod text;

use crate::code::resolve::{File, Resolver, Symbol, Tier, Use};
use crate::code::{self, find};
use crate::codemap::Lang;
use crate::core::{KErr, LookupFailed, Res, Row, Store, int, s};
use crate::engine;
use crate::rx::{self, slashes};
use pages::Place;
use qlib::obj;
use qlib::pyjson::Value;
use qlib::text::strip;
use rusqlite::params;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Files, tests, pages and names that one list of the answer holds at most; the counts beside a list are always whole.
const LISTED: usize = 12;
const CANDIDATES: usize = 10;

/// What a brief is about.
pub enum Target {
    /// A symbol, with the declaration or overloads that belong to it.
    Symbol(Vec<Rc<Symbol>>),
    /// A file, and the symbols on the lines asked for.
    File(Rc<File>, Vec<Rc<Symbol>>),
    Folder(String),
}

fn row(v: Value) -> Row {
    match v {
        Value::Object(m) => m,
        _ => Row::new(),
    }
}

/// The users of one or more symbols, by file.
#[derive(Default)]
pub struct Users {
    files: BTreeMap<String, UserFile>,
    sure: i64,
    likely: i64,
    /// Rows of the places that are counted already: a call can stand for a class and for its constructor.
    seen: HashSet<i64>,
    same_name: HashMap<i64, (i64, i64)>,
}

#[derive(Default)]
struct UserFile {
    places: i64,
    line: i64,
    sure: bool,
    test: bool,
    dir: String,
    callers: BTreeSet<(i64, String)>,
}

impl Users {
    /// Add what was found, without the places that `skip` names.
    fn add(&mut self, uses: Vec<Use>, skip: impl Fn(&Use) -> bool) {
        for u in uses {
            if skip(&u) || u.site.id != 0 && !self.seen.insert(u.site.id) {
                continue;
            }
            let sure = u.tier == Tier::Sure;
            *(if sure { &mut self.sure } else { &mut self.likely }) += u.site.count;
            let test = u.test();
            let entry = self.files.entry(u.file.path.clone()).or_insert_with(|| UserFile { line: u.site.line, test: true, ..UserFile::default() });
            entry.places += u.site.count;
            entry.line = entry.line.min(u.site.line);
            entry.sure |= sure;
            entry.test &= test;
            entry.dir.clone_from(&u.file.dir);
            if let Some(c) = &u.caller {
                entry.callers.insert((u.site.line, c.name.clone()));
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The folders of the users that are not tests, without `home`.
    fn folders(&self, home: &str) -> BTreeSet<&str> {
        self.files.values().filter(|f| !f.test && f.dir != home).map(|f| f.dir.as_str()).collect()
    }

    fn present(&self, home: &str, top: usize) -> Value {
        let mut list: Vec<(&String, &UserFile)> = self.files.iter().filter(|f| !f.1.test).collect();
        // sure ones first, then those of other folders, then the most places
        list.sort_by_key(|(path, f)| (!f.sure, f.dir == home, -f.places, path.as_str()));
        let one = |(path, f): &(&String, &UserFile)| {
            let mut names: Vec<&str> = Vec::new();
            for (_, name) in &f.callers {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            names.truncate(4);
            obj! {"path" => path.as_str(), "line" => f.line, "places" => f.places, "tier" => if f.sure { "sure" } else { "likely" }, "in" => names}
        };
        let tests: Vec<&str> = self.files.iter().filter(|f| f.1.test).map(|f| f.0.as_str()).collect();
        obj! {"places" => self.sure + self.likely, "sure" => self.sure, "likely" => self.likely, "files" => list.len(),
            "other_folders" => self.folders(home).len(), "list" => list.iter().take(top).map(one).collect::<Vec<_>>(),
            "tests" => tests.iter().take(top).copied().collect::<Vec<_>>(), "test_files" => tests.len(),
            "same_name" => self.same_name.values().map(|x| x.1).sum::<i64>(),
            "same_name_files" => self.same_name.values().map(|x| x.0).collect::<HashSet<_>>().len()}
    }
}

/// Interfaces, traits, base classes and other types that ask for the same signature.
fn contracts(out: &mut Row, bound: &[Rc<Symbol>]) {
    if !bound.is_empty() {
        let one = |s: &Rc<Symbol>| obj! {"name" => s.name.as_str(), "path" => s.file.path.as_str(), "line" => s.line, "test" => s.file.test};
        out.insert("same_contract".into(), Value::from(bound.iter().take(LISTED).map(one).collect::<Vec<_>>()));
        out.insert("same_contract_count".into(), Value::from(bound.len()));
    }
}

/// One symbol for each function: a declaration stands for its definition only when there is no definition.
fn entities(symbols: &[Rc<Symbol>]) -> Vec<Vec<Rc<Symbol>>> {
    let mut out: Vec<Vec<Rc<Symbol>>> = Vec::new();
    let mut at: HashMap<(Lang, &str, &str), usize> = HashMap::new();
    for s in symbols {
        let (place, name) = s.entity();
        let i = *at.entry((s.file.lang, place, name)).or_insert(out.len());
        match out.get_mut(i) {
            Some(group) => group.push(s.clone()),
            None => out.push(vec![s.clone()]),
        }
    }
    for group in &mut out {
        group.sort_by_key(|s| (s.kind == "decl", s.kind == "impl", s.file.path.clone(), s.start));
    }
    out
}

/// `path`, `path:12`, `path:12-40`.
fn cut_lines(value: &str) -> (&str, Option<(i64, i64)>) {
    let Some((path, tail)) = value.rsplit_once(':') else { return (value, None) };
    let (a, b) = tail.split_once('-').unwrap_or((tail, tail));
    match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(a), Ok(b)) if a > 0 && b >= a => (path, Some((a, b))),
        _ => (value, None),
    }
}

fn failed(kind: &'static str, message: &str, name: &str, found: &[Rc<Symbol>]) -> KErr {
    let one = |s: &Rc<Symbol>| {
        obj! {"id" => s.uid.as_str(), "type" => s.kind.as_str(), "label" => s.name.as_str(), "path" => s.file.path.as_str(), "start" => s.start}
    };
    let candidates = found.iter().take(CANDIDATES).map(one).collect();
    KErr::Lookup(Box::new(LookupFailed { kind, message: message.to_owned(), name: name.to_owned(), candidates, total: found.len() }))
}

/// The file at a path as somebody would write it: from the root, absolute, or its unique end.
fn file_of(store: &Store, r: &Resolver<'_>, written: &str) -> Res<Option<Rc<File>>> {
    let root = slashes(&store.root.to_string_lossy());
    let path = written.strip_prefix(&root).map_or(written, |p| p.trim_start_matches('/'));
    let path = rx::normpath(path);
    if let Some(file) = r.file_at(&path)? {
        return Ok(Some(file));
    }
    if code::lang_of(&path).is_none() {
        return Ok(None);
    }
    let sql = "SELECT path FROM code_files WHERE path LIKE ? ESCAPE '\\' LIMIT 3";
    let like = crate::retrieval::like_pattern(&format!("/{path}"));
    let rows = store.rows(sql, params![like.trim_end_matches('%')])?;
    match rows.as_slice() {
        [only] => r.file_at(s(only, "path")),
        [] => Ok(None),
        many => {
            let names: Vec<&str> = many.iter().map(|r| s(r, "path")).collect();
            Err(failed("AMBIGUOUS", &format!("Several files end with this path, such as {}", names.join(", ")), written, &[]))
        }
    }
}

/// The innermost symbols on these lines.
fn on_lines(r: &Resolver<'_>, file: &File, (from, to): (i64, i64)) -> Res<Vec<Rc<Symbol>>> {
    let all: Vec<Rc<Symbol>> = r.of_file(file.id)?.iter().filter(|s| s.start <= to && s.end >= from).cloned().collect();
    let inner = |s: &Rc<Symbol>| !all.iter().any(|o| o.id != s.id && o.start >= s.start && o.end <= s.end && (o.start, o.end) != (s.start, s.end));
    Ok(all.iter().filter(|s| inner(s)).cloned().collect())
}

pub fn target(store: &Store, r: &Resolver<'_>, value: &str) -> Res<Target> {
    let written = slashes(strip(value));
    let (path, lines) = cut_lines(&written);
    if let Some(file) = file_of(store, r, path)? {
        let picked = lines.map(|l| on_lines(r, &file, l)).transpose()?.unwrap_or_default();
        return Ok(match entities(&picked).as_slice() {
            [one] => Target::Symbol(one.clone()),
            _ => Target::File(file, picked),
        });
    }
    let folder = rx::normpath(path.trim_end_matches('/'));
    let like = crate::retrieval::like_pattern(&format!("{folder}/"));
    let below = store.row("SELECT 1 AS x FROM code_files WHERE path LIKE ? ESCAPE '\\' LIMIT 1", params![like.trim_start_matches('%')])?;
    if path.contains('/') && below.is_some() {
        return Ok(Target::Folder(folder));
    }
    let mut found: Vec<Rc<Symbol>> = r.by_uid(&written)?.into_iter().collect();
    if found.is_empty() {
        found = find::by_name(r, written.trim_end_matches("()"))?;
        // the name as written wins over the same letters in another case, and code over its tests
        let last = rx::name(&written.replace("::", "/").replace('.', "/")).trim_end_matches("()").to_owned();
        for keep in [&|s: &Symbol| s.short() == last, &|s: &Symbol| !s.test, &|s: &Symbol| s.kind != "impl"] as [&dyn Fn(&Symbol) -> bool; 3] {
            if found.iter().any(|s| keep(s)) {
                found.retain(|s| keep(s));
            }
        }
    }
    let groups = entities(&found);
    match groups.as_slice() {
        [one] => Ok(Target::Symbol(one.clone())),
        [] if below.is_some() => Ok(Target::Folder(folder)),
        [] => {
            let page = store.row("SELECT 1 AS x FROM files WHERE path=? AND category='markdown'", params![path])?;
            let message = if page.is_some() { "This is a page, not code: use qkb impact" } else { "No code file, folder or symbol of this name; search first" };
            Err(failed("NOT_FOUND", message, value, &[]))
        }
        many => {
            let first: Vec<Rc<Symbol>> = many.iter().filter_map(|g| g.first().cloned()).collect();
            Err(failed("AMBIGUOUS", "Several symbols have this name; ask with path:line or the ID", value, &first))
        }
    }
}

/// A way to call this function without its name, which is not followed.
fn unseen(store: &Store, s: &Symbol) -> Res<Option<&'static str>> {
    let head = s.sig.split_once('(').map_or(s.sig.as_str(), |x| x.0);
    if s.file.lang == Lang::Kt && head.split_whitespace().any(|w| w == "operator") {
        return Ok(Some("a Kotlin operator is also called by a sign (a + b, x[i], x()): such uses are not followed"));
    }
    let property = ["get", "is", "set"].iter().filter_map(|p| s.short().strip_prefix(p)).any(|r| r.starts_with(|c: char| c.is_ascii_uppercase()));
    if s.file.lang == Lang::Java && property && store.row("SELECT 1 AS x FROM code_files WHERE lang=? LIMIT 1", params![Lang::Kt.key()])?.is_some() {
        return Ok(Some("Kotlin also uses it as a property (order.title for getTitle): such uses are not followed"));
    }
    Ok(None)
}

fn check(name: &str) -> String {
    format!("git grep -nwF -- {name}")
}

fn described(store: &Store, s: &Symbol) -> Res<Row> {
    let mut out = find::present(store, s)?;
    out.insert("start".into(), Value::from(s.start));
    out.insert("end".into(), Value::from(s.end));
    Ok(out)
}

/// What the code on these lines calls inside the project.
fn calls(r: &Resolver<'_>, symbols: &[Rc<Symbol>]) -> Res<Vec<String>> {
    let mut out: Vec<(i64, String)> = Vec::new();
    let mut sites = HashMap::new();
    for symbol in symbols {
        let of_file: &Vec<_> = match sites.entry(symbol.file.id) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(r.sites_in_file(symbol.file.id)?),
        };
        for site in of_file {
            if site.source != Some(symbol.id) {
                continue;
            }
            if let Some((Tier::Sure | Tier::Likely, hits)) = &*r.resolve(site, Some(symbol))?
                && let Some(hit) = hits.first().filter(|h| !h.same(symbol))
                && !out.iter().any(|o| o.1 == hit.name)
            {
                out.push((site.line, hit.name.clone()));
            }
        }
    }
    out.sort();
    Ok(out.into_iter().map(|o| o.1).collect())
}

/// The brief of one target.
pub fn brief(store: &Store, value: &str) -> Res<Row> {
    ready(store)?;
    let r = Resolver::new(store);
    let mut out = Row::new();
    let mut users = Users::default();
    let (home, places, names);
    match target(store, &r, value)? {
        Target::Symbol(group) => {
            let Some(first) = group.first() else { return Err(KErr::q("No symbol")) };
            out.insert("target".into(), Value::Object(described(store, first)?));
            let mut uses = r.uses(std::slice::from_ref(first))?;
            users.same_name = std::mem::take(&mut uses.same_name);
            users.add(uses.lists.pop().unwrap_or_default(), |_| false);
            // calls are followed; a type in a signature, a constant or a handler in a table is only seen as a word, and so is a
            // call that could not be followed: every file that holds the name is listed or counted
            let own: Vec<(&str, i64, i64)> = group.iter().map(|s| (s.file.path.as_str(), s.start, s.end)).collect();
            let mut list = mentions::find(store, first.file.lang, &[first.short()], &own, &[])?.pop().unwrap_or_default();
            let counted: HashSet<i64> = users.same_name.values().map(|x| x.0).collect();
            let counted = counted.into_iter().map(|id| r.file(id).map(|f| f.path.clone())).collect::<Res<HashSet<String>>>()?;
            list.retain(|m| !users.files.contains_key(&m.path) && !counted.contains(&m.path));
            out.insert("named_in".into(), mentions::present(&list, LISTED));
            let called = calls(&r, &group)?;
            out.insert("calls".into(), Value::from(called.iter().take(LISTED).map(String::as_str).collect::<Vec<_>>()));
            out.insert("check".into(), Value::from(check(first.short())));
            if let Some(note) = unseen(store, first)? {
                out.insert("not_seen".into(), Value::from(note));
            }
            contracts(&mut out, &r.contracts(first, &first.sig)?);
            home = first.file.dir.clone();
            places = group.iter().map(|s| Place { path: s.file.path.clone(), lines: vec![(s.start, s.end)] }).collect::<Vec<_>>();
            names = vec![first.name.clone()];
        }
        Target::File(file, picked) => {
            let symbols = if picked.is_empty() { r.of_file(file.id)?.to_vec() } else { picked.clone() };
            let state = store.source_status(&file.path, &hash_of(store, &file.path)?);
            out.insert("target".into(), obj! {"type" => "CODE_FILE", "label" => file.path.as_str(), "path" => file.path.as_str(), "source_status" => state, "test" => file.test});
            let inside = |u: &Use| u.site.file == file.id;
            let (list, quiet) = busiest(&r, &symbols, &mut users, inside)?;
            out.insert("symbols".into(), Value::from(list));
            out.insert("not_followed".into(), Value::from(quiet.0));
            out.insert("functions_not_followed".into(), Value::from(quiet.1));
            out.insert("symbol_count".into(), Value::from(symbols.len()));
            home = file.dir.clone();
            places = vec![Place { path: file.path.clone(), lines: picked.iter().map(|s| (s.start, s.end)).collect() }];
            names = picked.iter().map(|s| s.name.clone()).collect();
        }
        Target::Folder(folder) => {
            let (row, list) = folder_brief(store, &r, &folder, &mut users)?;
            out = row;
            home = folder;
            places = list;
            names = Vec::new();
        }
    }
    out.insert("used_by".into(), users.present(&home, LISTED));
    let told = pages::about(store, &places, &names)?;
    finish(store, &mut out, &told)?;
    Ok(out)
}

/// The pages, the freshness of the index and the next commands.
fn finish(store: &Store, out: &mut Row, told: &pages::Told) -> Res<()> {
    out.insert("pages".into(), Value::from(told.list.iter().take(LISTED).cloned().map(Value::Object).collect::<Vec<_>>()));
    out.insert("page_count".into(), Value::from(told.list.len()));
    out.insert("kb_pages".into(), Value::from(told.pages));
    let stale = out.get("target").is_some_and(|t| t.get("source_status").and_then(Value::as_str) != Some("CURRENT"));
    let mut next = Vec::new();
    if stale || on_disk_newer(store, out) {
        out.insert("stale".into(), Value::Bool(true));
        next.push("qkb update".to_owned());
    }
    let drift = engine::drift(store)?;
    let (files, folders) = (drift.changed.len() + drift.deleted.len(), drift.folders.len());
    if files + folders > 0 {
        out.insert("changed_since".into(), obj! {"files" => files, "folders" => folders});
    }
    if let Some(id) = told.list.first().map(|p| s(p, "id")).filter(|id| !id.is_empty()) {
        next.push(format!("qkb read {id}"));
    }
    out.insert("next".into(), Value::from(next));
    Ok(())
}

/// Has a file that the answer names changed since the update?
fn on_disk_newer(store: &Store, out: &Row) -> bool {
    let list = out.get("used_by").and_then(|u| u.get("list")).and_then(Value::as_array);
    let paths = list.into_iter().flatten().filter_map(|u| u.get("path").and_then(Value::as_str));
    paths.into_iter().any(|p| hash_of(store, p).is_ok_and(|h| store.source_status(p, &h) != "CURRENT"))
}

fn hash_of(store: &Store, path: &str) -> Res<String> {
    Ok(store.row("SELECT hash FROM files WHERE path=?", params![path])?.map(|r| crate::core::owned(&r, "hash")).unwrap_or_default())
}

fn ready(store: &Store) -> Res<()> {
    if !code::wanted(store) {
        return Err(KErr::q("Code is not indexed here: skip_code_index is on in .qkb/config.json"));
    }
    if !code::ready(store)? {
        return Err(KErr::q("The index holds no code symbols yet; run: qkb update"));
    }
    Ok(())
}

/// Adds the users of every symbol to `users`; returns the symbols with the most user files, and how many types and
/// constants, and how many functions, have none at all: they may be used where no call shows it.
fn busiest(r: &Resolver<'_>, symbols: &[Rc<Symbol>], users: &mut Users, skip: impl Fn(&Use) -> bool) -> Res<(Vec<Value>, (usize, usize))> {
    let targets: Vec<Rc<Symbol>> = entities(symbols).iter().filter_map(|g| g.first()).filter(|s| s.kind != "impl").cloned().collect();
    let found = r.uses(&targets)?;
    users.same_name.extend(found.same_name);
    let (mut list, mut quiet): (Vec<(usize, Value)>, (usize, usize)) = (Vec::new(), (0, 0));
    for ((first, uses), unclear) in targets.iter().zip(found.lists).zip(found.same_name_of) {
        let none = uses.is_empty() && unclear.0 == 0 && !first.test && !first.file.test;
        let files: HashSet<i64> = uses.iter().filter(|u| !skip(u)).map(|u| u.site.file).collect();
        users.add(uses, &skip);
        if !files.is_empty() {
            list.push((files.len(), obj! {"name" => first.name.as_str(), "path" => first.file.path.as_str(), "line" => first.line, "files" => files.len()}));
        } else if !first.callable() && first.container().is_empty() {
            quiet.0 += 1;
        } else if none && first.callable() {
            quiet.1 += 1;
        }
    }
    list.sort_by_key(|x| std::cmp::Reverse(x.0));
    Ok((list.into_iter().take(LISTED).map(|x| x.1).collect(), quiet))
}

/// The files below a folder that hold code.
pub fn files_below(store: &Store, folder: &str) -> Res<Vec<i64>> {
    let like = crate::retrieval::like_pattern(&format!("{folder}/"));
    let rows = store.rows("SELECT id FROM code_files WHERE path LIKE ? ESCAPE '\\' ORDER BY path", params![like.trim_start_matches('%')])?;
    Ok(rows.iter().filter_map(|r| int(r, "id")).collect())
}

/// Who uses a folder from outside, by folder, and which folders it uses: the "Dependencies" of a module page.
fn folder_brief(store: &Store, r: &Resolver<'_>, folder: &str, users: &mut Users) -> Res<(Row, Vec<Place>)> {
    let ids = files_below(store, folder)?;
    let own: HashSet<i64> = ids.iter().copied().collect();
    let inside = |u: &Use| own.contains(&u.site.file);
    let mut symbols = Vec::new();
    let mut places: Vec<Place> = Vec::new();
    let mut uses: BTreeMap<String, (i64, BTreeSet<String>)> = BTreeMap::new();
    for id in &ids {
        places.push(Place { path: r.file(*id)?.path.clone(), lines: Vec::new() });
        symbols.extend(r.of_file(*id)?.iter().cloned());
        for site in r.sites_in_file(*id)? {
            let caller = site.source.map(|s| r.around(s)).transpose()?.flatten();
            if let Some((Tier::Sure | Tier::Likely, hits)) = &*r.resolve(&site, caller.as_deref())?
                && let Some(hit) = hits.first().filter(|h| !own.contains(&h.file.id))
            {
                let entry = uses.entry(hit.file.dir.clone()).or_default();
                entry.0 += site.count;
                entry.1.insert(hit.name.clone());
            }
        }
    }
    let (list, quiet) = busiest(r, &symbols, users, inside)?;
    let mut by_folder: BTreeMap<&str, (i64, BTreeSet<&str>)> = BTreeMap::new();
    for f in users.files.values().filter(|f| !f.test) {
        let entry = by_folder.entry(&f.dir).or_default();
        entry.0 += f.places;
        entry.1.extend(f.callers.iter().map(|c| c.1.as_str()));
    }
    let shown = |dir: &str, n: i64, names: Vec<&str>| obj! {"folder" => dir, "places" => n, "names" => names};
    let mut called_by: Vec<(i64, Value)> =
        by_folder.into_iter().map(|(d, (n, names))| (n, shown(d, n, names.into_iter().take(3).collect()))).collect();
    let mut calls: Vec<(i64, Value)> =
        uses.iter().map(|(d, (n, names))| (*n, shown(d, *n, names.iter().take(3).map(String::as_str).collect()))).collect();
    called_by.sort_by_key(|x| -x.0);
    calls.sort_by_key(|x| -x.0);
    let cut = |list: Vec<(i64, Value)>| Value::from(list.into_iter().take(LISTED).map(|x| x.1).collect::<Vec<_>>());
    let state = if store.root.join(folder).is_dir() { "CURRENT" } else { "BROKEN" };
    let mut out = row(obj! {"target" => obj! {"type" => "FOLDER", "label" => folder, "path" => folder, "source_status" => state, "files" => ids.len()},
        "symbols" => list, "symbol_count" => symbols.len(), "not_followed" => quiet.0, "functions_not_followed" => quiet.1});
    out.insert("called_by_folders".into(), cut(called_by));
    out.insert("calls_folders".into(), cut(calls));
    Ok((out, places))
}
