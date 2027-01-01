//! Which function a call site means, worked out from names, imports and folders. No types are known, so every answer
//! carries how far it can be trusted, and the places that share only the name are counted, never hidden.

mod names;
mod oo;

use crate::codemap::Lang;
use crate::codemap::calls::{Form, Import, is_callable, short};
use crate::core::{Res, Store, texts};
use crate::rx;
use names::{Crates, Defaults, JsNames};
pub use names::is_default_mark;
use qlib::pyjson;
use rusqlite::params;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How far a link between a call and a function can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Right in at least 95 of 100 measured cases.
    Sure,
    /// The only fitting function, but nothing on the page proves it.
    Likely,
    /// Shares the name.
    Name,
}

impl Tier {
    pub fn key(self) -> &'static str {
        match self {
            Tier::Sure => "sure",
            Tier::Likely => "likely",
            Tier::Name => "name_only",
        }
    }
}

/// Languages whose `Sure` was measured against a compiler-grade index; the others answer `Likely` at best.
fn measured(lang: Lang) -> bool {
    matches!(lang, Lang::Java | Lang::Php | Lang::Rust | Lang::Js | Lang::Go | Lang::Py)
}

/// Names that every library has: a method of this name on an unknown value says little.
const COMMON: [&str; 74] = [
    "new", "len", "get", "push", "iter", "map", "insert", "clone", "next", "from", "into", "parse", "read", "write", "contains",
    "find", "split", "trim", "join", "is_empty", "take", "last", "first", "count", "min", "max", "eq", "cmp", "fmt", "default",
    "remove", "extend", "start", "end", "name", "path", "as_str", "to_owned", "run", "line", "text", "open", "close", "add",
    "replace", "sort", "filter", "any", "all", "keys", "values", "entry", "lines", "chars", "bytes", "append", "update", "pop",
    "set", "items", "index", "copy", "format", "encode", "decode", "execute", "send", "clear", "reset", "delete", "string", "error",
    "size", "stop",
];

/// Types of the Rust library: `Vec::new` is no function of the project.
const RUST_TYPES: [&str; 40] = [
    "String", "Vec", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque", "BinaryHeap", "Option", "Result", "Box", "Rc", "Arc", "Cell",
    "RefCell", "Mutex", "RwLock", "OnceLock", "OnceCell", "Path", "PathBuf", "Duration", "Instant", "SystemTime", "Command", "File", "Ordering",
    "Default", "Iterator", "str", "char", "u8", "u32", "u64", "usize", "i64", "f64", "std", "core", "alloc",
];

/// Modules of the Python library whose names projects use for their own files as well.
const PYTHON_LIBRARY: [&str; 62] = [
    "abc", "argparse", "array", "ast", "asyncio", "base64", "bisect", "calendar", "cmd", "code", "codecs", "collections", "concurrent", "contextlib",
    "copy", "csv", "ctypes", "dataclasses", "datetime", "decimal", "email", "enum", "functools", "glob", "hashlib", "heapq", "html", "http", "importlib",
    "inspect", "io", "itertools", "json", "logging", "math", "multiprocessing", "operator", "os", "pathlib", "pickle", "platform", "profile", "queue",
    "random", "re", "secrets", "select", "shutil", "signal", "site", "socket", "statistics", "string", "struct", "subprocess", "sys", "tempfile", "time",
    "token", "types", "typing", "uuid",
];

/// Shortest name of a value that tells its type: `db` and `ctx` have the letters of many types.
const NAMED_AFTER_TYPE: usize = 5;
/// From this many places on, the functions around them are read in one go.
const MANY: usize = 50;

/// Classes above a class that are looked at.
const MAX_BASES: usize = 6;

/// A symbol of the code tables.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub id: i64,
    pub uid: String,
    pub file: Rc<File>,
    pub name: String,
    pub kind: String,
    pub line: i64,
    pub start: i64,
    pub end: i64,
    pub sig: String,
    pub doc: String,
    pub body: String,
    pub test: bool,
    /// Where the container ends in `name`, and where the last part begins: asked for very often.
    parts: (usize, usize),
}

/// The end of the container and the start of the last part of a name.
fn parts_of(name: &str) -> (usize, usize) {
    let cut = name.len() - short(name).len();
    (name.get(..cut).unwrap_or("").trim_end_matches([':', '.']).len(), cut)
}

impl Symbol {
    pub fn short(&self) -> &str {
        self.name.get(self.parts.1..).unwrap_or("")
    }

    /// The type or module it belongs to; empty at the top of a file.
    pub fn container(&self) -> &str {
        self.name.get(..self.parts.0).unwrap_or("")
    }

    pub fn callable(&self) -> bool {
        is_callable(&self.kind)
    }

    pub fn is_type(&self) -> bool {
        matches!(self.kind.as_str(), "class" | "struct" | "record" | "enum" | "union" | "interface" | "trait")
    }

    /// Can it be named without a value or type in front?
    fn free(&self) -> bool {
        match self.kind.as_str() {
            "method" | "ctor" | "dtor" | "property" | "impl" => false,
            "decl" => self.container().is_empty() || self.file.lang == Lang::Cpp,
            _ => true,
        }
    }

    /// Declaration and definition, overloads and parts of one function count as one.
    pub fn entity(&self) -> (&str, &str) {
        match self.file.lang {
            Lang::Cpp | Lang::Cs => ("", &self.name),
            Lang::Go => (&self.file.dir, &self.name),
            Lang::Java | Lang::Kt | Lang::Php => (&self.file.package, &self.name),
            _ => (&self.file.path, &self.name),
        }
    }

    pub fn same(&self, other: &Symbol) -> bool {
        self.id == other.id || self.file.lang.family() == other.file.lang.family() && self.entity() == other.entity()
    }
}

/// A code file and what it imports.
#[derive(Debug)]
pub struct File {
    pub id: i64,
    pub path: String,
    pub dir: String,
    pub lang: Lang,
    pub test: bool,
    pub partial: bool,
    pub imports: Vec<Import>,
    /// The path as its language names it: `[crate, module, …]`, or the folders and the name without its ending.
    pub module: Vec<String>,
    /// How many parts of `module` are `crate::` of a Rust file: two in `tests/engine/` and three in `src/bin/tool/`, programs of their own.
    own: usize,
    /// `a.b` of `package a.b;` or `namespace a\\b;`; empty for the languages that have none.
    pub package: String,
}

impl File {
    fn new(id: i64, path: String, lang: Lang, test: bool, partial: bool, imports: &str, roots: &Roots) -> File {
        let list = pyjson::loads(imports).unwrap_or_default();
        let part = |v: &[&str], i: usize| v.get(i).copied().unwrap_or("").to_owned();
        let imports: Vec<Import> = list.as_array().into_iter().flatten().map(|v| {
            let v = texts(v);
            Import { alias: part(&v, 0), module: part(&v, 1), name: part(&v, 2) }
        }).collect();
        let own = |i: &&Import| matches!(lang, Lang::Java | Lang::Kt | Lang::Php) && i.alias.is_empty() && i.name.is_empty();
        let package = imports.iter().find(own).map(|i| i.module.clone()).unwrap_or_default();
        let (module, own) = if lang == Lang::Rust { roots.module(&path) } else { (module_of(&path, lang), 1) };
        File { module, own, dir: rx::parent(&path), imports, package, id, path, lang, test, partial }
    }

    fn glob(&self) -> bool {
        self.imports.iter().any(|i| i.name == "*")
    }
}

/// Folders of a crate whose files it calls by their place below them.
const AREAS: [&str; 4] = ["src", "tests", "examples", "benches"];

/// Where the crates of the project begin.
#[derive(Debug, Default)]
struct Roots {
    /// Folders with a `Cargo.toml` that names a package, `.` for the project itself.
    packages: HashSet<String>,
    /// `tests/engine` or `src/bin/tool` with a `main.rs`: one program, and `crate::` in it means this folder.
    programs: HashSet<String>,
}

impl Roots {
    /// The folder of the crate of a file, and whether a manifest says so. Without one, the folder above the last `src`, or
    /// above `tests`: `src/map/tests/x.rs` is a module of the crate around `src`.
    fn crate_of(&self, path: &str) -> (Option<String>, bool) {
        let mut dir = rx::parent(path);
        loop {
            if self.packages.contains(&dir) {
                return (Some(dir), true);
            }
            let above = rx::parent(&dir);
            if above == dir {
                break;
            }
            dir = above;
        }
        let folders: Vec<&str> = path.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev().collect();
        let root = folders.iter().rposition(|p| *p == "src").or_else(|| folders.iter().rposition(|p| AREAS.contains(p)));
        (root.map(|r| folders.get(..r).unwrap_or_default().join("/")).map(|d| if d.is_empty() { ".".to_owned() } else { d }), false)
    }

    /// `[crate, module, …]` of a Rust file, and how many of them are `crate::` in it.
    fn module(&self, path: &str) -> (Vec<String>, usize) {
        let root = self.crate_of(path).0;
        let dir = root.as_deref().filter(|d| *d != ".");
        let below = dir.and_then(|d| path.strip_prefix(d)).unwrap_or(path);
        let plain = below.strip_suffix(rx::suffix(below)).unwrap_or(below);
        let parts: Vec<&str> = plain.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        // `<crate>/src/a/b.rs`, `<crate>/tests/x.rs`
        let area = parts.first().filter(|a| root.is_some() && parts.len() > 1 && AREAS.contains(*a));
        let mut out = vec![dir.map_or("crate", rx::basename).replace('-', "_")];
        out.extend(parts.iter().skip(usize::from(area.is_some())).map(|p| (*p).to_owned()));
        let deep = match area {
            Some(&"src") if parts.get(1) == Some(&"bin") => 3,
            Some(&"src") | None => 1,
            Some(_) => 2,
        };
        let program = parts.get(..deep).filter(|p| deep > 1 && parts.len() > deep && !p.is_empty()).map(|p| rx::join(dir.unwrap_or("."), &p.join("/")));
        let own = if program.is_some_and(|p| self.programs.contains(&p)) { deep } else { 1 };
        if out.len() > 1 && matches!(out.last().map(String::as_str), Some("mod" | "lib" | "main")) {
            out.pop();
        }
        (out, own)
    }
}

fn module_of(path: &str, lang: Lang) -> Vec<String> {
    let plain = path.strip_suffix(rx::suffix(path)).unwrap_or(path);
    let mut parts: Vec<String> = plain.split('/').filter(|p| !p.is_empty() && *p != ".").map(str::to_owned).collect();
    let last = parts.last().map_or("", String::as_str);
    match lang {
        Lang::Py if last == "__init__" => {
            parts.pop();
        }
        Lang::Js if last == "index" => {
            parts.pop();
        }
        _ => {}
    }
    parts
}

/// A row of `code_calls`.
#[derive(Debug, Clone)]
pub struct Site {
    /// Its row; 0 for an import.
    pub id: i64,
    pub file: i64,
    pub source: Option<i64>,
    pub name: String,
    pub qual: String,
    pub form: Form,
    pub line: i64,
    pub count: i64,
}

/// Does an import lead to the file of a symbol?
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    No,
    /// Below the module: it may be handed on from there.
    Below,
    Exact,
}

/// Pairs of crates: (user, used).
type Links = HashSet<(String, String)>;

pub struct Resolver<'a> {
    store: &'a Store,
    files: RefCell<HashMap<i64, Rc<File>>>,
    named: RefCell<HashMap<String, Rc<Vec<Rc<Symbol>>>>>,
    crates: RefCell<Option<Rc<Crates>>>,
    roots: RefCell<Option<Rc<Roots>>>,
    js: RefCell<Option<Rc<JsNames>>>,
    defaults: RefCell<Option<Rc<Defaults>>>,
    packages: RefCell<Option<Rc<HashSet<String>>>>,
    ids: RefCell<HashMap<i64, Option<Rc<Symbol>>>>,
    links: RefCell<Option<Rc<Links>>>,
    meant: RefCell<HashMap<Lang, HashMap<String, Rc<Meant>>>>,
    known: RefCell<HashMap<(i64, Form, String), Rc<Found>>>,
    folders: RefCell<HashMap<String, List>>,
    content: RefCell<HashMap<i64, List>>,
    modules: RefCell<Option<Rc<Vec<GoModule>>>>,
    /// PHP classes by the last part of the name of the class that they extend.
    below: RefCell<Option<Rc<Below>>>,
}

type Below = HashMap<String, Vec<Rc<Symbol>>>;

/// A `go.mod`: the path that its packages begin with, and its folder.
#[derive(Debug, PartialEq, Eq)]
struct GoModule {
    path: String,
    dir: String,
}

/// The module path of a `go.mod`.
fn module_line(text: &str) -> Option<&str> {
    text.lines().find_map(|l| l.trim().strip_prefix("module ")).and_then(|m| m.split_whitespace().next()).map(|m| m.trim_matches('"'))
}

const SYMBOL: &str = "SELECT id,uid,file,name,kind,line,start,end,sig,doc,body,test FROM code_symbols";
/// Without comment and hash: thousands of functions around a call are read, and only their names matter.
const AROUND: &str = "SELECT id,uid,file,name,kind,line,start,end,sig,'' AS doc,'' AS body,test FROM code_symbols";
const SITE: &str = "SELECT rowid,file,source,name,qual,form,line,n FROM code_calls";

impl<'a> Resolver<'a> {
    pub fn new(store: &'a Store) -> Resolver<'a> {
        Resolver { store, files: RefCell::default(), named: RefCell::default(), crates: RefCell::default(), roots: RefCell::default(), js: RefCell::default(), defaults: RefCell::default(), packages: RefCell::default(), ids: RefCell::default(), links: RefCell::default(), meant: RefCell::default(), known: RefCell::default(), folders: RefCell::default(), content: RefCell::default(), modules: RefCell::default(), below: RefCell::default() }
    }

    pub fn file(&self, id: i64) -> Res<Rc<File>> {
        if let Some(f) = self.files.borrow().get(&id) {
            return Ok(f.clone());
        }
        let roots = self.roots()?;
        let mut stmt = self.store.db.prepare_cached("SELECT path,lang,test,partial,imports FROM code_files WHERE id=?")?;
        let file = stmt.query_row(params![id], |r| {
            let lang: String = r.get(1)?;
            let imports: String = r.get(4)?;
            Ok(File::new(id, r.get(0)?, Lang::of_key(&lang).unwrap_or(Lang::Cpp), r.get(2)?, r.get(3)?, &imports, &roots))
        })?;
        let file = Rc::new(file);
        self.files.borrow_mut().insert(id, file.clone());
        Ok(file)
    }

    pub fn file_at(&self, path: &str) -> Res<Option<Rc<File>>> {
        let mut stmt = self.store.db.prepare_cached("SELECT id FROM code_files WHERE path=?")?;
        let id = stmt.query_map(params![path], |r| r.get::<_, i64>(0))?.next().transpose()?;
        id.map(|id| self.file(id)).transpose()
    }

    fn symbols(&self, tail: &str, value: &dyn rusqlite::ToSql) -> Res<Vec<Rc<Symbol>>> {
        self.select(&format!("{SYMBOL} {tail}"), value)
    }

    fn select(&self, sql: &str, value: &dyn rusqlite::ToSql) -> Res<Vec<Rc<Symbol>>> {
        let mut stmt = self.store.db.prepare_cached(sql)?;
        let mut rows = stmt.query([value])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let name: String = r.get(3)?;
            out.push(Rc::new(Symbol {
                id: r.get(0)?,
                uid: r.get(1)?,
                file: self.file(r.get(2)?)?,
                parts: parts_of(&name),
                name,
                kind: r.get(4)?,
                line: r.get(5)?,
                start: r.get(6)?,
                end: r.get(7)?,
                sig: r.get(8)?,
                doc: r.get(9)?,
                body: r.get(10)?,
                test: r.get(11)?,
            }));
        }
        Ok(out)
    }

    pub fn of_file(&self, id: i64) -> Res<List> {
        if let Some(list) = self.content.borrow().get(&id) {
            return Ok(list.clone());
        }
        let list = Rc::new(self.symbols("WHERE file=? ORDER BY start,id", &id)?);
        self.content.borrow_mut().insert(id, list.clone());
        Ok(list)
    }

    /// The Go modules of the project, the deepest folder first.
    fn go_modules(&self) -> Res<Rc<Vec<GoModule>>> {
        if let Some(m) = &*self.modules.borrow() {
            return Ok(m.clone());
        }
        let dirs = self.dirs_above(Lang::Go)?;
        let read = |dir: &String| {
            let text = std::fs::read_to_string(self.store.root.join(dir).join("go.mod")).ok()?;
            Some(GoModule { path: module_line(&text)?.to_owned(), dir: if dir == "." { String::new() } else { dir.clone() } })
        };
        let mut list: Vec<GoModule> = dirs.iter().filter_map(read).collect();
        list.sort_by_key(|m| (std::cmp::Reverse(m.dir.len()), m.dir.clone()));
        let list = Rc::new(list);
        *self.modules.borrow_mut() = Some(list.clone());
        Ok(list)
    }

    fn paths(&self, lang: Lang) -> Res<Vec<String>> {
        let mut stmt = self.store.db.prepare_cached("SELECT path FROM code_files WHERE lang=?")?;
        Ok(stmt.query_map(params![lang.key()], |r| r.get::<_, String>(0))?.collect::<Result<_, _>>()?)
    }

    /// Every folder above a file of the language: a manifest can stand there.
    fn dirs_above(&self, lang: Lang) -> Res<HashSet<String>> {
        let mut dirs: HashSet<String> = HashSet::new();
        for path in self.paths(lang)? {
            let mut dir = rx::parent(&path);
            while dirs.insert(dir.clone()) && !dir.is_empty() {
                dir = rx::parent(&dir);
            }
        }
        Ok(dirs)
    }

    /// The symbols of the files that stand directly in a folder.
    pub fn in_folder(&self, dir: &str) -> Res<Rc<Vec<Rc<Symbol>>>> {
        if let Some(list) = self.folders.borrow().get(dir) {
            return Ok(list.clone());
        }
        let below = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let sql = "SELECT id FROM code_files WHERE substr(path,1,length(?1))=?1 AND instr(substr(path,length(?1)+1),'/')=0 ORDER BY path";
        let mut stmt = self.store.db.prepare_cached(sql)?;
        let ids = stmt.query_map(params![below], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
        let mut all = Vec::new();
        for id in ids {
            all.extend(self.of_file(id)?.iter().cloned());
        }
        let list = Rc::new(all);
        self.folders.borrow_mut().insert(dir.to_owned(), list.clone());
        Ok(list)
    }

    pub fn by_id(&self, id: i64) -> Res<Option<Rc<Symbol>>> {
        Ok(self.symbols("WHERE id=?", &id)?.pop())
    }

    /// The symbol around a call, without its comment and hash.
    pub fn around(&self, id: i64) -> Res<Option<Rc<Symbol>>> {
        if let Some(known) = self.ids.borrow().get(&id) {
            return Ok(known.clone());
        }
        let found = self.select(&format!("{AROUND} WHERE id=?"), &id)?.pop();
        self.ids.borrow_mut().insert(id, found.clone());
        Ok(found)
    }

    pub fn by_uid(&self, uid: &str) -> Res<Option<Rc<Symbol>>> {
        Ok(self.symbols("WHERE uid=? ORDER BY id DESC", &uid)?.pop())
    }

    /// Every symbol with this last name, without regard to case.
    pub fn named(&self, name: &str) -> Res<Rc<Vec<Rc<Symbol>>>> {
        if let Some(list) = self.named.borrow().get(name) {
            return Ok(list.clone());
        }
        let list = Rc::new(self.symbols("WHERE short=? ORDER BY id", &name)?);
        self.named.borrow_mut().insert(name.to_owned(), list.clone());
        Ok(list)
    }

    fn sites(&self, tail: &str, value: &dyn rusqlite::ToSql) -> Res<Vec<Site>> {
        let mut stmt = self.store.db.prepare_cached(&format!("{SITE} {tail}"))?;
        let rows = stmt.query_map([value], |r| {
            let form: String = r.get(5)?;
            Ok(Site {
                id: r.get(0)?,
                file: r.get(1)?,
                source: r.get(2)?,
                name: r.get(3)?,
                qual: r.get(4)?,
                form: Form::of_key(&form),
                line: r.get(6)?,
                count: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn sites_of_name(&self, name: &str) -> Res<Vec<Site>> {
        self.sites("WHERE name=?", &name)
    }

    pub fn sites_in_file(&self, id: i64) -> Res<Vec<Site>> {
        self.sites("WHERE file=? ORDER BY line", &id)
    }

    /// Which crate names which other one: (user, used).
    fn crate_links(&self) -> Res<Rc<Links>> {
        if let Some(l) = &*self.links.borrow() {
            return Ok(l.clone());
        }
        let crates = self.crates()?;
        let mut set = HashSet::new();
        let mut stmt = self.store.db.prepare_cached("SELECT id FROM code_files WHERE lang='rs'")?;
        for id in stmt.query_map([], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()? {
            let file = self.file(id)?;
            let named = file.imports.iter().map(|i| if i.module.is_empty() { &i.name } else { &i.module });
            for used in named.filter_map(|m| m.split("::").next()).filter_map(|m| crates.names.get(m)) {
                set.extend(file.module.first().map(|own| (own.clone(), used.clone())));
            }
        }
        // a path written out in a call: `qlib::text::strip(x)`
        let mut stmt = self.store.db.prepare_cached("SELECT DISTINCT c.file, c.qual FROM code_calls c JOIN code_files f ON f.id=c.file WHERE f.lang='rs' AND c.form IN ('p','w') AND instr(c.qual,'::')>0")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, qual) = row?;
            if let Some(used) = qual.split("::").next().and_then(|m| crates.names.get(m)) {
                set.extend(self.file(id)?.module.first().map(|own| (own.clone(), used.clone())));
            }
        }
        let set = Rc::new(set);
        *self.links.borrow_mut() = Some(set.clone());
        Ok(set)
    }

    /// Folders with an `__init__.py`: an absolute import never starts inside one.
    fn packages(&self) -> Res<Rc<HashSet<String>>> {
        if let Some(p) = &*self.packages.borrow() {
            return Ok(p.clone());
        }
        let mut stmt = self.store.db.prepare_cached("SELECT path FROM code_files WHERE lang='py' AND path LIKE '%\\_\\_init\\_\\_.py' ESCAPE '\\'")?;
        let paths = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        let set = Rc::new(paths.iter().map(|p| rx::parent(p)).collect::<HashSet<_>>());
        *self.packages.borrow_mut() = Some(set.clone());
        Ok(set)
    }

    /// What a call of `name` in this language can lead to.
    fn meant(&self, name: &str, lang: Lang) -> Res<Rc<Meant>> {
        if let Some(list) = self.meant.borrow().get(&lang).and_then(|m| m.get(name)) {
            return Ok(list.clone());
        }
        let same_name = |a: &str| if lang == Lang::Ps1 { a.eq_ignore_ascii_case(name) } else { a == name };
        let fits = |s: &&Rc<Symbol>| s.file.lang.family() == lang.family() && same_name(s.short()) && (s.callable() || s.is_type() || matches!(s.kind.as_str(), "const" | "type" | "var"));
        let list = Rc::new(Meant::new(self.named(name)?.iter().filter(fits).cloned().collect(), lang));
        self.meant.borrow_mut().entry(lang).or_default().insert(name.to_owned(), list.clone());
        Ok(list)
    }

    /// The functions that a call can mean, best knowledge first. `None`: it certainly leads out of the project, or to a
    /// value of its own function.
    pub fn resolve(&self, site: &Site, caller: Option<&Symbol>) -> Res<Rc<Found>> {
        let from = self.file(site.file)?;
        if let Some(found) = self.default_import(site, &from)? {
            return Ok(Rc::new(found));
        }
        let meant = self.meant(&site.name, from.lang)?;
        if meant.list.is_empty() {
            return Ok(Rc::new(None));
        }
        let ask = Ask { r: self, site, from: &from, caller, list: &meant.list, meant: Some(&meant) };
        // the same words in the same type of the same file mean the same: `w.Close()` stands in a file many times
        let around = match site.form {
            Form::Member | Form::MemberValue | Form::Path | Form::PathValue => (ask.home(), ask.receiver()),
            _ => (ask.home(), caller.map_or("", |c| c.name.as_str())),
        };
        let key = (site.file, site.form, format!("{}\n{}\n{}\n{}", site.name, site.qual, around.0, around.1));
        if let Some(known) = self.known.borrow().get(&key) {
            return Ok(known.clone());
        }
        let found = Rc::new(ask.answer()?);
        self.known.borrow_mut().insert(key, found.clone());
        Ok(found)
    }
}

/// A place that names a symbol.
pub struct Use {
    pub site: Site,
    pub file: Rc<File>,
    /// The function around it; `None`: the top of the file.
    pub caller: Option<Rc<Symbol>>,
    pub tier: Tier,
}

impl Use {
    pub fn test(&self) -> bool {
        self.file.test || self.caller.as_ref().is_some_and(|c| c.test)
    }
}

/// Who uses one symbol, or several.
#[derive(Default)]
pub struct Uses {
    /// For each symbol asked for, in the same order.
    pub lists: Vec<Vec<Use>>,
    /// Places that share only the name: row -> (file, count). A place counts once, however many functions have its name.
    pub same_name: HashMap<i64, (i64, i64)>,
    /// The same for each symbol asked for: the places, and the files of them.
    pub same_name_of: Vec<(i64, HashSet<i64>)>,
}

/// Places that share only a name: the symbols asked for that they can mean, how many there are, and their files.
type Unclear = (Rc<Vec<usize>>, i64, HashSet<i64>);

impl Resolver<'_> {
    /// The places that name these symbols, by how sure that is. Places inside a symbol itself do not count for it.
    pub fn uses(&self, targets: &[Rc<Symbol>]) -> Res<Uses> {
        let mut out = Uses { lists: targets.iter().map(|_| Vec::new()).collect(), same_name: HashMap::new(), same_name_of: vec![(0, HashSet::new()); targets.len()] };
        // a class is made by its own name: a constructor is asked for by both
        let mut wanted: HashMap<&str, Vec<usize>> = HashMap::new();
        // `new Card()` runs the constructor of `Order` when `Card extends Order` has none: the class and its targets
        let mut heirs: HashMap<i64, Vec<usize>> = HashMap::new();
        let mut names_below: Vec<(String, usize)> = Vec::new();
        for (i, t) in targets.iter().enumerate().filter(|t| t.1.file.lang == Lang::Php && t.1.kind == "ctor") {
            for class in self.heirs(t)? {
                heirs.entry(class.id).or_default().push(i);
                names_below.push((class.short().to_owned(), i));
            }
        }
        for (name, i) in &names_below {
            let list = wanted.entry(name).or_default();
            if list.last() != Some(i) {
                list.push(*i);
            }
        }
        for (i, t) in targets.iter().enumerate() {
            let class = Some(t.container()).filter(|c| !c.is_empty() && (t.kind == "ctor" || matches!(t.short(), "__init__" | "constructor"))).map(short);
            for name in [Some(t.short()), class].into_iter().flatten() {
                let list = wanted.entry(name).or_default();
                if list.last() != Some(&i) {
                    list.push(i);
                }
            }
        }
        // `import store from "./s"` gives the function another name
        let mut aliases: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, t) in targets.iter().enumerate().filter(|t| t.1.file.lang == Lang::Js) {
            for (_, alias) in self.default_users(t)?.into_iter().filter(|a| a.1 != t.short()) {
                let list = aliases.entry(alias).or_default();
                if list.last() != Some(&i) {
                    list.push(i);
                }
            }
        }
        for (name, asked) in wanted.iter().map(|(n, a)| (*n, a)).chain(aliases.iter().map(|(n, a)| (n.as_str(), a))) {
            self.uses_of_name(name, asked, targets, &heirs, &mut out)?;
        }
        for (i, target) in targets.iter().enumerate().filter(|t| !t.1.callable()) {
            if let Some(list) = out.lists.get_mut(i) {
                self.importers(target, list)?;
            }
        }
        for list in &mut out.lists {
            list.sort_by(|a, b| (&a.file.path, a.site.line, a.site.id).cmp(&(&b.file.path, b.site.line, b.site.id)));
        }
        Ok(out)
    }

    /// The PHP classes below the class of a constructor that have none themselves.
    fn heirs(&self, ctor: &Symbol) -> Res<Vec<Rc<Symbol>>> {
        let known = self.below.borrow().clone();
        let below = match known {
            Some(b) => b,
            None => {
                let mut out = Below::new();
                for s in self.select(&format!("{AROUND} WHERE kind='class' AND file IN (SELECT id FROM code_files WHERE lang=?)"), &Lang::Php.key())? {
                    for base in bases(&s.sig, Lang::Php) {
                        out.entry(base.rsplit('.').next().unwrap_or("").to_owned()).or_default().push(s.clone());
                    }
                }
                let out = Rc::new(out);
                *self.below.borrow_mut() = Some(out.clone());
                out
            }
        };
        let mut out: Vec<Rc<Symbol>> = Vec::new();
        let mut open = vec![(ctor.container().to_owned(), ctor.file.id)];
        while let Some((name, file)) = open.pop() {
            for class in below.get(short(&name)).into_iter().flatten() {
                let own = format!("{}::__construct", class.name);
                if out.iter().any(|o| o.id == class.id) || class.file.id == file && class.name == name || self.of_file(class.file.id)?.iter().any(|s| s.name == own || s.kind == "ctor" && s.container() == class.name) {
                    continue;
                }
                if self.extends(class, &name, file)? {
                    open.push((class.name.clone(), class.file.id));
                    out.push(class.clone());
                }
            }
        }
        Ok(out)
    }

    fn uses_of_name(&self, name: &str, asked: &[usize], targets: &[Rc<Symbol>], heirs: &HashMap<i64, Vec<usize>>, out: &mut Uses) -> Res<()> {
        let sites = self.sites_of_name(name)?;
        if sites.len() > MANY && sites.iter().filter_map(|s| s.source).filter(|id| !self.ids.borrow().contains_key(id)).count() > MANY {
            for s in self.select(&format!("{AROUND} WHERE id IN (SELECT source FROM code_calls WHERE name=?)"), &name)? {
                self.ids.borrow_mut().insert(s.id, Some(s));
            }
        }
        // the lists stay alive while their addresses are used as keys
        let mut keep: Vec<List> = Vec::new();
        // which of the targets a found symbol stands for
        let mut of_hit: HashMap<i64, Rc<Vec<usize>>> = HashMap::new();
        let mut stands_for = |hit: &Rc<Symbol>| {
            let find = || {
                let means = |t: &Symbol| t.same(hit) || hit.is_type() && hit.file.id == t.file.id && hit.name == t.container() && !t.free();
                let heir = |i: &usize| heirs.get(&hit.id).is_some_and(|h| h.contains(i));
                Rc::new(asked.iter().copied().filter(|i| heir(i) || targets.get(*i).is_some_and(|t| means(t))).collect::<Vec<_>>())
            };
            of_hit.entry(hit.id).or_insert_with(find).clone()
        };
        // places that share only the name, by the list of functions that they can mean: in generated code thousands of
        // calls have one list of thousands of functions
        let mut unclear: HashMap<*const Vec<Rc<Symbol>>, Unclear> = HashMap::new();
        for site in sites {
            let file = self.file(site.file)?;
            if !asked.iter().any(|i| targets.get(*i).is_some_and(|t| t.file.lang.family() == file.lang.family())) {
                continue;
            }
            let caller = site.source.map(|id| self.around(id)).transpose()?.flatten();
            let found = self.resolve(&site, caller.as_deref())?;
            let Some((tier, hits)) = &*found else { continue };
            let own = |i: &usize| caller.as_ref().zip(targets.get(*i)).is_some_and(|(c, t)| t.same(c));
            if *tier == Tier::Name {
                let entry = unclear.entry(Rc::as_ptr(hits)).or_insert_with(|| {
                    let mut all: Vec<usize> = hits.iter().flat_map(|h| stands_for(h).to_vec()).collect();
                    all.sort_unstable();
                    all.dedup();
                    keep.push(hits.clone());
                    (Rc::new(all), 0, HashSet::new())
                });
                entry.1 += site.count;
                entry.2.insert(site.file);
                // a call of itself does not count
                let inside = caller.as_ref().map_or(0, |c| entry.0.iter().filter(|i| targets.get(**i).is_some_and(|t| t.short() == c.short() && t.same(c))).count());
                if entry.0.len() > inside {
                    out.same_name.insert(site.id, (site.file, site.count));
                }
                continue;
            }
            let mut meant: Vec<usize> = hits.iter().flat_map(|h| stands_for(h).to_vec()).filter(|i| !own(i)).collect();
            meant.sort_unstable();
            meant.dedup();
            for i in meant {
                if let Some(list) = out.lists.get_mut(i) {
                    list.push(Use { site: site.clone(), file: file.clone(), caller: caller.clone(), tier: *tier });
                }
            }
        }
        for (all, places, files) in unclear.into_values() {
            for i in all.iter() {
                if let Some(of) = out.same_name_of.get_mut(*i) {
                    of.0 += places;
                    of.1.extend(&files);
                }
            }
        }
        Ok(())
    }

    /// A Rust path that starts at another crate which is not in this project.
    fn foreign(&self, module: &str) -> Res<bool> {
        let first = module.split("::").find(|p| !p.is_empty()).unwrap_or("");
        Ok(matches!(first, "std" | "core" | "alloc") && !self.crates()?.names.contains_key(first))
    }

    /// Files that import a type or constant by name: a type in a signature is no call, so its uses are found this way.
    fn importers(&self, target: &Symbol, out: &mut Vec<Use>) -> Res<()> {
        let sql = "SELECT f.id FROM code_imports i JOIN code_files f ON f.id=i.file WHERE i.name=?1 AND f.lang IN (?2,?3) ORDER BY f.id";
        let other = match target.file.lang {
            Lang::Java => Lang::Kt.key(),
            lang => lang.family().key(),
        };
        let mut stmt = self.store.db.prepare_cached(sql)?;
        let ids = stmt.query_map(params![target.short(), target.file.lang.key(), other], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
        for id in ids {
            if id == target.file.id || out.iter().any(|u| u.site.file == id) {
                continue;
            }
            let file = self.file(id)?;
            let site = Site { id: 0, file: id, source: None, name: target.short().to_owned(), qual: String::new(), form: Form::Value, line: 0, count: 1 };
            let ask = Ask { r: self, site: &site, from: &file, caller: None, list: &[], meant: None };
            let mut best = Fit::No;
            for i in file.imports.iter().filter(|i| i.name == target.short()) {
                best = best.max(ask.fit(&i.module, &target.file)?);
            }
            let library = |i: &Import| match file.lang {
                Lang::Rust => self.foreign(&i.module).unwrap_or(false),
                Lang::Py => PYTHON_LIBRARY.contains(&i.module.split('.').next().unwrap_or("")),
                // these name the class in full
                Lang::Java | Lang::Kt | Lang::Php => true,
                _ => false,
            };
            let outside = best == Fit::No && file.imports.iter().filter(|i| i.name == target.short()).all(library);
            if outside {
                continue; // `use std::io::Cursor` is not our `Cursor`, `from queue import Queue` not our `Queue`
            }
            // the name says nothing when the module is known and is another one
            if best == Fit::No && file.lang == Lang::Js && file.imports.iter().filter(|i| i.name == target.short()).all(|i| self.js_outside(&i.module).unwrap_or(false)) {
                continue;
            }
            let only = self.named(target.short())?.iter().filter(|s| s.file.lang == target.file.lang).all(|s| s.same(target));
            let tier = match best {
                Fit::Exact if measured(file.lang) => Tier::Sure,
                Fit::Exact | Fit::Below => Tier::Likely,
                Fit::No if only => Tier::Likely,
                Fit::No => continue,
            };
            out.push(Use { site, file: file.clone(), caller: None, tier });
        }
        for (id, alias) in self.default_users(target)? {
            if !out.iter().any(|u| u.site.file == id) {
                let site = Site { id: 0, file: id, source: None, name: alias, qual: String::new(), form: Form::Value, line: 0, count: 1 };
                out.push(Use { site, file: self.file(id)?, caller: None, tier: Tier::Likely });
            }
        }
        Ok(())
    }
}

type List = Rc<Vec<Rc<Symbol>>>;
/// `None`: it leads out of the project.
pub type Found = Option<(Tier, List)>;

/// What the calls of one name can mean. A name such as `Close` has hundreds of methods and thousands of calls, so the
/// methods are sorted by their type once.
#[derive(Default)]
struct Meant {
    list: List,
    methods: List,
    /// They are all one function.
    one: bool,
    by_type: HashMap<String, List>,
    /// By the type as a value may be named after it: `orderstore`.
    by_value: HashMap<String, List>,
}

/// `m_orderStore`, `order_store` → `orderstore`
fn plain(name: &str) -> String {
    name.trim_start_matches("m_").replace('_', "").to_lowercase()
}

impl Meant {
    fn new(list: Vec<Rc<Symbol>>, lang: Lang) -> Meant {
        let methods: Vec<Rc<Symbol>> = list.iter().filter(|s| !s.free() || lang == Lang::Cpp && !s.container().is_empty()).cloned().collect();
        let group = |keep: &dyn Fn(&Symbol) -> Option<String>| {
            let mut out: HashMap<String, Vec<Rc<Symbol>>> = HashMap::new();
            for s in &list {
                if let Some(key) = keep(s) {
                    out.entry(key).or_default().push(s.clone());
                }
            }
            out.into_iter().map(|(k, v)| (k, Rc::new(v))).collect()
        };
        Meant {
            by_type: group(&|s| Some(short(s.container()).to_owned()).filter(|t| !t.is_empty())),
            by_value: group(&|s| (!s.free()).then(|| plain(short(s.container())))),
            one: Ask::one(&methods),
            methods: Rc::new(methods),
            list: Rc::new(list),
        }
    }
}

struct Ask<'a> {
    r: &'a Resolver<'a>,
    site: &'a Site,
    from: &'a File,
    caller: Option<&'a Symbol>,
    list: &'a [Rc<Symbol>],
    meant: Option<&'a Meant>,
}

impl Ask<'_> {
    fn answer(&self) -> Res<Found> {
        let (site, lang) = (self.site, self.from.lang);
        let found = match site.form {
            // a parameter or variable of this name stands between the call and the function
            _ if site.qual == "~" => self.name_only(),
            _ if matches!(lang, Lang::Java | Lang::Kt | Lang::Php) => self.typed()?,
            Form::Free | Form::Value | Form::New | Form::Macro => self.free()?,
            Form::Path | Form::PathValue => self.path()?,
            Form::Member => self.member()?,
            // `order.total` is mostly a field: only a module, a type or the own object in front proves more
            Form::MemberValue => match self.member()? {
                Some((Tier::Likely, _)) if !self.named_before() => self.name_only(),
                found => found,
            },
        };
        Ok(found.map(|(tier, hits)| {
            let value = matches!(site.form, Form::Value | Form::MemberValue);
            let tier = match tier {
                // in Rust a bare word is mostly a variable that has the name of a function
                _ if site.form == Form::Value && lang == Lang::Rust && !site.name.starts_with(|c: char| c.is_ascii_uppercase()) => Tier::Name,
                Tier::Sure if value || !measured(lang) => Tier::Likely,
                tier => tier,
            };
            (tier, hits)
        }))
    }

    /// Is what stands in front of the point an imported name or a type?
    fn named_before(&self) -> bool {
        let qual = self.site.qual.as_str();
        !qual.is_empty() && (self.from.imports.iter().any(|i| i.alias == qual) || self.list.iter().any(|s| short(s.container()) == qual))
    }

    /// The name that a Go method gives its own value.
    fn receiver(&self) -> &str {
        self.caller.filter(|_| self.from.lang == Lang::Go).map_or("", |c| go_receiver(&c.sig))
    }

    fn pick(&self, keep: impl Fn(&Symbol) -> bool) -> Vec<Rc<Symbol>> {
        self.list.iter().filter(|s| keep(s)).cloned().collect()
    }

    /// Those of the same crate.
    fn in_crate(&self, keep: impl Fn(&Symbol) -> bool) -> Vec<Rc<Symbol>> {
        self.without_tests(self.pick(|s| keep(s) && s.file.module.first() == self.from.module.first()))
    }

    /// Code of a Rust program never calls the functions of its tests: they make no name unclear there.
    fn without_tests(&self, mut hits: Vec<Rc<Symbol>>) -> Vec<Rc<Symbol>> {
        if !Self::one(&hits) && !self.from.test && self.from.lang == Lang::Rust && hits.iter().any(|s| !s.test && !s.file.test) {
            hits.retain(|s| !s.test && !s.file.test);
        }
        hits
    }

    /// All of them are one function.
    fn one(hits: &[Rc<Symbol>]) -> bool {
        hits.first().is_some_and(|a| hits.iter().all(|b| a.same(b)))
    }

    fn name_only(&self) -> Found {
        Some((Tier::Name, self.meant.map_or_else(|| Rc::new(self.list.to_vec()), |m| m.list.clone())))
    }

    fn common(&self) -> bool {
        COMMON.contains(&self.site.name.to_lowercase().as_str())
    }

    /// The type of the function around the call; for a call of a nested function, its own name is a container as well.
    fn home(&self) -> &str {
        self.caller.map_or("", |c| if c.is_type() || c.kind == "impl" { c.name.as_str() } else { c.container() })
    }

    /// Fit of `module` as written in this file to the file of a symbol.
    fn fit(&self, module: &str, target: &File) -> Res<Fit> {
        Ok(match self.from.lang {
            Lang::Rust => self.fit_rust(module, target)?,
            Lang::Py => fit_python(module, self.from, target, &*self.r.packages()?),
            Lang::Js => fit_js(module, self.from, target, &*self.r.js_names()?),
            Lang::Go => fit_go(module, target, &self.r.go_modules()?),
            Lang::Cpp => {
                let plain = module.strip_suffix(rx::suffix(module)).unwrap_or(module);
                let stem = rx::basename(plain);
                if target.module.last().is_some_and(|m| m == stem) { Fit::Exact } else { Fit::No }
            }
            Lang::Ps1 => if rx::basename(module).eq_ignore_ascii_case(rx::basename(&target.path)) { Fit::Exact } else { Fit::No },
            Lang::Java | Lang::Kt | Lang::Php => if module == target.package || module.strip_prefix(&target.package).is_some_and(|r| r.starts_with('.')) && !target.package.is_empty() { Fit::Exact } else { Fit::No },
            Lang::Cs => Fit::No,
        })
    }

    fn fit_rust(&self, module: &str, target: &File) -> Res<Fit> {
        let own = &self.from.module;
        let mut want: Vec<String> = Vec::new();
        for (i, part) in module.split("::").filter(|p| !p.is_empty()).enumerate() {
            match part {
                "crate" => want = own.iter().take(self.from.own).cloned().collect(),
                "self" if i == 0 => want.clone_from(own),
                "super" => {
                    if i == 0 {
                        want.clone_from(own);
                        // an inline `mod tests` stands inside its file
                        if self.home().split("::").next().is_some_and(|m| m.starts_with("test")) {
                            continue;
                        }
                    }
                    want.pop();
                }
                _ if i == 0 && self.r.crates()?.names.get(part).is_some_and(|c| c == part || target.module.first() == Some(c)) => {
                    want.extend(self.r.crates()?.names.get(part).cloned());
                }
                _ if i == 0 => {
                    want.clone_from(own);
                    want.push(part.to_owned());
                    // a path that starts at the root of the crate
                    if !target.module.starts_with(&want) {
                        want = own.iter().take(self.from.own).cloned().collect();
                        want.push(part.to_owned());
                    }
                }
                _ => want.push(part.to_owned()),
            }
        }
        // the last part may be a type of the module
        let shorter = want.get(..want.len().saturating_sub(1)).unwrap_or_default();
        Ok(if target.module == want || target.module == shorter && shorter.len() > 1 {
            Fit::Exact
        } else if target.module.starts_with(&want) {
            Fit::Below
        } else {
            Fit::No
        })
    }

    /// The best fits of a module among the symbols that `keep` lets through.
    fn in_module(&self, module: &str, keep: impl Fn(&Symbol) -> bool) -> Res<(Fit, Vec<Rc<Symbol>>)> {
        let mut best = (Fit::No, Vec::new());
        for s in self.list.iter().filter(|s| keep(s)) {
            let fit = self.fit(module, &s.file)?;
            if fit > best.0 {
                best = (fit, Vec::new());
            }
            if fit == best.0 && fit != Fit::No {
                best.1.push(s.clone());
            }
        }
        // `@/lib/utils` ends two paths: the root that holds this file as well, then the shorter one
        if best.0 == Fit::Exact && !Self::one(&best.1) && matches!(self.from.lang, Lang::Js | Lang::Py) && !module.starts_with('.') {
            let want = module.split(['/', '.']).filter(|p| !p.is_empty() && !matches!(*p, "@" | "~" | "#")).count();
            let root = |s: &Rc<Symbol>| s.file.module.len().saturating_sub(want);
            let own = |s: &Rc<Symbol>| s.file.module.get(..root(s)).is_some_and(|r| self.from.module.starts_with(r));
            if best.1.iter().any(own) {
                best.1.retain(own);
            }
            let least = best.1.iter().map(root).min().unwrap_or(0);
            best.1.retain(|s| root(s) == least);
        }
        best.1 = self.without_tests(best.1);
        Ok(best)
    }

    fn graded(&self, fit: Fit, hits: Vec<Rc<Symbol>>) -> Found {
        match fit {
            Fit::Exact if Self::one(&hits) => Some((Tier::Sure, hits.into())),
            Fit::Below if Self::one(&hits) => Some((Tier::Likely, hits.into())),
            _ => self.name_only(),
        }
    }

    fn free(&self) -> Res<Found> {
        let (from, home) = (self.from, self.home());
        let c_like = matches!(from.lang, Lang::Cpp | Lang::Cs);
        let macros = self.site.form == Form::Macro;
        let usable = |s: &Symbol| {
            (s.kind == "macro") == macros && (s.free() || c_like && !home.is_empty() && (s.container() == home || home.ends_with(&format!("::{}", s.container()))))
                || !macros && from.lang == Lang::Cpp && s.kind == "macro"
        };
        let local = self.pick(|s| s.file.id == from.id && usable(s));
        let imported = |i: &&Import| i.alias == self.site.name && !i.name.is_empty();
        if !local.is_empty() && matches!(from.lang, Lang::Py | Lang::Js) && from.imports.iter().any(|i| imported(&i)) {
            return Ok(self.name_only()); // imported inside one function, defined at the top of the file
        }
        if !local.is_empty() {
            // the nearest: same type or module, a function inside this one, then the top of the file
            let own = self.caller.map_or("", |c| c.name.as_str());
            for near in [own, home, ""] {
                let hits: Vec<_> = local.iter().filter(|s| s.container() == near).cloned().collect();
                if Self::one(&hits) {
                    return Ok(Some((Tier::Sure, hits.into())));
                }
            }
            return Ok(if Self::one(&local) && from.lang != Lang::Py { Some((Tier::Sure, local.into())) } else { self.name_only() });
        }
        if c_like && !home.is_empty() {
            let hits = self.pick(|s| s.container() == home);
            if Self::one(&hits) {
                return Ok(Some((Tier::Sure, hits.into())));
            }
        }
        for i in from.imports.iter().filter(|i| !i.alias.is_empty() && !matches!(i.name.as_str(), "" | "*")) {
            if i.name != self.site.name && i.alias != self.site.name {
                continue;
            }
            let (fit, hits) = self.in_module(&i.module, usable)?;
            if fit != Fit::No {
                return Ok(self.graded(fit, hits));
            }
            let first = i.module.split("::").next().unwrap_or("");
            let outside = match from.lang {
                Lang::Rust => {
                    // `use crate::gen::names; use names::Id;`: a module of this crate holds the function
                    let module = |s: &Rc<Symbol>| s.file.module.first() == from.module.first() && s.file.module.iter().any(|m| m == first);
                    !matches!(first, "crate" | "self" | "super") && !self.list.iter().any(module) && self.r.crates()?.outside(first) && !from.module.contains(&first.to_owned())
                }
                Lang::Js => self.r.js_outside(&i.module)?,
                Lang::Py => PYTHON_LIBRARY.contains(&i.module.split('.').next().unwrap_or("")),
                _ => false,
            };
            if outside {
                return Ok(None);
            }
            // handed on by another module
            let near = self.in_crate(usable);
            return Ok(if Self::one(&near) { Some((Tier::Likely, near.into())) } else { self.name_only() });
        }
        if from.lang == Lang::Go {
            let hits = self.pick(|s| s.file.dir == from.dir && s.free());
            return Ok(if Self::one(&hits) { Some((Tier::Sure, hits.into())) } else if hits.is_empty() && !from.glob() { None } else { self.name_only() });
        }
        for i in from.imports.iter().filter(|i| i.name == "*") {
            let (fit, hits) = self.in_module(&i.module, usable)?;
            if fit != Fit::No && Self::one(&hits) {
                return Ok(Some((if from.lang == Lang::Cpp && fit == Fit::Exact { Tier::Sure } else { Tier::Likely }, hits.into())));
            }
        }
        let every = self.pick(usable);
        Ok(match from.lang {
            Lang::Rust if macros && Self::one(&every) => Some((Tier::Likely, every.into())),
            // without an import the name belongs to the function itself or to the language
            Lang::Rust | Lang::Py if !from.glob() => None,
            Lang::Js if !from.imports.is_empty() => None,
            Lang::Cpp | Lang::Ps1 if Self::one(&every) => Some((Tier::Likely, every.into())),
            Lang::Cs if !self.common() && Self::one(self.list) => Some((Tier::Likely, Rc::new(self.list.to_vec()))),
            _ => self.name_only(),
        })
    }

    fn path(&self) -> Res<Found> {
        let (from, qual) = (self.from, self.site.qual.as_str());
        if qual == "?" {
            return Ok(self.name_only());
        }
        let last = short(qual);
        if last == "Self" {
            let home = self.home();
            let hits = self.pick(|s| s.container() == home && s.file.id == from.id);
            let hits = if hits.is_empty() { self.pick(|s| s.container() == home && s.file.module.first() == from.module.first()) } else { hits };
            return Ok(if Self::one(&hits) { Some((Tier::Sure, hits.into())) } else { self.name_only() });
        }
        // the first part may be a name of `use`
        let first = qual.split("::").next().unwrap_or("");
        let rest = qual.get(first.len()..).unwrap_or("");
        let import = from.imports.iter().find(|i| i.alias == first && !i.alias.is_empty());
        let full = import.map_or_else(|| qual.to_owned(), |i| {
            if i.module.is_empty() { format!("{}{rest}", i.name) } else { format!("{}::{}{rest}", i.module, i.name) }
        });
        let kind = short(&full).to_owned();
        let holder = |s: &Symbol| short(s.container()) == kind;
        let mut hits = self.pick(holder);
        if !hits.is_empty() && !Self::one(&hits) {
            let (fit, fitting) = self.in_module(&full, holder)?;
            let same_file = self.pick(|s| holder(s) && s.file.id == from.id);
            let same_crate = self.in_crate(holder);
            hits = if fit != Fit::No && Self::one(&fitting) { fitting } else if Self::one(&same_file) { same_file } else { same_crate };
        }
        if !hits.is_empty() {
            if !Self::one(&hits) {
                return Ok(self.name_only());
            }
            // the path names a module that is not the one of the type: another type of this name, or one handed on
            let elsewhere = full.contains("::") && from.lang == Lang::Rust && !hits.iter().any(|s| s.file.id == from.id);
            let module = full.get(..full.len() - kind.len()).unwrap_or("").trim_end_matches(':');
            let near = !elsewhere || hits.iter().try_fold(false, |a, s| self.fit(module, &s.file).map(|f| a || f != Fit::No))?;
            return Ok(Some((if near { Tier::Sure } else { Tier::Likely }, hits.into())));
        }
        if from.lang == Lang::Cpp {
            return Ok(self.name_only());
        }
        let (fit, hits) = self.in_module(&full, |s| s.free() && s.container().is_empty())?;
        if fit != Fit::No {
            return Ok(self.graded(fit, hits));
        }
        let root = full.split("::").next().unwrap_or("");
        Ok(if RUST_TYPES.contains(&root) || RUST_TYPES.contains(&kind.as_str()) { None } else { self.name_only() })
    }

    fn member(&self) -> Res<Found> {
        let (from, qual, home) = (self.from, self.site.qual.as_str(), self.home());
        let first = qual.split('.').next().unwrap_or("");
        let receiver = self.receiver();
        let own = matches!(qual, "self" | "this" | "cls" | "Self" | "base" | "super") || !qual.is_empty() && qual == receiver;
        if own && !home.is_empty() {
            let wide = matches!(from.lang, Lang::Cpp | Lang::Cs);
            let near = |s: &Symbol| s.file.id == from.id || wide || from.lang == Lang::Go && s.file.dir == from.dir || from.lang == Lang::Rust && s.file.module.first() == from.module.first();
            let hits = self.pick(|s| short(s.container()) == short(home) && near(s));
            if Self::one(&hits) {
                return Ok(Some((Tier::Sure, hits.into())));
            }
            if hits.is_empty()
                && let Some(found) = self.inherited(home)?
            {
                return Ok(Some(found));
            }
            let methods = self.pick(|s| !s.free());
            return Ok(if Self::one(&methods) && !self.common() { Some((Tier::Likely, methods.into())) } else { self.name_only() });
        }
        // a module or a type in front of the point
        let module = |i: &&Import| i.alias == qual || i.alias == first && !i.alias.is_empty();
        if let Some(i) = from.imports.iter().find(module) {
            let sep = if from.lang == Lang::Js { "/" } else { "." };
            let path = if matches!(i.name.as_str(), "" | "default") { i.module.clone() } else { format!("{}{sep}{}", i.module.trim_end_matches('.'), i.name) };
            let path = if i.module.ends_with('.') && !matches!(i.name.as_str(), "" | "default") { format!("{}{}", i.module, i.name) } else { path };
            let whole = if i.alias == qual { path } else { format!("{path}{sep}{}", qual.get(first.len() + 1..).unwrap_or("").replace('.', sep)) };
            let (fit, hits) = self.in_module(&whole, Symbol::free)?;
            // `request.get()` after `import request from "./request"`: a function of the value that the file gives, and not
            // the function `get` beside it
            if i.name == "default" && self.site.form == Form::Member && fit != Fit::No && hits.iter().any(|s| self.r.gives_value(&s.file).unwrap_or(false)) {
                return Ok(self.name_only());
            }
            if fit != Fit::No {
                return Ok(self.graded(fit, hits));
            }
            // an imported type
            let (fit, hits) = self.in_module(&i.module, |s| !s.container().is_empty() && short(s.container()) == i.name)?;
            if fit != Fit::No && i.alias == qual {
                return Ok(self.graded(fit, hits));
            }
            let outside = match from.lang {
                Lang::Go => true,
                Lang::Js => self.r.js_outside(&i.module)?,
                _ => i.name.is_empty() && !i.module.starts_with('.'),
            };
            if outside {
                return Ok(None);
            }
        }
        let last = qual.rsplit('.').next().unwrap_or("");
        let Some(meant) = self.meant else { return Ok(self.name_only()) };
        if let Some(typed) = meant.by_type.get(last).filter(|t| Self::one(t)) {
            let tier = if typed.iter().any(|s| s.file.id == from.id) || from.lang == Lang::Cs { Tier::Sure } else { Tier::Likely };
            return Ok(Some((tier, typed.clone())));
        }
        // a value that has the name of its type: `s.fileDAO.GetByID`, `order_store.save`
        let value = plain(last);
        if value.len() >= NAMED_AFTER_TYPE
            && let Some(named) = meant.by_value.get(&value).filter(|n| Self::one(n))
            && self.reachable(named)?
        {
            return Ok(Some((Tier::Likely, named.clone())));
        }
        if matches!(from.lang, Lang::Py | Lang::Js) && qual == last && last.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Ok(self.name_only());
        }
        let methods = &meant.methods;
        let local: Vec<_> = methods.iter().filter(|s| s.file.id == from.id).cloned().collect();
        let known = from.lang == Lang::Rust && qual != "?";
        Ok(match (meant.one, Self::one(&local), self.common()) {
            (_, true, false) if known => Some((Tier::Sure, local.into())),
            (_, true, _) => Some((Tier::Likely, local.into())),
            (true, _, false) if self.reachable(methods)? => Some((Tier::Likely, methods.clone())),
            _ if methods.is_empty() => None,
            _ => Some((Tier::Name, methods.clone())),
        })
    }

    /// The method in the nearest class above `home`.
    fn inherited(&self, home: &str) -> Res<Found> {
        let mut seen: HashSet<i64> = HashSet::new();
        let mut level: Vec<Rc<Symbol>> = self.r.named(short(home))?.iter().filter(|s| s.is_type() && s.name == home && s.file.id == self.from.id).cloned().collect();
        for _ in 0..MAX_BASES {
            let mut next = Vec::new();
            for class in &level {
                for base in bases(&class.sig, class.file.lang) {
                    let found = self.r.named(short(&base))?;
                    let types: Vec<Rc<Symbol>> = found.iter().filter(|s| s.is_type() && s.file.lang == class.file.lang && s.short() == short(&base)).cloned().collect();
                    let near: Vec<_> = types.iter().filter(|s| s.file.id == class.file.id).cloned().collect();
                    let mut fitting = Vec::new();
                    if near.is_empty() {
                        let ask = Ask { r: self.r, site: self.site, from: &class.file, caller: None, list: &types, meant: None };
                        let first = base.split('.').next().unwrap_or("");
                        for i in &class.file.imports {
                            if i.name == short(&base) || i.alias == short(&base) || i.name == "*" {
                                fitting.extend(ask.in_module(&i.module, |_| true)?.1);
                            } else if i.alias == first && first != base {
                                let whole = format!("{}.{}", i.module, i.name);
                                fitting.extend(ask.in_module(whole.trim_end_matches('.'), |_| true)?.1);
                            }
                        }
                    }
                    let chosen = if !near.is_empty() { near } else if !fitting.is_empty() { fitting } else { types };
                    if Self::one(&chosen) {
                        next.extend(chosen.into_iter().filter(|s| seen.insert(s.id)));
                    }
                }
            }
            let hits = self.pick(|s| next.iter().any(|c| c.file.lang == s.file.lang && c.name == s.container() && (s.file.id == c.file.id || matches!(s.file.lang, Lang::Cpp | Lang::Cs))));
            if Self::one(&hits) {
                return Ok(Some((Tier::Sure, hits.into())));
            }
            if next.is_empty() || !hits.is_empty() {
                break;
            }
            level = next;
        }
        Ok(None)
    }

    /// The file imports the module of the method: without that, a value of its type seldom comes by.
    fn reachable(&self, hits: &[Rc<Symbol>]) -> Res<bool> {
        if self.from.lang == Lang::Rust {
            let deps = self.r.crate_links()?;
            let own = self.from.module.first();
            return Ok(hits.iter().any(|s| s.file.module.first() == own || own.zip(s.file.module.first()).is_some_and(|(a, b)| deps.contains(&(a.clone(), b.clone())))));
        }
        if !matches!(self.from.lang, Lang::Go | Lang::Py | Lang::Js) {
            return Ok(true);
        }
        for s in hits {
            if self.from.lang == Lang::Go && s.file.dir == self.from.dir {
                return Ok(true);
            }
            for i in &self.from.imports {
                let whole = format!("{}.{}", i.module.trim_end_matches('.'), i.name);
                if self.fit(&i.module, &s.file)? != Fit::No || self.from.lang == Lang::Py && self.fit(&whole, &s.file)? != Fit::No {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

/// The classes that the heading of a class names: `class A(B, c.D)`, `class A extends B`, `class A : public B, C<T>`.
pub fn bases(sig: &str, lang: Lang) -> Vec<String> {
    if matches!(lang, Lang::Java | Lang::Kt | Lang::Php) {
        return oo::heading(sig, lang);
    }
    let sig = sig.replace("::", ".");
    let list = match lang {
        Lang::Py => sig.split_once('(').map(|x| x.1.trim_end_matches([')', ':'])),
        Lang::Js => sig.split_once(" extends ").map(|x| x.1.split(" implements ").next().unwrap_or("")),
        Lang::Cpp | Lang::Cs => sig.split_once(':').map(|x| x.1.split(" where ").next().unwrap_or("")),
        _ => None,
    };
    let Some(list) = list else { return Vec::new() };
    let (mut out, mut word, mut depth) = (Vec::new(), String::new(), 0_usize);
    for c in list.chars().chain([',']) {
        match c {
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let name = word.split_whitespace().rfind(|w| !matches!(*w, "public" | "protected" | "private" | "virtual")).unwrap_or("");
                if !name.is_empty() && !name.contains('=') {
                    out.push(name.to_owned());
                }
                word.clear();
            }
            _ if depth == 0 => word.push(c),
            _ => {}
        }
    }
    out
}

/// `s` of `func (s *Server) Run()`.
fn go_receiver(sig: &str) -> &str {
    sig.strip_prefix("func (").and_then(|t| t.split([' ', ')']).next()).unwrap_or("")
}

fn ends_with(module: &[String], want: &[&str]) -> bool {
    module.len() >= want.len() && module.iter().rev().zip(want.iter().rev()).all(|(a, b)| a == b)
}

/// `want` stands somewhere in the folders of the file.
fn below(module: &[String], want: &[&str]) -> bool {
    !want.is_empty() && module.windows(want.len()).any(|w| w.iter().zip(want).all(|(a, b)| a == b))
}

fn fit_python(module: &str, from: &File, target: &File, packages: &HashSet<String>) -> Fit {
    let dots = module.len() - module.trim_start_matches('.').len();
    let parts: Vec<&str> = module.split('.').filter(|p| !p.is_empty()).collect();
    if dots > 0 {
        let mut base: Vec<&str> = from.dir.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        base.truncate(base.len().saturating_sub(dots - 1));
        base.extend(parts);
        let same = target.module.len() >= base.len() && target.module.iter().zip(&base).all(|(a, b)| a == b);
        return match same {
            true if target.module.len() == base.len() => Fit::Exact,
            true => Fit::Below,
            false => Fit::No,
        };
    }
    if parts.is_empty() {
        return Fit::No;
    }
    let at = target.module.windows(parts.len()).position(|w| {
        w.iter().zip(&parts).all(|(a, b)| a == b)
    });
    let Some(at) = at else { return Fit::No };
    let root = target.module.get(..at).unwrap_or_default();
    if !root.is_empty() && packages.contains(&root.join("/")) {
        return Fit::No;
    }
    let folder = |n: usize| from.module.get(..n).unwrap_or_default();
    let beside = from.module.len().checked_sub(1).is_some_and(|n| folder(n) == root);
    if let [only] = parts.as_slice()
        && PYTHON_LIBRARY.contains(only)
    {
        // the library wins, unless the file is started from its own folder
        return if beside { Fit::Below } else { Fit::No };
    }
    // where imports start: the root, a source folder, or a folder above the file that imports
    let start = root.is_empty() || from.module.starts_with(root) || matches!(root, [one] if matches!(one.as_str(), "src" | "lib" | "python"));
    if start && at + parts.len() == target.module.len() { Fit::Exact } else { Fit::Below }
}

fn fit_js(module: &str, from: &File, target: &File, names: &JsNames) -> Fit {
    let bare = ["js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts"].iter().find_map(|e| module.strip_suffix(&format!(".{e}"))).unwrap_or(module);
    let bare = bare.strip_suffix("/index").unwrap_or(bare);
    let compare = |want: &[&str], anywhere: bool| {
        let start = target.module.len() >= want.len() && target.module.iter().zip(want).all(|(a, b)| a == b);
        if !anywhere {
            return if start && target.module.len() == want.len() { Fit::Exact } else if start { Fit::Below } else { Fit::No };
        }
        if ends_with(&target.module, want) { Fit::Exact } else if below(&target.module, want) { Fit::Below } else { Fit::No }
    };
    if bare.starts_with('.') {
        let path = rx::normpath(&rx::join(&from.dir, bare));
        let want: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        return compare(&want, false);
    }
    // a package of this project: `@acme/shared`, `@acme/shared/dates`
    if let Some((dir, rest)) = names.package(bare) {
        let parts = |middle: &str| -> Vec<String> { format!("{dir}/{middle}/{rest}").split('/').filter(|p| !p.is_empty() && *p != ".").map(str::to_owned).collect() };
        let fits = ["", "src", "lib"].map(|m| {
            let want = parts(m);
            compare(&want.iter().map(String::as_str).collect::<Vec<_>>(), false)
        });
        return fits.into_iter().max().unwrap_or(Fit::No);
    }
    if names.library(bare) {
        return Fit::No;
    }
    let alias = ["@/", "~/", "#/", "src/"].iter().find_map(|a| bare.strip_prefix(a));
    let want: Vec<&str> = alias.unwrap_or(bare).split('/').filter(|p| !p.is_empty()).collect();
    if want.is_empty() {
        return Fit::No;
    }
    // `utils`: with a `baseUrl` this is a folder of the project
    if alias.is_none() && want.len() < 2 { compare(&want, true).min(Fit::Below) } else { compare(&want, true) }
}

/// The folder that an import path names. With a `go.mod` that is exact: a path that no module of the project begins is a
/// library, even when a folder has its name (`errors`, `net/http`).
fn fit_go(module: &str, target: &File, modules: &[GoModule]) -> Fit {
    let dir = if target.dir == "." { "" } else { target.dir.as_str() };
    let below = |m: &GoModule| {
        let rest = module.strip_prefix(m.path.as_str())?;
        let rest = if rest.is_empty() { rest } else { rest.strip_prefix('/')? };
        Some(if m.dir.is_empty() || rest.is_empty() { format!("{}{rest}", m.dir) } else { format!("{}/{rest}", m.dir) })
    };
    if !modules.is_empty() {
        let vendored = dir.strip_suffix(module).is_some_and(|d| d == "vendor/" || d.ends_with("/vendor/"));
        return if vendored || modules.iter().filter_map(below).any(|d| d == dir) { Fit::Exact } else { Fit::No };
    }
    let want: Vec<&str> = module.split('/').collect();
    let dir: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let same = want.iter().rev().zip(dir.iter().rev()).take_while(|(a, b)| a == b).count();
    let library = want.first().is_some_and(|w| !w.contains('.'));
    if same == 0 || same < dir.len().min(want.len()).min(2) || library && want.len() == 1 {
        return Fit::No;
    }
    if library { Fit::Below } else { Fit::Exact }
}
