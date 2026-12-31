//! Port of plugins/q-kb/scripts/codemap.py @5d889a13e7cf: an offline code map for a knowledge base.
//!
//! Reads source trees (read-only) and writes per project/sub: `code-map/INDEX.md`, a page per module, `SYMBOLS.md`,
//! `symbols.json` (flat list for link rewriting) and `_index/<project>.<sub>.symbols.json` for `lookup` / `resolve`.
//! C, C++, Qt, C#, Python, TypeScript, JavaScript, PowerShell, Rust and Go (the last two are new, not in the script) are
//! read by static scan: names and lines are candidates. Other code files are listed, never guessed. No literal content reaches the output.

mod blank;
pub mod calls;
mod cfamily;
mod facts;
mod golang;
mod index;
mod jvm;
mod locals;
mod lookup;
pub mod objects;
mod pages;
mod php;
mod powershell;
mod pyast;
mod pylex;
mod python;
mod pyunparse;
mod rustlang;
mod scan;
mod templates;
#[cfg(test)]
mod tests;
mod util;
mod worksheet;

use index::{BuildOpts, Index, SubCfg, Track, TreeCfg};
use lookup::{Loaded, Query};
use pages::{plain, write_text};
use qlib::args::{Args, Opt, Spec, parse};
use qlib::err::QErr;
use qlib::obj;
use qlib::out::line;
use qlib::pyjson::{Map, Opts, Value, dumps, load_file_sig, loads, repr};
use qlib::text::{len, slice, strip};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use worksheet::Worksheet;

const SIG_MAX: usize = 200;
const MAX_SCREEN_LINES: usize = 40;
const MAX_SCREEN_CHARS: usize = 30_000;
const CHANGED_PATHS_MAX: usize = 50;
/// The parsers recurse as deep as the code nests.
pub const STACK: usize = 256 * 1024 * 1024;

/// A language that is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Cpp,
    Cs,
    Py,
    Js,
    Ps1,
    Rust,
    Go,
    Java,
    Kt,
    Php,
}

impl Lang {
    pub fn of_extension(ext: &str) -> Option<Lang> {
        Some(match ext {
            ".c" | ".cc" | ".cpp" | ".cxx" | ".h" | ".hh" | ".hpp" | ".hxx" | ".inl" | ".ipp" => Lang::Cpp,
            ".cs" => Lang::Cs,
            ".py" | ".pyw" => Lang::Py,
            ".ts" | ".tsx" | ".js" | ".jsx" | ".mjs" | ".cjs" | ".mts" | ".cts" | ".qs" => Lang::Js,
            ".ps1" | ".psm1" => Lang::Ps1,
            ".rs" => Lang::Rust,
            ".go" => Lang::Go,
            ".java" => Lang::Java,
            ".kt" | ".kts" => Lang::Kt,
            ".php" => Lang::Php,
            _ => return None,
        })
    }

    pub fn of_key(key: &str) -> Option<Lang> {
        [Lang::Cpp, Lang::Cs, Lang::Py, Lang::Js, Lang::Ps1, Lang::Rust, Lang::Go, Lang::Java, Lang::Kt, Lang::Php].into_iter().find(|l| l.key() == key)
    }

    /// Java and Kotlin call each other.
    pub fn family(self) -> Lang {
        if self == Lang::Kt { Lang::Java } else { self }
    }

    pub fn key(self) -> &'static str {
        match self {
            Lang::Cpp => "cpp",
            Lang::Cs => "cs",
            Lang::Py => "py",
            Lang::Js => "js",
            Lang::Ps1 => "ps1",
            Lang::Rust => "rs",
            Lang::Go => "go",
            Lang::Java => "java",
            Lang::Kt => "kt",
            Lang::Php => "php",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Lang::Cpp => "C/C++",
            Lang::Cs => "C#",
            Lang::Py => "Python",
            Lang::Js => "TS/JS",
            Lang::Ps1 => "PowerShell",
            Lang::Rust => "Rust",
            Lang::Go => "Go",
            Lang::Java => "Java",
            Lang::Kt => "Kotlin",
            Lang::Php => "PHP",
        }
    }
}

/// A class, function, constant, … of a source file. Lines start at 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sym {
    /// With its classes and namespaces.
    pub name: String,
    pub kind: Cow<'static, str>,
    /// The line of the name.
    pub line: usize,
    pub begin: usize,
    pub end: usize,
    pub sig: String,
    /// First line of the comment right above.
    pub doc: Option<usize>,
}

impl Sym {
    fn new(name: &str, kind: &'static str, line: usize, begin: usize, end: usize, sig: String) -> Sym {
        Sym { name: name.to_owned(), kind: Cow::Borrowed(kind), line, begin, end, sig, doc: None }
    }

    /// First line, the comment included.
    fn first_line(&self) -> usize {
        self.doc.unwrap_or(self.begin)
    }

    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), self.name.as_str().into());
        m.insert("kind".into(), (&*self.kind).into());
        m.insert("sig".into(), self.sig.as_str().into());
        for (k, n) in [("line", Some(self.line)), ("begin", Some(self.begin)), ("end", Some(self.end)), ("doc", self.doc)] {
            if let Some(n) = n {
                m.insert(k.into(), n.into());
            }
        }
        Value::Object(m)
    }

    fn from_json(v: &Value) -> Option<Sym> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        Some(Sym {
            name: text("name")?,
            kind: Cow::Owned(text("kind")?),
            line: index::number(v, "line")?,
            begin: index::number(v, "begin")?,
            end: index::number(v, "end")?,
            sig: text("sig")?,
            doc: index::number(v, "doc"),
        })
    }
}

/// Imports and routes of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Facts {
    imports: BTreeSet<String>,
    routes: BTreeSet<String>,
}

/// `"   "` → `"…"`, for the three kinds of quotes.
fn empty_literals(s: &str) -> String {
    let mut s = s.to_owned();
    for q in ['"', '\'', '`'] {
        if !s.contains(q) {
            continue;
        }
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some((before, after)) = rest.split_once(q) {
            out.push_str(before);
            out.push(q);
            rest = after;
            if let Some(next) = qlib::text::lstrip(after).strip_prefix(q) {
                out.push('…');
                out.push(q);
                rest = next;
            }
        }
        out.push_str(rest);
        s = out;
    }
    s
}

/// A signature on one line, at most 200 characters.
fn clean_sig(s: &str) -> String {
    let s = util::one_space(&empty_literals(s));
    index::cap(&strip(&s).replace(" ,", ",").replace("( ", "(").replace(" )", ")"), SIG_MAX)
}

/// Number of lines; a line end at the end of the text does not start another one.
fn blank_lines(text: &str) -> usize {
    text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
}

/// The symbols by line, and true when the file was read only in part.
fn parse_file(text: &str, lang: Lang) -> (Vec<Sym>, bool) {
    let (mut syms, partial) = match lang {
        Lang::Py => python::symbols(text),
        Lang::Ps1 => powershell::symbols(text),
        Lang::Rust => rustlang::symbols(text),
        Lang::Go => golang::symbols(text),
        Lang::Java | Lang::Kt | Lang::Php => {
            let s = objects::scan(text, lang);
            (s.syms, s.partial)
        }
        _ => cfamily::symbols(text, lang).unwrap_or_else(|| (Vec::new(), true)),
    };
    syms.sort_by(|a, b| (a.line, a.begin, b.end, &a.name).cmp(&(b.line, b.begin, a.end, &b.name)));
    (syms, partial)
}

/// Wrong input: the message says what to fix. Exit 2.
fn input_error(msg: &str) -> QErr {
    QErr::code(2, format!("ERROR: {msg}"))
}

// ---- command line

const TARGET: [Opt; 13] = [
    Opt::value("targets").help("targets file, or a kb.config.json with a \"codemap\" key"),
    Opt::value("project"),
    Opt::value("sub"),
    Opt::value("src").help("source tree, relative to --root"),
    Opt::value("label"),
    Opt::value("kb-path").help("where the KB keeps a copy of this tree, e.g. src/<name>/"),
    Opt::value("alias").help("prefix that tells this tree apart from the others in refs"),
    Opt::value("module-depth").int(),
    Opt::append("exclude").help("glob of files to leave out (third-party, generated); repeatable"),
    Opt::value("title"),
    Opt::value("root").help("folder the --src paths are relative to (default: the current folder)"),
    Opt::append("only").help("build only this project/sub; repeatable"),
    Opt::flag("json").help("the result as JSON instead of the short summary"),
];

/// The target options, then `extra`.
const fn with_target<const N: usize>(extra: &[Opt]) -> [Opt; N] {
    let mut out = [Opt::flag("json"); N];
    let (mut a, mut b): (&[Opt], &[Opt]) = (&TARGET, extra);
    let mut rest: &mut [Opt] = &mut out;
    while let Some((slot, tail)) = rest.split_first_mut() {
        if let Some((o, more)) = a.split_first() {
            *slot = *o;
            a = more;
        } else if let Some((o, more)) = b.split_first() {
            *slot = *o;
            b = more;
        }
        rest = tail;
    }
    out
}

static BUILD_OPTS: [Opt; 18] = with_target(&[
    Opt::value("out"),
    Opt::value("summary").help("also write the result to this JSON file"),
    Opt::flag("full").help("parse every file again (ignore the stored fingerprints)"),
    Opt::value("descriptions").help("worksheet with descriptions to show on the pages"),
    Opt::flag("strict-descriptions").help("exit 1 when a description is stale or unknown"),
]);
static WORKSHEET_OPTS: [Opt; 15] = with_target(&[
    Opt::value("out").help("the worksheet to write"),
    Opt::value("merge").help("carry descriptions of unchanged files over from this worksheet"),
]);
static LOOKUP_OPTS: [Opt; 5] =
    [Opt::value("index"), Opt::value("ref"), Opt::append("alias"), Opt::append("hint"), Opt::append("base")];
static RESOLVE_OPTS: [Opt; 3] = [Opt::value("index-dir"), Opt::value("in"), Opt::value("out")];
static EXPORT_OPTS: [Opt; 2] = [Opt::value("index"), Opt::value("out")];
static CHECK_OPTS: [Opt; 2] = [Opt::value("index"), Opt::value("root")];

const USAGE: &str = "usage: q kb codemap build|worksheet|lookup|resolve|export|check [options]
Offline code map for a knowledge base; `q kb codemap <command> --help` lists the options.
  build      write code-map/, symbols.json and the index of the source trees
  worksheet  facts per file as JSON, for a model to add descriptions
  lookup     the symbol that holds a path:line
  resolve    the same for a JSON-lines file of references
  export     the flat symbol list again from an index
  check      self-check: every symbol name stands on its line
";

/// `q kb codemap …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let bad = |msg: String| QErr::usage(format!("q kb codemap: {msg}"));
    let Some((cmd, rest)) = argv.split_first() else {
        return Err(bad("the following arguments are required: cmd".into()));
    };
    type Run = fn(&Args) -> Result<i32, QErr>;
    let (spec, required, run): (Spec, &[&str], Run) = match cmd.as_str() {
        "build" => (Spec::new("q kb codemap build", &BUILD_OPTS, &[]), &["out"], cmd_build),
        "worksheet" => (Spec::new("q kb codemap worksheet", &WORKSHEET_OPTS, &[]), &["out"], cmd_worksheet),
        "lookup" => (Spec::new("q kb codemap lookup", &LOOKUP_OPTS, &[]), &["index", "ref"], cmd_lookup),
        "resolve" => (Spec::new("q kb codemap resolve", &RESOLVE_OPTS, &[]), &["in", "out"], cmd_resolve),
        "export" => (Spec::new("q kb codemap export", &EXPORT_OPTS, &[]), &["index", "out"], cmd_export),
        "check" => (Spec::new("q kb codemap check", &CHECK_OPTS, &[]), &["index"], cmd_check),
        "-h" | "--help" => {
            qlib::out::text(USAGE);
            return Ok(0);
        }
        other => {
            let list = "'build', 'worksheet', 'lookup', 'resolve', 'export', 'check'";
            return Err(bad(format!("argument cmd: invalid choice: '{other}' (choose from {list})")));
        }
    };
    let Some(a) = parse(&spec, rest)? else { return Ok(0) };
    let missing: Vec<String> = required.iter().filter(|k| a.value(k).is_none()).map(|k| format!("--{k}")).collect();
    if !missing.is_empty() {
        return Err(QErr::usage(format!("{}: the following arguments are required: {}", spec.prog, missing.join(", "))));
    }
    run(&a)
}

/// An option value; `None` when it is empty.
fn given<'a>(a: &'a Args, key: &str) -> Option<&'a str> {
    a.value(key).filter(|v| !v.is_empty())
}

fn workspace(a: &Args) -> Result<PathBuf, QErr> {
    match given(a, "root") {
        Some(r) => Ok(r.into()),
        None => Ok(std::env::current_dir()?),
    }
}

/// The subs to build: one tree from the command line, or the targets file.
fn targets(a: &Args) -> Result<Vec<SubCfg>, QErr> {
    if let Some(src) = given(a, "src") {
        let (Some(project), Some(sub)) = (given(a, "project"), given(a, "sub")) else {
            return Err(input_error("--src needs --project and --sub"));
        };
        let base = index::base_name(src.trim_end_matches(['/', '\\']));
        let label = given(a, "label").unwrap_or(if base.is_empty() { "src" } else { base });
        let tree = TreeCfg {
            alias: a.value("alias").unwrap_or("").into(),
            label: label.into(),
            src: src.into(),
            kb_path: a.value("kb-path").unwrap_or("").into(),
            depth: a.int("module-depth").unwrap_or(1),
            exclude: a.values("exclude").to_vec(),
        };
        let title = given(a, "title").map_or_else(|| format!("{project}/{sub}"), str::to_owned);
        return Ok(vec![SubCfg {
            project: project.into(),
            sub: sub.into(),
            title,
            trees: vec![tree],
            ..SubCfg::default()
        }]);
    }
    let path = given(a, "targets").unwrap_or("kb.config.json");
    if !Path::new(path).is_file() {
        return Err(input_error(&format!(
            "no targets: give --targets FILE, or --project P --sub S --src DIR (not found: {path})"
        )));
    }
    let data = load_file_sig(Path::new(path))
        .map_err(|e| input_error(&format!("{path} is not valid JSON ({}); fix the targets file", e.msg)))?;
    if !data.is_object() {
        return Err(input_error(&format!("{path} must hold a JSON object with a \"subs\" list; fix the targets file")));
    }
    let data = match data.get("codemap") {
        Some(c) if c.is_object() && data.get("subs").is_none() => c,
        _ => &data,
    };
    match data.get("subs").and_then(Value::as_array) {
        Some(subs) if !subs.is_empty() => subs.iter().map(SubCfg::from_json).collect(),
        _ => Err(input_error(&format!(
            "{path} has no \"subs\" list (a targets file, or a \"codemap\" object in kb.config.json)"
        ))),
    }
}

fn tags(subs: &[SubCfg]) -> String {
    subs.iter().map(SubCfg::tag).collect::<Vec<_>>().join(", ")
}

/// The targets that `--only` names.
fn selected(a: &Args) -> Result<Vec<SubCfg>, QErr> {
    let all = targets(a)?;
    let only = a.values("only");
    let subs: Vec<SubCfg> = all.iter().filter(|c| only.is_empty() || only.contains(&c.tag())).cloned().collect();
    if subs.is_empty() {
        let msg = format!("no project/sub matches --only {}; use one of: {}", only.join(", "), tags(&all));
        return Err(input_error(&msg));
    }
    Ok(subs)
}

/// A word for the command line.
fn quoted(s: &str) -> String {
    let plain = |c: char| util::is_word(c) || "@%+=:,./\\-".contains(c);
    if !s.is_empty() && s.chars().all(plain) { s.to_owned() } else { format!("\"{}\"", s.replace('"', "\\\"")) }
}

/// The target options of this run as command-line text; `only` replaces `--only`.
fn target_args(a: &Args, only: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut put = |key: &str, v: &str| out.extend([format!("--{key}"), quoted(v)]);
    if given(a, "src").is_some() {
        for key in ["project", "sub", "src", "label", "kb-path", "alias"] {
            if let Some(v) = given(a, key) {
                put(key, v);
            }
        }
        if let Some(n) = a.int("module-depth").filter(|n| *n != 1) {
            put("module-depth", &n.to_string());
        }
        for g in a.values("exclude") {
            put("exclude", g);
        }
        if let Some(t) = given(a, "title") {
            put("title", t);
        }
    } else {
        put("targets", given(a, "targets").unwrap_or("kb.config.json"));
    }
    if let Some(r) = given(a, "root") {
        put("root", r);
    }
    match only {
        Some(o) => put("only", o),
        None => a.values("only").iter().for_each(|o| put("only", o)),
    }
    out.join(" ")
}

/// Print at most 40 lines / 30,000 characters and say how to get the rest, or JSON.
fn emit(mut lines: Vec<String>, mut data: Value, json: bool) {
    if json {
        let opts = Opts::utf8().indent(1).sorted();
        let mut text = dumps(&data, opts);
        if len(&text) > MAX_SCREEN_CHARS {
            for sub in data.get_mut("subs").and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(files) = sub.get_mut("files").and_then(Value::as_object_mut) {
                    files.insert("changed_paths".into(), Value::Array(Vec::new()));
                }
                if let Some(w) = sub.get_mut("warnings").and_then(Value::as_array_mut) {
                    w.truncate(5);
                }
            }
            if let Some(m) = data.as_object_mut() {
                m.insert("truncated".into(), true.into());
            }
            text = slice(&dumps(&data, opts), 0, Some(MAX_SCREEN_CHARS as isize)).to_owned();
        }
        line(&text);
        return;
    }
    if lines.len() > MAX_SCREEN_LINES {
        let more = lines.len() - (MAX_SCREEN_LINES - 1);
        lines.truncate(MAX_SCREEN_LINES - 1);
        lines.push(format!("... {more} more line(s); the full result: add --json (or --summary FILE)"));
    }
    let mut text = lines.join("\n");
    if len(&text) > MAX_SCREEN_CHARS {
        let cut = slice(&text, 0, Some(MAX_SCREEN_CHARS as isize - 80));
        let cut = cut.rsplit_once('\n').map_or(cut, |x| x.0);
        text = format!("{cut}\n... cut at {MAX_SCREEN_CHARS} characters; add --json");
    }
    line(&text);
}

/// `index::build` on a stack that is large enough.
fn build_index(cfg: &SubCfg, o: &BuildOpts<'_>) -> Result<(Index, Track), QErr> {
    std::thread::scope(|s| {
        let work = std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, || index::build(cfg, o))?;
        work.join().unwrap_or_else(|_| Err(QErr::failed("the source scan stopped; please report the source file")))
    })
}

fn index_file(out: &str, cfg: &SubCfg, what: &str) -> PathBuf {
    Path::new(out).join("_index").join(format!("{}.{}.{what}.json", cfg.project, cfg.sub))
}

/// The files of the previous index, or why it cannot be used.
fn load_prev(path: &Path) -> (Option<Map<String, Value>>, Option<&'static str>) {
    if !path.is_file() {
        return (None, None);
    }
    let unreadable = (None, Some("note: the previous index could not be read; full build"));
    let Ok(old) = qlib::pyjson::load_file(path) else { return unreadable };
    let Some(files) = old.get("files") else { return unreadable };
    let is = |key: &str, want: &str| old.get(key).and_then(Value::as_str) == Some(want);
    let Some(files) = files.as_object().filter(|_| is("format", index::FORMAT) && is("generator", index::GENERATOR)) else {
        return (None, Some("note: the previous index is from another codemap format or version; full build"));
    };
    if !files.values().any(|f| f.get("sha").is_some_and(qlib::pyjson::truthy)) {
        return (None, Some("note: the previous index has no file fingerprints; full build"));
    }
    (Some(files.iter().filter(|(_, f)| f.is_object()).map(|(k, f)| (k.clone(), f.clone())).collect()), None)
}

fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn cmd_build(a: &Args) -> Result<i32, QErr> {
    let ws_path = given(a, "descriptions");
    let ws = ws_path.map(Worksheet::load).transpose()?;
    let subs = selected(a)?;
    let root = workspace(a)?;
    if let (Some(w), Some(path)) = (&ws, ws_path)
        && !subs.iter().any(|c| w.is_for(&c.project, &c.sub))
    {
        return Err(input_error(&format!(
            "worksheet {path} is for {}, which is not among the subs being built ({}); give the worksheet written for this \
             project/sub",
            w.tag(),
            tags(&subs)
        )));
    }
    let out = a.value("out").unwrap_or("");
    let (mut summary, mut lines, mut data) = (Vec::new(), Vec::new(), Vec::new());
    let mut warned = false;
    for cfg in &subs {
        let mine = ws.as_ref().filter(|w| w.is_for(&cfg.project, &cfg.sub));
        let r = build_sub(a, cfg, &root, out, mine, subs.len() > 1)?;
        warned |= r.warned;
        summary.push(r.row);
        lines.extend(r.lines);
        data.push(r.data);
    }
    if let Some(path) = given(a, "summary") {
        write_text(Path::new(path), &dumps(&summary.into(), Opts::utf8().indent(1).sorted()))?;
    }
    let code = i32::from(warned && a.flag("strict-descriptions"));
    let result = if code == 0 { "ok" } else { "finding" };
    emit(lines, obj! {"result" => result, "subs" => data}, a.flag("json"));
    Ok(code)
}

/// What one project/sub adds to the output.
struct SubResult {
    row: Value,
    lines: Vec<String>,
    data: Value,
    warned: bool,
}

fn build_sub(a: &Args, cfg: &SubCfg, root: &Path, out: &str, mine: Option<&Worksheet>, many: bool) -> Result<SubResult, QErr> {
    let tag = cfg.tag();
    let ix_path = index_file(out, cfg, "symbols");
    let (prev, note) = load_prev(&ix_path);
    let opts = BuildOpts { workspace: root, prev: prev.as_ref(), full: a.flag("full"), facts: false };
    let (ix, track) = build_index(cfg, &opts)?;
    let (descs, warns) = match mine {
        Some(w) => worksheet::apply(w, &ix)?,
        None => (HashMap::new(), Vec::new()),
    };
    let pages = pages::render(&ix, Path::new(out), &descs)?;
    write_text(&ix_path, &dumps(&ix.to_json(), Opts::utf8().sorted().compact()))?;
    pages::write_flat(&ix, &Path::new(out).join(&cfg.project).join(&cfg.sub).join("symbols.json"))?;
    let roots = index::roots(cfg.trees.iter().map(|t| (t.alias.as_str(), t.src.as_str())), root);
    let check = index::check(&ix, &roots)?;
    let st = &ix.stats;
    let code_files: usize = ix.trees.iter().map(|t| t.code_files).sum();
    let symbols: usize = ix.trees.iter().map(|t| t.symbols).sum();
    let unsupported: Map<String, Value> = st.unsupported.iter().map(|(k, u)| ((*k).to_owned(), u.files.into())).collect();
    let unsupported = Value::Object(unsupported);
    let (folder, ix_shown) = (slashes(&pages.folder), slashes(&ix_path));
    let row = obj! {
        "sub" => tag.as_str(), "code_files" => code_files, "symbols" => symbols, "pages" => pages.total,
        "unsupported" => unsupported.clone(), "partial" => st.partial.len(), "excluded" => st.excluded,
        "name_on_line" => check.to_json(), "lang" => st.lang_json(), "out" => folder.as_str(), "index" => ix_shown.as_str(),
    };

    // does a changed or new file still need a description in the worksheet of this sub?
    let ws_path = match (mine, given(a, "descriptions")) {
        (Some(_), Some(p)) => p.to_owned(),
        _ => index_file(out, cfg, "worksheet").to_string_lossy().into_owned(),
    };
    let found = if mine.is_none() { Worksheet::load(&ws_path).ok() } else { None };
    let sheet = mine.or(found.as_ref());
    let described = sheet.map(|w| w.described(&ix)).unwrap_or_default();
    let touched: Vec<&String> = track.changed.iter().chain(&track.added).collect();
    let todo = touched.iter().any(|k| ix.files.get(k).is_some_and(index::File::parsed) && !described.contains(k.as_str()));
    let mut next = vec![format!("q kb codemap check --index {ix_shown}")];
    if pages.written > 0 {
        next.push(format!(
            "review the staged pages in {folder}, then publish code-map/ and symbols.json with the normal publish steps \
             (references/publish.md); keep _index/ outside the KB"
        ));
    }
    if sheet.is_some() && todo {
        let args = target_args(a, many.then_some(tag.as_str()));
        next.push(format!("q kb codemap worksheet {args} --merge {ws_path} --out {ws_path}"));
    }
    let unread = if st.unsupported.is_empty() { "-".to_owned() } else { repr(&unsupported) };
    let mut lines = vec![
        format!(
            "{tag}: {code_files} code files, {symbols} symbols, {} pages, unsupported {unread}, partial {}, name-on-line {}/{}",
            pages.total,
            st.partial.len(),
            check.ok,
            check.total
        ),
        format!(
            "files: changed {}, added {}, removed {}, unchanged {}; pages written {} of {}",
            track.changed.len(),
            track.added.len(),
            track.removed,
            track.unchanged,
            pages.written,
            pages.total
        ),
    ];
    lines.extend(note.map(str::to_owned));
    if !pages.orphans.is_empty() {
        let shown: Vec<&str> = pages.orphans.iter().take(8).map(String::as_str).collect();
        let more = if pages.orphans.len() > 8 { " ..." } else { "" };
        lines.push(format!(
            "orphan pages (no longer in the map; delete them before publishing): {}{more}",
            shown.join(", ")
        ));
    }
    lines.extend(warns.iter().take(5).cloned());
    if warns.len() > 5 {
        lines.push(format!("... {} more warning(s); add --json", warns.len() - 5));
    }
    lines.extend(next.iter().map(|n| format!("next: {n}")));
    let changed_paths: Vec<String> = touched.into_iter().take(CHANGED_PATHS_MAX).cloned().collect();
    let files = obj! {
        "changed" => track.changed.len(), "added" => track.added.len(), "removed" => track.removed,
        "unchanged" => track.unchanged, "changed_paths" => changed_paths,
    };
    let warned = !warns.is_empty();
    let data = obj! {
        "tag" => tag, "files" => files, "pages" => obj! {"written" => pages.written, "total" => pages.total},
        "orphans" => pages.orphans, "warnings" => warns, "note" => note.unwrap_or(""), "next" => next,
    };
    Ok(SubResult { row, lines, data, warned })
}

fn cmd_worksheet(a: &Args) -> Result<i32, QErr> {
    let subs = selected(a)?;
    let [cfg] = subs.as_slice() else {
        return Err(input_error(&format!(
            "worksheet handles one project/sub, found {}; add --only project/sub (one of: {})",
            subs.len(),
            tags(&subs)
        )));
    };
    let tag = cfg.tag();
    let old = given(a, "merge").map(Worksheet::load).transpose()?;
    if let Some(w) = old.as_ref().filter(|w| !w.is_for(&cfg.project, &cfg.sub)) {
        return Err(input_error(&format!(
            "--merge worksheet {} is for {}, not {tag}; give the worksheet of this project/sub",
            a.value("merge").unwrap_or(""),
            w.tag()
        )));
    }
    let root = workspace(a)?;
    let (ix, _) = build_index(cfg, &BuildOpts { workspace: &root, prev: None, full: false, facts: true })?;
    let mut entries = worksheet::entries(&ix);
    if let Some(w) = &old {
        worksheet::merge(&mut entries, w);
    }
    let to_fill = |v: Option<&Value>| usize::from(v.and_then(Value::as_str) == Some(""));
    let (mut nsym, mut fill, mut stale) = (0, 0, 0);
    for e in &entries {
        let symbols = e.get("symbols").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        nsym += symbols.len();
        fill += to_fill(e.get("description")) + symbols.iter().map(|s| to_fill(s.get("description"))).sum::<usize>();
        stale += usize::from(e.contains_key("stale"));
    }
    let count = entries.len();
    let files: Vec<Value> = entries.into_iter().map(Value::Object).collect();
    let data = obj! {
        "format" => worksheet::FORMAT, "project" => cfg.project.as_str(), "sub" => cfg.sub.as_str(), "files" => files,
    };
    let out = a.value("out").unwrap_or("");
    write_text(Path::new(out), &(dumps(&data, Opts::utf8().indent(1)) + "\n"))?;
    let next = format!(
        "fill the \"description\" fields in {out} using only this file (do not open source files), then: q kb codemap build \
         {} --out <the same output folder as before> --descriptions {out}",
        target_args(a, None)
    );
    let shown = out.replace('\\', "/");
    let lines = vec![
        format!("{tag}: worksheet {shown}: {count} files, {nsym} symbols, descriptions to fill {fill}, stale {stale}"),
        format!("next: {next}"),
    ];
    let data = obj! {
        "result" => "ok", "sub" => tag, "worksheet" => shown, "files" => count, "symbols" => nsym, "to_fill" => fill,
        "stale" => stale, "next" => next,
    };
    emit(lines, data, a.flag("json"));
    Ok(0)
}

fn cmd_lookup(a: &Args) -> Result<i32, QErr> {
    let l = Loaded::new(Index::load(a.value("index").unwrap_or(""))?);
    let text = a.value("ref").unwrap_or("");
    let mut q = Query::parse(text);
    for x in a.values("alias") {
        let Some((k, v)) = x.split_once('=') else {
            return Err(QErr::failed(format!("--alias {x}: write KEY=VALUE")));
        };
        q.aliases.push((k.into(), v.into()));
    }
    q.hints = a.values("hint").to_vec();
    q.base = a.values("base").to_vec();
    let mut r = lookup::resolve(&l, &q);
    let found = r.get("status").and_then(Value::as_str) == Some("found");
    r.insert("ref".into(), text.into());
    line(&dumps(&Value::Object(r), Opts::utf8().indent(1)));
    Ok(if found { 0 } else { 3 })
}

/// The reference of one line of `resolve --in`.
fn item_query(item: &Map<String, Value>) -> Query {
    let list = |k: &str| -> Vec<String> {
        item.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let mut q = match item.get("ref") {
        Some(r) => Query::parse(r.as_str().unwrap_or("")),
        None => Query {
            path: item.get("path").and_then(Value::as_str).map(str::to_owned),
            line: item.get("line").and_then(Value::as_i64),
            line2: item.get("line2").and_then(Value::as_i64),
            ..Query::default()
        },
    };
    let aliases = item.get("aliases").and_then(Value::as_object);
    q.aliases = aliases.into_iter().flatten().map(|(k, v)| (k.clone(), plain(v))).collect();
    q.hints = list("hint");
    q.base = list("base");
    q
}

fn cmd_resolve(a: &Args) -> Result<i32, QErr> {
    let input = a.value("in").unwrap_or("");
    let text = qlib::fs::read_text_sig(Path::new(input)).map_err(|e| QErr::failed(format!("cannot read {input}: {}", e.msg)))?;
    let mut loaded: HashMap<PathBuf, Loaded> = HashMap::new();
    let mut counts: Map<String, Value> = Map::new();
    let mut out = String::new();
    let mut items = 0usize;
    for (k, raw) in text.split('\n').enumerate() {
        let raw = strip(raw);
        if raw.is_empty() {
            continue;
        }
        let bad = |why: &str| QErr::failed(format!("{input} line {}: {why}", k + 1));
        let Value::Object(mut item) = loads(raw).map_err(|e| bad(&e.msg))? else {
            return Err(bad("a JSON object is expected"));
        };
        let path = match item.get("index").and_then(Value::as_str).filter(|p| !p.is_empty()) {
            Some(p) => PathBuf::from(p),
            None => {
                let (Some(p), Some(s)) = (item.get("project"), item.get("sub")) else {
                    return Err(bad("\"project\" and \"sub\", or \"index\", are needed"));
                };
                Path::new(a.value("index-dir").unwrap_or("")).join(format!("{}.{}.symbols.json", plain(p), plain(s)))
            }
        };
        let result = if path.is_file() {
            if !loaded.contains_key(&path) {
                loaded.insert(path.clone(), Loaded::new(Index::load(&path.to_string_lossy())?));
            }
            loaded.get(&path).map(|l| lookup::resolve(l, &item_query(&item))).unwrap_or_default()
        } else {
            [("status".to_owned(), Value::from("no-index"))].into_iter().collect()
        };
        let status = result.get("status").and_then(Value::as_str).unwrap_or("").to_owned();
        let n = counts.get(&status).and_then(Value::as_u64).unwrap_or(0);
        counts.insert(status, (n + 1).into());
        item.insert("result".into(), Value::Object(result));
        out.push_str(&dumps(&Value::Object(item), Opts::utf8().sorted()));
        out.push('\n');
        items += 1;
    }
    qlib::fs::write_text_lf(Path::new(a.value("out").unwrap_or("")), &out)?;
    line(&dumps(&obj! {"items" => items, "status" => counts}, Opts::utf8().sorted()));
    Ok(0)
}

fn cmd_export(a: &Args) -> Result<i32, QErr> {
    let ix = Index::load(a.value("index").unwrap_or(""))?;
    let out = a.value("out").unwrap_or("");
    let n = pages::write_flat(&ix, Path::new(out))?;
    line(&format!("{}/{}: {n} symbols -> {out}", ix.project, ix.sub));
    Ok(0)
}

fn cmd_check(a: &Args) -> Result<i32, QErr> {
    let ix = Index::load(a.value("index").unwrap_or(""))?;
    let roots = index::roots(ix.trees.iter().map(|t| (t.alias.as_str(), t.src.as_str())), &workspace(a)?);
    let r = index::check(&ix, &roots)?;
    line(&dumps(&r.to_json(), Opts::utf8().indent(1)));
    Ok(i32::from(r.ok != r.total))
}
