//! Scratch projects, an open store and the command line for the engine tests (`support.py`, `fixtures_code.py`).

use qkb::core::{Cfg, KErr, Res, Row, Store, ident};
use qkb::engine::{self, Search};
use qlib::pyjson::{self, Opts, Value};
use qlib::{fs as qfs, obj, out};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A scratch folder, removed at the end of the test.
pub struct Tmp(pub PathBuf);

impl Tmp {
    pub fn new() -> Tmp {
        Tmp(qfs::realpath(&qfs::temp_dir("qkb-test-").unwrap()))
    }

    /// The files of a JSON map `path -> text`, and `.qkb/config.json` = defaults + `config`.
    pub fn project(files: &str, config: &Value) -> Tmp {
        let t = Tmp::new();
        for (path, text) in pyjson::loads(files).unwrap().as_object().unwrap() {
            put(&t.0, path, text.as_str().unwrap());
        }
        t.configure(config);
        t
    }

    /// The same from pairs `(path, text)`.
    pub fn files(files: &[(&str, &str)], config: &Value) -> Tmp {
        let t = Tmp::new();
        for (path, text) in files {
            put(&t.0, path, text);
        }
        t.configure(config);
        t
    }

    pub fn configure(&self, config: &Value) {
        let mut cfg = qkb::core::defaults();
        cfg.extend(config.as_object().unwrap().clone());
        put(&self.0, ".qkb/config.json", pyjson::dumps(&Value::Object(cfg), Opts::utf8()));
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

pub fn get(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub const DOCUMENTS: &str = include_str!("data/documents.json");
pub const QUESTIONS: &str = include_str!("data/questions.json");
pub const CODE: &str = include_str!("data/code.json");
pub const CODE_CONFIG: &str = include_str!("data/code-config.json");

/// A project with an open, writable store.
pub struct Fixture {
    pub store: Store,
    pub root: PathBuf,
    // Last field: dropped after the store has closed its file.
    _tmp: Tmp,
}

impl Fixture {
    /// The documents of `support.py`, indexed.
    pub fn new() -> Fixture {
        Fixture::of(DOCUMENTS, &obj! {})
    }

    /// The sample app of `fixtures_code.py`, indexed.
    pub fn code() -> Fixture {
        Fixture::of(CODE, &pyjson::loads(CODE_CONFIG).unwrap())
    }

    /// Any files (JSON map) and configuration keys, indexed.
    pub fn of(files: &str, config: &Value) -> Fixture {
        let tmp = Tmp::project(files, config);
        put(&tmp.0, "questions.json", QUESTIONS);
        let f = Fixture::open(tmp);
        engine::update(&f.store, false).unwrap();
        f
    }

    /// Pairs `(path, text)` and configuration keys, indexed.
    pub fn files(files: &[(&str, &str)], config: &Value) -> Fixture {
        let f = Fixture::open(Tmp::files(files, config));
        f.update();
        f
    }

    /// Replace the configuration on disk: defaults + `config` (see `reopen`).
    pub fn configure(&self, config: &Value) {
        self._tmp.configure(config);
    }

    /// A new index, still empty.
    pub fn open(tmp: Tmp) -> Fixture {
        let cfg = qkb::core::load_config(&tmp.0, true).unwrap();
        Fixture { store: Store::open(&tmp.0, &cfg, true, false).unwrap(), root: tmp.0.clone(), _tmp: tmp }
    }

    /// Close the store and open the index again with the configuration on disk.
    pub fn reopen(self) -> Fixture {
        let cfg = qkb::core::load_config(&self.root, true).unwrap();
        self.reopen_with(&cfg)
    }

    /// Close the store and open the index again with this configuration.
    pub fn reopen_with(self, cfg: &Cfg) -> Fixture {
        let Fixture { store, root, _tmp } = self;
        drop(store);
        Fixture { store: Store::open(&root, cfg, false, false).unwrap(), root, _tmp }
    }

    /// Close the index, so that its file can be replaced; the project stays.
    pub fn close(self) -> Tmp {
        self._tmp
    }

    /// Write a source file; the store forgets the hashes it has seen.
    pub fn write(&self, rel: &str, text: &str) {
        put(&self.root, rel, text);
        self.store.hash_cache.borrow_mut().clear();
    }

    pub fn update(&self) -> Value {
        engine::update(&self.store, false).unwrap()
    }

    pub fn search(&self, query: &str) -> Row {
        self.search_with(query, 8, None)
    }

    /// `engine.search` of Python with its default of 5 hits.
    pub fn search5(&self, query: &str) -> Row {
        self.search_with(query, 5, None)
    }

    pub fn search_with(&self, query: &str, top: usize, project: Option<&str>) -> Row {
        engine::search(&self.store, query, Search { top, project, semantic: None }).unwrap()
    }

    pub fn rows(&self, sql: &str) -> Vec<Row> {
        self.store.rows(sql, []).unwrap()
    }

    /// First column of the first row as an integer.
    pub fn number(&self, sql: &str) -> i64 {
        self.rows(sql)[0].values().next().unwrap().as_i64().unwrap()
    }

    /// `Fixture.proposal` of `support.py`.
    pub fn proposal(&self, relation: &str, reverse: bool) -> Value {
        let node = |label: &str| {
            let sql = format!("SELECT * FROM nodes WHERE label='{label}' AND type='SERVICE'");
            self.rows(&sql)[0]["id"].clone()
        };
        let (mut source, mut target) = (node("UserService"), node("AuditLogging"));
        if reverse {
            std::mem::swap(&mut source, &mut target);
        }
        let mut evidence = Vec::new();
        for (path, heading) in [("docs/auth.md", "Audit workflow"), ("docs/audit.md", "Events")] {
            let sec = &self.rows(&format!("SELECT * FROM sections WHERE path='{path}' AND heading='{heading}'"))[0];
            let (text, hash, _) = self.store.scope.read(path).unwrap();
            let start = sec["start"].as_i64().unwrap() + 1;
            let quote = text.lines().nth(usize::try_from(start).unwrap() - 1).unwrap();
            evidence.push(obj! {"path" => path, "section_id" => sec["section_id"].clone(), "start" => start, "end" => start,
                                "quote" => quote, "hash" => hash});
        }
        obj! {"source" => source, "target" => target, "relation" => relation,
              "rationale" => "User deletion requires audit logging based on these two sections.", "evidence" => evidence}
    }

    /// Import one proposal; its ID.
    pub fn import(&self, proposal: &Value) -> String {
        self.write(".qkb/proposals/input.json", &pyjson::dumps(proposal, Opts::utf8()));
        let done = qkb::semantic::import_proposals(&self.store, ".qkb/proposals/input.json").unwrap();
        done["ids"][0].as_str().unwrap().to_owned()
    }
}

/// The hits of a search result.
pub fn results(r: &Row) -> &Vec<Value> {
    r["results"].as_array().unwrap()
}

/// `path` of every hit.
pub fn paths(r: &Row) -> Vec<&str> {
    results(r).iter().map(|h| h["path"].as_str().unwrap()).collect()
}

/// One text column of every row.
pub fn names<'a>(rows: &'a [Row], key: &str) -> Vec<&'a str> {
    rows.iter().map(|r| r.get(key).and_then(Value::as_str).unwrap_or("")).collect()
}

/// The message of an error.
pub fn error<T>(r: Res<T>) -> String {
    match r {
        Ok(_) => panic!("an error was expected"),
        Err(e) => e.text().to_owned(),
    }
}

/// `ident(a, b, ..)` of strings.
pub fn id_of(parts: &[&str]) -> String {
    ident(&parts.iter().map(|p| Value::from(*p)).collect::<Vec<_>>())
}

/// One command line at a time: the output buffer belongs to the process.
fn cli_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `q kb --root <root> <args>`: (exit code, stdout, stderr).
pub fn q(root: &Path, args: &[&str]) -> (i32, String, String) {
    let mut argv = vec!["kb".to_owned(), "--root".to_owned(), root.to_string_lossy().into_owned()];
    argv.extend(args.iter().map(|a| (*a).to_owned()));
    let _one = cli_lock();
    let (stdout, stderr, code) = out::capture(|| qkb::dispatch(&argv));
    (code, stdout, stderr)
}

/// `q kb ... --format json`: (exit code, parsed stdout).
pub fn q_json(root: &Path, args: &[&str]) -> (i32, Value) {
    let (code, stdout, stderr) = q(root, &[args, &["--format", "json"]].concat());
    (code, pyjson::loads(&stdout).unwrap_or_else(|_| panic!("{code}: {stdout}{stderr}")))
}

/// A configuration with some keys replaced.
pub fn cfg(changes: &Value) -> Cfg {
    let mut cfg = qkb::core::defaults();
    cfg.extend(changes.as_object().unwrap().clone());
    cfg
}

/// The error kind for `matches!`.
pub fn is_refusal(e: &KErr) -> bool {
    matches!(e, KErr::Q(_))
}

/// The JSON map of `Tmp::project` and `Fixture::of` from `(path, text)` pairs.
pub fn files(pairs: &[(&str, &str)]) -> String {
    let map = pairs.iter().map(|(path, text)| ((*path).to_owned(), Value::from(*text))).collect();
    pyjson::dumps(&Value::Object(map), Opts::utf8())
}

/// The entries of a JSON list.
pub fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

/// The JSON text of a value.
pub fn json(v: &Value) -> String {
    pyjson::dumps(v, Opts::utf8())
}

/// Every file below a folder with its bytes.
pub fn snapshot(root: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let (mut out, mut folders) = (std::collections::BTreeMap::new(), vec![root.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let data = std::fs::read(&path).unwrap();
                out.insert(path, data);
            }
        }
    }
    out
}

/// The graph as the Python tests ask for it.
impl Fixture {
    /// `graph_edges(store)`.
    pub fn edges(&self) -> Vec<Row> {
        engine::graph_edges(&self.store).unwrap()
    }

    /// `find_path(store, from, to)`.
    pub fn path(&self, from: &str, to: &str) -> Row {
        engine::find_path(&self.store, from, to, 2, "out").unwrap()
    }

    /// `traverse(store, start, depth=.., direction=.., impact=.., project=..)`.
    pub fn walk(&self, start: &str, depth: usize, direction: &str, impact: bool, project: Option<&str>) -> Row {
        engine::traverse(&self.store, start, &engine::Walk { depth, direction, impact, top: 30, project }).unwrap()
    }

    /// The stored references of a page by their written text.
    pub fn refs(&self, path: &str) -> std::collections::HashMap<String, Row> {
        let rows = self.rows(&format!("SELECT * FROM refs WHERE path='{path}' AND relation='REFERENCES'"));
        rows.into_iter().map(|r| (r["written"].as_str().unwrap().to_owned(), r)).collect()
    }
}

/// `re.search`: true when the pattern is found.
pub fn matches(pattern: &str, text: &str) -> bool {
    qlib::re::Re::new(pattern, 0).unwrap().is_match(text)
}

/// The strings of a list value.
pub fn strings(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect()
}

/// Run git in a folder, without the settings and hooks of this machine.
pub fn git(root: &Path, args: &[&str]) {
    let fixed = ["-c", "user.name=t", "-c", "user.email=t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "init.defaultBranch=main"];
    let done = Command::new("git").current_dir(root).args(fixed).args(args).output().unwrap();
    assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
}
