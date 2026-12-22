//! The index of one project/sub: scan the source trees, store it as JSON, read it back.

use super::util::{byte, decode, from, is_word};
use super::{Facts, Lang, Sym, blank_lines, facts, input_error, parse_file};
use qlib::err::QErr;
use qlib::glob::fnmatchcase;
use qlib::pyjson::{Map, Value, truthy};
use qlib::text::{casefold, rstrip, strip};
use qlib::{obj, re_static};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "codemap/1";
/// Kept from the Python script: an index that it wrote stays valid, and no page changes because of the new program.
pub const GENERATOR: &str = "codemap.py 1.1";
pub const MAX_BYTES: u64 = 3 * 1024 * 1024;

re_static!(pub PAGE_UNSAFE, r"[^A-Za-z0-9._()-]+");
re_static!(pub HEADING_END, r"\s+#+\s*$");

/// The language of a code file that is not read.
fn unsupported(ext: &str) -> Option<&'static str> {
    Some(match ext {
        ".pyc" | ".pyo" => "Python bytecode",
        ".bat" | ".cmd" => "Batch",
        ".sh" | ".bash" => "Shell",
        ".qml" => "QML",
        ".vbs" => "VBScript",
        ".vb" => "VB.NET",
        ".sql" => "SQL",
        ".java" => "Java",
        ".kt" => "Kotlin",
        ".go" => "Go",
        ".rs" => "Rust",
        ".fs" => "F#",
        ".m" => "Objective-C / MATLAB",
        ".mm" => "Objective-C++",
        ".lua" => "Lua",
        ".rb" => "Ruby",
        ".php" => "PHP",
        ".pl" => "Perl",
        ".swift" => "Swift",
        ".r" => "R",
        ".scala" => "Scala",
        ".groovy" => "Groovy",
        ".asm" | ".s" => "Assembly",
        ".cu" => "CUDA",
        ".cl" => "OpenCL",
        ".glsl" | ".frag" | ".vert" => "GLSL",
        ".hlsl" => "HLSL",
        ".ipynb" => "Jupyter notebook",
        ".awk" => "awk",
        ".psd1" => "PowerShell data",
        _ => return None,
    })
}

// ---- targets

/// One source tree of a target.
#[derive(Debug, Clone, Default)]
pub struct TreeCfg {
    pub alias: String,
    pub label: String,
    pub src: String,
    pub kb_path: String,
    pub depth: i64,
    pub exclude: Vec<String>,
}

/// One project/sub to build.
#[derive(Debug, Clone, Default)]
pub struct SubCfg {
    pub project: String,
    pub sub: String,
    pub title: String,
    pub trees: Vec<TreeCfg>,
    pub aliases: Map<String, Value>,
    pub strip_prefixes: Vec<Value>,
}

impl SubCfg {
    pub fn tag(&self) -> String {
        format!("{}/{}", self.project, self.sub)
    }

    /// An entry of `"subs"` in a targets file.
    pub fn from_json(v: &Value) -> Result<SubCfg, QErr> {
        let need = |v: &Value, key: &str, what: &str| match v.get(key).and_then(Value::as_str) {
            Some(s) => Ok(s.to_owned()),
            None => Err(input_error(&format!("{what} needs a text \"{key}\"; fix the targets file"))),
        };
        let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
        let project = need(v, "project", "an entry of \"subs\"")?;
        let sub = need(v, "sub", "an entry of \"subs\"")?;
        let Some(list) = v.get("trees").and_then(Value::as_array) else {
            return Err(input_error(&format!("{project}/{sub} needs a \"trees\" list; fix the targets file")));
        };
        let mut trees = Vec::new();
        for t in list {
            let depth = match t.get("module_depth") {
                None => Some(1),
                Some(Value::String(s)) => qlib::text::py_int(s),
                Some(n) => n.as_i64().or_else(|| n.as_f64().map(|x| x as i64)),
            };
            let exclude = t.get("exclude").and_then(Value::as_array);
            trees.push(TreeCfg {
                alias: text(t, "alias"),
                label: need(t, "label", "a source tree")?,
                src: need(t, "src", "a source tree")?,
                kb_path: text(t, "kb_path"),
                depth: depth.ok_or_else(|| input_error("\"module_depth\" must be a number; fix the targets file"))?,
                exclude: exclude.into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect(),
            });
        }
        let title = v.get("title").and_then(Value::as_str).map_or_else(|| format!("{project}/{sub}"), str::to_owned);
        Ok(SubCfg {
            title,
            trees,
            aliases: v.get("aliases").and_then(Value::as_object).cloned().unwrap_or_default(),
            strip_prefixes: v.get("strip_prefixes").and_then(Value::as_array).cloned().unwrap_or_default(),
            project,
            sub,
        })
    }
}

// ---- index

/// A source tree with its counts.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    pub alias: String,
    pub label: String,
    pub src: String,
    pub kb_path: String,
    pub code_files: usize,
    pub symbols: usize,
    pub unsupported_files: usize,
    pub other_files: usize,
    pub excluded_files: usize,
}

#[derive(Debug, Clone, Default)]
pub struct File {
    pub tree: String,
    pub rel: String,
    /// `cpp`, `cs`, …, `other:.txt`, `unsupported:Shell`.
    pub lang: String,
    pub lines: usize,
    pub module: String,
    /// `ok`, `partial`, `large`, `binary`, `unsupported`, `other`.
    pub status: String,
    pub symbols: Vec<Sym>,
    pub encoding: Option<&'static str>,
    pub sha: Option<String>,
    pub page: String,
    pub anchor: String,
    pub facts: Facts,
}

impl File {
    /// Path as the pages show it.
    pub fn path(&self) -> String {
        format!("{}{}", self.tree, self.rel)
    }

    /// Was the file parsed?
    pub fn parsed(&self) -> bool {
        matches!(self.status.as_str(), "ok" | "partial")
    }

    /// Does it have a heading on a module page?
    pub fn on_page(&self) -> bool {
        !matches!(self.status.as_str(), "unsupported" | "other")
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        for (k, v) in [
            ("tree", &self.tree),
            ("rel", &self.rel),
            ("lang", &self.lang),
            ("module", &self.module),
            ("status", &self.status),
            ("page", &self.page),
            ("anchor", &self.anchor),
        ] {
            m.insert(k.into(), v.as_str().into());
        }
        m.insert("lines".into(), self.lines.into());
        m.insert("symbols".into(), self.symbols.iter().map(Sym::to_json).collect());
        if let Some(e) = self.encoding {
            m.insert("encoding".into(), e.into());
        }
        if let Some(s) = &self.sha {
            m.insert("sha".into(), s.as_str().into());
        }
        Value::Object(m)
    }

    fn from_json(v: &Value) -> Option<File> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        Some(File {
            tree: text("tree")?,
            rel: text("rel")?,
            lang: text("lang")?,
            lines: number(v, "lines")?,
            module: text("module")?,
            status: text("status")?,
            symbols: v.get("symbols")?.as_array()?.iter().map(Sym::from_json).collect::<Option<_>>()?,
            encoding: None,
            sha: text("sha"),
            page: text("page")?,
            anchor: text("anchor")?,
            facts: Facts::default(),
        })
    }
}

pub fn number(v: &Value, key: &str) -> Option<usize> {
    usize::try_from(v.get(key)?.as_u64()?).ok()
}

/// A code language that is not read: its files.
#[derive(Debug, Clone, Default)]
pub struct Unread {
    pub files: usize,
    pub ext: std::collections::BTreeSet<String>,
    pub dirs: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    /// Language key → files, symbols.
    pub lang: BTreeMap<&'static str, (usize, usize)>,
    /// In the order of the first file.
    pub unsupported: Vec<(&'static str, Unread)>,
    pub other: BTreeMap<String, usize>,
    pub excluded: usize,
    pub partial: Vec<String>,
    pub binary_or_large: Vec<String>,
}

impl Stats {
    pub fn lang_json(&self) -> Value {
        self.lang.iter().map(|(k, v)| ((*k).to_owned(), obj! {"files" => v.0, "symbols" => v.1})).collect()
    }

    fn to_json(&self) -> Value {
        let unsupported: Map<String, Value> = self
            .unsupported
            .iter()
            .map(|(k, u)| {
                let ext: Value = u.ext.iter().cloned().collect();
                let dirs: Value = u.dirs.iter().map(|(d, n)| (d.clone(), Value::from(*n))).collect();
                ((*k).to_owned(), obj! {"files" => u.files, "ext" => ext, "dirs" => dirs})
            })
            .collect();
        let other: Value = self.other.iter().map(|(k, n)| (k.clone(), Value::from(*n))).collect();
        obj! {
            "lang" => self.lang_json(), "unsupported" => unsupported, "other" => other, "excluded" => self.excluded,
            "partial" => self.partial.clone(), "binary_or_large" => self.binary_or_large.clone(),
        }
    }
}

/// Files by key (`<alias><path in the tree>`), in the order they were found.
#[derive(Debug, Clone, Default)]
pub struct Files {
    list: Vec<(String, File)>,
    at: HashMap<String, usize>,
}

impl Files {
    fn insert(&mut self, key: String, f: File) {
        match self.at.get(&key).and_then(|k| self.list.get_mut(*k)) {
            Some(slot) => slot.1 = f,
            None => {
                self.at.insert(key.clone(), self.list.len());
                self.list.push((key, f));
            }
        }
    }

    pub fn get(&self, key: &str) -> Option<&File> {
        self.at.get(key).and_then(|k| self.list.get(*k)).map(|x| &x.1)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut File> {
        self.at.get(key).and_then(|k| self.list.get_mut(*k)).map(|x| &mut x.1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &File)> {
        self.list.iter().map(|(k, f)| (k.as_str(), f))
    }

    /// By key, without regard to case.
    pub fn sorted(&self) -> Vec<(&str, &File)> {
        let mut all: Vec<_> = self.iter().collect();
        all.sort_by_cached_key(|(k, _)| (casefold(k), (*k).to_owned()));
        all
    }

    /// The files of every module page, sorted by key.
    pub fn pages(&self) -> BTreeMap<&str, Vec<(&str, &File)>> {
        let mut pages: BTreeMap<&str, Vec<(&str, &File)>> = BTreeMap::new();
        for (k, f) in self.sorted().into_iter().filter(|(_, f)| f.on_page()) {
            pages.entry(f.page.as_str()).or_default().push((k, f));
        }
        pages
    }
}

#[derive(Debug, Clone, Default)]
pub struct Index {
    pub generator: String,
    pub project: String,
    pub sub: String,
    pub title: String,
    pub trees: Vec<Tree>,
    pub aliases: Map<String, Value>,
    pub strip_prefixes: Vec<Value>,
    pub stats: Stats,
    pub files: Files,
}

impl Index {
    pub fn to_json(&self) -> Value {
        let trees: Vec<Value> = self
            .trees
            .iter()
            .map(|t| {
                obj! {
                    "alias" => t.alias.as_str(), "label" => t.label.as_str(), "src" => t.src.as_str(),
                    "kb_path" => t.kb_path.as_str(), "code_files" => t.code_files, "symbols" => t.symbols,
                    "unsupported_files" => t.unsupported_files, "other_files" => t.other_files,
                    "excluded_files" => t.excluded_files,
                }
            })
            .collect();
        let files: Value = self.files.iter().map(|(k, f)| (k.to_owned(), f.to_json())).collect();
        obj! {
            "format" => FORMAT, "generator" => self.generator.as_str(), "project" => self.project.as_str(),
            "sub" => self.sub.as_str(), "title" => self.title.as_str(), "trees" => trees,
            "aliases" => self.aliases.clone(), "strip_prefixes" => self.strip_prefixes.clone(),
            "stats" => self.stats.to_json(), "files" => files,
        }
    }

    /// Read an index file. The statistics are not needed again and stay empty.
    pub fn load(path: &str) -> Result<Index, QErr> {
        let v = qlib::pyjson::load_file(Path::new(path))
            .map_err(|e| QErr::failed(format!("the index {path} cannot be read: {}", e.msg)))?;
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(input_error(&format!("unknown index format in {path}")));
        }
        Index::from_json(&v).ok_or_else(|| QErr::failed(format!("the index {path} is not complete; build it again")))
    }

    fn from_json(v: &Value) -> Option<Index> {
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let mut ix = Index {
            generator: text(v, "generator")?,
            project: text(v, "project")?,
            sub: text(v, "sub")?,
            title: text(v, "title")?,
            aliases: v.get("aliases").and_then(Value::as_object).cloned().unwrap_or_default(),
            strip_prefixes: v.get("strip_prefixes").and_then(Value::as_array).cloned().unwrap_or_default(),
            ..Index::default()
        };
        for t in v.get("trees")?.as_array()? {
            ix.trees.push(Tree {
                alias: text(t, "alias")?,
                label: text(t, "label")?,
                src: text(t, "src")?,
                kb_path: text(t, "kb_path")?,
                ..Tree::default()
            });
        }
        for (k, f) in v.get("files")?.as_object()? {
            ix.files.insert(k.clone(), File::from_json(f)?);
        }
        Some(ix)
    }
}

// ---- pages and anchors

/// Text of a table cell or code span.
pub fn esc(s: &str) -> String {
    s.replace('|', "\\|").replace('`', "'")
}

pub fn file_heading(f: &File) -> String {
    format!("`{}`", esc(&f.path()))
}

pub fn page_title(title: &str, first: &File) -> String {
    let module = if first.module != "(root)" { first.path_of_module() } else { format!("{}(root)", first.tree) };
    format!("Code map — {title} · {module}")
}

impl File {
    fn path_of_module(&self) -> String {
        format!("{}{}", self.tree, self.module)
    }
}

/// `src/app/x.cs` → `src/app` cut to `depth` folders.
fn module_of(rel: &str, depth: i64) -> String {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    if parts.is_empty() {
        return "(root)".into();
    }
    let keep = if depth >= 0 {
        usize::try_from(depth).unwrap_or(usize::MAX)
    } else {
        parts.len().saturating_sub(usize::try_from(depth.unsigned_abs()).unwrap_or(usize::MAX))
    };
    parts.truncate(keep);
    parts.join("/")
}

fn page_name(alias: &str, module: &str) -> String {
    let mut base = String::new();
    if !alias.is_empty() {
        base = format!("{}--", alias.trim_end_matches('/'));
    }
    base += &if module == "(root)" { "root".to_owned() } else { module.replace('/', "--") };
    let base = base.replace(' ', "_");
    let safe = PAGE_UNSAFE.get().and_then(|r| r.sub("_", &base, 0).ok()).unwrap_or(base);
    safe + ".md"
}

/// The heading anchor of the KB engine: letters, digits, `_`, `-`; a space becomes `-`.
pub fn slug(text: &str) -> String {
    casefold(text).chars().filter(|c| is_word(*c) || matches!(c, '-' | ' ')).collect::<String>().replace(' ', "-")
}

/// The anchor of every heading of a page, in order; a repeated one gets `-1`, `-2`, …
pub fn anchors(headings: &[String]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for h in headings {
        let h = HEADING_END.get().and_then(|r| r.sub("", h, 0).ok()).unwrap_or_default();
        let base = slug(strip(&h));
        let n = seen.entry(base.clone()).or_default();
        out.push(if *n == 0 { base } else { format!("{base}-{n}") });
        *n += 1;
    }
    out
}

/// The page title counts first, then the file headings in the order of the page.
fn assign_anchors(files: &mut Files, title: &str) {
    let mut found: Vec<(String, String)> = Vec::new();
    for list in files.pages().values() {
        let mut heads: Vec<String> = list.first().map(|(_, f)| page_title(title, f)).into_iter().collect();
        heads.extend(list.iter().map(|(_, f)| file_heading(f)));
        found.extend(list.iter().map(|(k, _)| (*k).to_owned()).zip(anchors(&heads).into_iter().skip(1)));
    }
    for (k, a) in found {
        if let Some(f) = files.get_mut(&k) {
            f.anchor = a;
        }
    }
}

// ---- scan

/// `os.path.splitext(name)[1].lower()`.
fn extension(rel: &str) -> String {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let body = name.trim_start_matches('.');
    body.rfind('.').map_or_else(String::new, |k| from(body, k).to_lowercase())
}

enum Class {
    Code(Lang),
    Unsupported(&'static str),
    Other(String),
}

/// A Qt Linguist `.ts` file is XML, not TypeScript.
fn is_linguist(full: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    if std::fs::File::open(full).and_then(|f| f.take(512).read_to_end(&mut head)).is_err() {
        return false;
    }
    let skip = head.iter().take_while(|b| matches!(b, 0xef | 0xbb | 0xbf)).count();
    let body = head.get(skip..).unwrap_or(&[]);
    let skip = body.iter().take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)).count();
    let body = body.get(skip..).unwrap_or(&[]);
    body.starts_with(b"<?xml") || body.starts_with(b"<!DOCTYPE TS") || body.windows(4).any(|w| w == b"<TS ")
}

fn classify(rel: &str, full: &Path) -> Class {
    let ext = extension(rel);
    if let Some(lang) = Lang::of_extension(&ext) {
        if ext == ".ts" && is_linguist(full) {
            return Class::Other("Qt Linguist .ts (XML)".into());
        }
        return Class::Code(lang);
    }
    match unsupported(&ext) {
        Some(what) => Class::Unsupported(what),
        None => Class::Other(if ext.is_empty() { "(no ext)".into() } else { ext }),
    }
}

fn excluded(rel: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| {
        fnmatchcase(rel, p) || p.strip_suffix("**").is_some_and(|dir| dir.ends_with('/') && format!("{rel}/").starts_with(dir))
    })
}

/// First line of the comment right above each symbol.
fn attach_docs(syms: &mut [Sym], lines: &[&str], lang: Lang) {
    let hash = matches!(lang, Lang::Py | Lang::Ps1);
    for s in syms {
        let above = lines.iter().take(s.begin.saturating_sub(1)).rev();
        let n = above
            .take_while(|l| {
                let t = strip(l);
                if hash { t.starts_with('#') } else { t.starts_with(['*']) || t.starts_with("//") || t.starts_with("/*") || t.ends_with("*/") }
            })
            .count();
        s.doc = if n > 0 { Some(s.begin - n) } else { None };
    }
}

/// What changed since the previous index: keys of code files.
#[derive(Debug, Default)]
pub struct Track {
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: usize,
    pub unchanged: usize,
}

pub struct BuildOpts<'a> {
    /// Folder that `src` is relative to.
    pub workspace: &'a Path,
    /// Files of the previous index; a file with the same SHA-256 keeps its symbols.
    pub prev: Option<&'a Map<String, Value>>,
    /// Parse every file again.
    pub full: bool,
    /// Also read imports and routes.
    pub facts: bool,
}

/// The folder of a tree.
pub fn tree_root(workspace: &Path, src: &str) -> PathBuf {
    PathBuf::from(qlib::fs::normpath(&workspace.join(src).to_string_lossy()))
}

/// The files of a tree: path in the tree with `/`, and full path; sorted without regard to case.
fn list_files(root: &Path) -> Result<Vec<(String, PathBuf)>, QErr> {
    let mut all = Vec::new();
    qlib::fs::walk(root, &mut |w| all.extend(w.files.iter().map(|n| w.dir.join(n))));
    let mut out = Vec::new();
    for full in all {
        let rel = full.strip_prefix(root).unwrap_or(&full).to_string_lossy().replace('\\', "/");
        out.push((rel, full));
    }
    out.sort_by_cached_key(|(rel, _)| (casefold(rel), rel.clone()));
    Ok(out)
}

fn sha_of(v: Option<&Value>) -> Option<&Value> {
    v.and_then(|f| f.get("sha")).filter(|s| truthy(s))
}

/// The stored parse result of an unchanged file, when it can be used again.
fn stored(old: &Value, lang: Lang) -> Option<(Vec<Sym>, bool, usize)> {
    let status = old.get("status")?.as_str()?;
    if !matches!(status, "ok" | "partial") || old.get("lang")?.as_str()? != lang.key() {
        return None;
    }
    let syms = old.get("symbols")?.as_array()?.iter().map(Sym::from_json).collect::<Option<_>>()?;
    Some((syms, status == "partial", number(old, "lines")?))
}

/// Scan the trees of one project/sub.
pub fn build(cfg: &SubCfg, o: &BuildOpts<'_>) -> Result<(Index, Track), QErr> {
    let mut ix = Index {
        generator: GENERATOR.into(),
        project: cfg.project.clone(),
        sub: cfg.sub.clone(),
        title: cfg.title.clone(),
        aliases: cfg.aliases.clone(),
        strip_prefixes: cfg.strip_prefixes.clone(),
        ..Index::default()
    };
    let mut track = Track::default();
    for t in &cfg.trees {
        scan_tree(t, o, &mut ix, &mut track)?;
    }
    let known = |k: &str| ix.files.get(k).is_some_and(|f| f.sha.is_some());
    track.removed = o.prev.into_iter().flatten().filter(|(k, f)| sha_of(Some(f)).is_some() && !known(k)).count();
    for (_, f) in &mut ix.files.list {
        f.page = page_name(&f.tree, &f.module);
    }
    assign_anchors(&mut ix.files, &cfg.title);
    Ok((ix, track))
}

fn scan_tree(t: &TreeCfg, o: &BuildOpts<'_>, ix: &mut Index, track: &mut Track) -> Result<(), QErr> {
    let root = tree_root(o.workspace, &t.src);
    if !root.is_dir() {
        return Err(input_error(&format!(
            "source tree not found: {}; check the src path and --root (the folder it is relative to)",
            t.src
        )));
    }
    let mut sum = Tree {
        alias: t.alias.clone(),
        label: t.label.clone(),
        src: t.src.replace('\\', "/"),
        kb_path: t.kb_path.clone(),
        ..Tree::default()
    };
    let stats = &mut ix.stats;
    for (rel, full) in list_files(&root)? {
        if excluded(&rel, &t.exclude) {
            stats.excluded += 1;
            sum.excluded_files += 1;
            continue;
        }
        let key = format!("{}{rel}", t.alias);
        let module = module_of(&rel, t.depth);
        let mut f = File { tree: t.alias.clone(), module, ..File::default() };
        let class = classify(&rel, &full);
        f.rel = rel;
        let lang = match class {
            Class::Code(lang) => lang,
            Class::Other(what) => {
                sum.other_files += 1;
                f.lang = format!("other:{what}");
                f.status = "other".into();
                *stats.other.entry(what).or_default() += 1;
                ix.files.insert(key, f);
                continue;
            }
            Class::Unsupported(what) => {
                if !stats.unsupported.iter().any(|u| u.0 == what) {
                    stats.unsupported.push((what, Unread::default()));
                }
                if let Some((_, u)) = stats.unsupported.iter_mut().find(|u| u.0 == what) {
                    u.files += 1;
                    u.ext.insert(extension(&f.rel));
                    *u.dirs.entry(f.path_of_module()).or_default() += 1;
                }
                sum.unsupported_files += 1;
                f.lang = format!("unsupported:{what}");
                f.status = "unsupported".into();
                ix.files.insert(key, f);
                continue;
            }
        };
        f.lang = lang.key().into();
        let failed = |e: std::io::Error| QErr::failed(format!("cannot read {}: {e}", full.display()));
        if std::fs::metadata(&full).map_err(failed)?.len() > MAX_BYTES {
            f.status = "large".into();
            stats.binary_or_large.push(key.clone());
            ix.files.insert(key, f);
            continue;
        }
        let data = std::fs::read(&full).map_err(failed)?;
        let sha = qlib::hash::sha256_hex(&data);
        let (text, encoding) = decode(&data);
        let mut old = o.prev.and_then(|p| p.get(&key));
        match sha_of(old) {
            None => {
                track.added.push(key.clone());
                old = None;
            }
            Some(s) if s.as_str() != Some(&sha) => {
                track.changed.push(key.clone());
                old = None;
            }
            Some(_) => track.unchanged += 1,
        }
        f.sha = Some(sha);
        let Some(text) = text else {
            f.status = "binary".into();
            stats.binary_or_large.push(key.clone());
            ix.files.insert(key, f);
            continue;
        };
        let (syms, partial, lines) = match old.filter(|_| !o.full).and_then(|v| stored(v, lang)) {
            Some(kept) => kept,
            None => {
                let (mut syms, partial) = parse_file(&text, lang);
                attach_docs(&mut syms, &text.split('\n').collect::<Vec<_>>(), lang);
                (syms, partial, blank_lines(&text))
            }
        };
        if partial {
            stats.partial.push(key.clone());
        }
        let l = stats.lang.entry(lang.key()).or_default();
        l.0 += 1;
        l.1 += syms.len();
        sum.code_files += 1;
        sum.symbols += syms.len();
        f.lines = lines;
        f.status = if partial { "partial" } else { "ok" }.into();
        f.symbols = syms;
        f.encoding = Some(encoding);
        if o.facts {
            f.facts = facts::extract(&text, lang);
        }
        ix.files.insert(key, f);
    }
    ix.trees.push(sum);
    Ok(())
}

// ---- self-check

/// Symbols whose name stands on their line.
#[derive(Debug, Clone, Default)]
pub struct Check {
    pub total: usize,
    pub ok: usize,
    pub bad: Vec<String>,
}

impl Check {
    pub fn to_json(&self) -> Value {
        obj! {"total" => self.total, "ok" => self.ok, "bad_sample" => self.bad.clone()}
    }
}

/// Last part of a qualified name.
pub fn last_part(q: &str) -> &str {
    let a = q.rfind("::").map_or(0, |k| k + 2);
    let b = q.rfind('.').map_or(0, |k| k + 1);
    from(q, a.max(b))
}

fn is_name_char(c: char) -> bool {
    c == '$' || is_word(c)
}

/// Does `name` stand in `line` as a whole word?
fn on_line(line: &str, name: &str) -> bool {
    (0..=line.len()).any(|k| {
        line.is_char_boundary(k)
            && from(line, k).starts_with(name)
            && !line.get(..k).and_then(|l| l.chars().last()).is_some_and(is_name_char)
            && !from(line, k + name.len()).chars().next().is_some_and(is_name_char)
    })
}

/// Read the sources again: `roots` = folder of each tree by its alias.
pub fn check(ix: &Index, roots: &HashMap<String, PathBuf>) -> Result<Check, QErr> {
    let mut r = Check::default();
    for (key, f) in ix.files.iter().filter(|(_, f)| !f.symbols.is_empty()) {
        let Some(root) = roots.get(&f.tree) else {
            return Err(QErr::failed(format!("the index has no source tree with the alias '{}'", f.tree)));
        };
        let path = root.join(&f.rel);
        let data = std::fs::read(&path).map_err(|e| QErr::failed(format!("cannot read {}: {e}", path.display())))?;
        let (Some(text), _) = decode(&data) else { continue };
        let lines: Vec<&str> = text.split('\n').collect();
        for s in &f.symbols {
            r.total += 1;
            let name =
                if s.name.contains("operator") { "operator" } else { last_part(&s.name).trim_start_matches(['~', '#']) };
            let line = s.line.checked_sub(1).and_then(|k| lines.get(k)).copied().unwrap_or("");
            if s.begin <= s.line && s.line <= s.end && on_line(line, name) {
                r.ok += 1;
            } else if r.bad.len() < 20 {
                r.bad.push(format!("{key}:{} {}", s.line, s.name));
            }
        }
    }
    Ok(r)
}

/// The folders of the trees, by alias.
pub fn roots<'a>(trees: impl Iterator<Item = (&'a str, &'a str)>, workspace: &Path) -> HashMap<String, PathBuf> {
    trees.map(|(alias, src)| (alias.to_owned(), tree_root(workspace, src))).collect()
}

/// Innermost symbol that holds the line; the comment right above it counts.
pub fn containing(f: &File, line: i64) -> Option<usize> {
    let line = usize::try_from(line).ok()?;
    let mut best: Option<(usize, &Sym)> = None;
    for (k, s) in f.symbols.iter().enumerate() {
        let inside = s.first_line() <= line && line <= s.end;
        if inside && best.is_none_or(|(_, b)| (s.begin, Reverse(s.end)) > (b.begin, Reverse(b.end))) {
            best = Some((k, s));
        }
    }
    best.map(|x| x.0)
}

/// `text[:cap - 1].rstrip() + "…"` when the text is longer than `cap`.
pub fn cap(text: &str, cap: usize) -> String {
    if qlib::text::len(text) <= cap {
        return text.to_owned();
    }
    let end = text.char_indices().nth(cap - 1).map_or(text.len(), |x| x.0);
    format!("{}…", rstrip(text.get(..end).unwrap_or(text)))
}

/// Drive letters end a base name too on Windows.
pub fn base_name(path: &str) -> &str {
    let cut = |b: u8| b == b'/' || (cfg!(windows) && (b == b'\\' || b == b':'));
    let k = (0..path.len()).rev().find(|k| byte(path, *k).is_some_and(cut)).map_or(0, |k| k + 1);
    from(path, k)
}
