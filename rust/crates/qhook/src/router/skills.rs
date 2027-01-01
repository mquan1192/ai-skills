//! Item 12 `skill-hint`: the skills that wait for a signal (`metadata.tier: signal`). They are in no list that Claude
//! sees and only the user can type them, so the first file of a kind that the work touches brings the whole text of the
//! skill: a file named in the prompt or in a shell command, read or edited. One skill per event and five per context,
//! each once; after a compact again. A sub-agent has a context of its own, hence a record of its own.
//! The table (`table`) is made from the frontmatter of the skills; the rows about the project root also serve
//! `plugin-hint` while q-stack is off. The text comes from the folder of the installed plugin, never from this program.
//! Reads only small files; a broken or huge one counts as no match. A skill whose folder is not found, or whose text is
//! too long for a hook, gets one line that names it.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const KEY: &str = "skill-hint";
pub const STACK: &str = "q-stack";
/// Entry of the session record: who (`MAIN` or the id of a sub-agent) -> the skills whose text is in that context.
const SAID: &str = "inserted";
const MAIN: &str = "main";
/// For one context: the main one starts again after a compact, each sub-agent has its own.
const MAX_SKILLS: usize = 5;
const MAX_AGENTS: usize = 20;
/// Skills that write a slide file or a paper page: one HTML file with an `@page` rule near its top. The rules for web pages
/// do not fit it.
const PAPER: [&str; 2] = ["q-design:deck", "q-design:print"];
/// Opening it ends the work on paper.
const WEB: &str = "q-design:web";
/// How much of a page is read to look for `@page`.
const MAX_HEAD: u64 = 64 * 1024;
/// Claude Code takes 10,000 characters from a hook; a reminder line of the same event has to fit too.
const MAX_TEXT: usize = 9_500;
const MAX_MANIFEST: u64 = 1024 * 1024;

pub struct Skill {
    /// `plugin:skill`
    pub name: &'static str,
    /// What the line calls the file: a language, or the manifest that was found.
    pub what: String,
    row: &'static Value,
}

impl Skill {
    fn new(row: &'static Value, what: Option<&str>) -> Option<Skill> {
        let field = |k: &str| jget(row, &[k]).as_str();
        Some(Skill { name: field("skill")?, what: what.or(field("name"))?.to_owned(), row })
    }
}

/// One row per skill that a signal opens: `qdev skill-table` writes the file.
pub fn table() -> &'static [Value] {
    static T: OnceLock<Value> = OnceLock::new();
    let data = T.get_or_init(|| pyjson::loads(include_str!("../data/auto.skills.json")).unwrap_or(Value::Null));
    jget(data, &["skills"]).as_array().map_or(&[], Vec::as_slice)
}

/// The rows of one plugin.
fn rows(plugin: &'static str) -> impl Iterator<Item = &'static Value> {
    let of = move |r: &&Value| jget(r, &["skill"]).as_str().and_then(|s| s.split(':').next()) == Some(plugin);
    table().iter().filter(of)
}

/// A file name against a pattern with at most one `*`; case counts, as on Linux, and `*.tf` is no file named `.tf`.
fn name_fits(name: &str, pattern: &str) -> bool {
    match pattern.split_once('*') {
        None => name == pattern,
        Some((head, tail)) => {
            let hidden = head.is_empty() && name.starts_with('.');
            !hidden && name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        }
    }
}

fn read_small(path: &Path) -> Option<String> {
    let info = std::fs::metadata(path).ok()?;
    if !info.is_file() || info.len() > MAX_MANIFEST {
        return None;
    }
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}

/// A file name against the names of a row: `.py` = any file with that extension; `.dockerignore` too is a name.
fn listed(names: &Value, name: &str) -> bool {
    let ext = ext_of(name);
    strs(names).iter().any(|w| ext == *w || name_fits(name, w))
}

/// The project root during one event: its names and the manifests, each read and parsed once.
struct Root<'a> {
    project: &'a Path,
    names: OnceCell<Vec<String>>,
    texts: RefCell<HashMap<String, Rc<Manifest>>>,
    /// The answer to each rule of the table (by its address), for a prompt that names many files.
    fits: RefCell<HashMap<*const Value, bool>>,
}

#[derive(Default)]
struct Manifest {
    text: Option<String>,
    json: OnceCell<Value>,
}

impl<'a> Root<'a> {
    fn new(project: &'a Path) -> Root<'a> {
        Root { project, names: OnceCell::new(), texts: RefCell::default(), fits: RefCell::default() }
    }

    fn names(&self) -> &[String] {
        self.names.get_or_init(|| {
            let mut names = list_dir(self.project);
            names.sort();
            names
        })
    }

    fn manifest(&self, name: &str) -> Rc<Manifest> {
        let read = || Rc::new(Manifest { text: read_small(&self.project.join(name)), json: OnceCell::new() });
        self.texts.borrow_mut().entry(name.to_owned()).or_insert_with(read).clone()
    }

    /// The file of the project root that fits one rule (`root`, `json` or `text`), unless a file fits one of its `none`.
    fn file(&self, rule: &Value) -> Option<&String> {
        let none = || jget(rule, &["none"]).as_array().into_iter().flatten().any(|r| self.file(r).is_some());
        self.hit(rule).filter(|_| !none())
    }

    fn shows(&self, rule: &'static Value) -> bool {
        let at = std::ptr::from_ref(rule);
        if let Some(known) = self.fits.borrow().get(&at) {
            return *known;
        }
        let shown = self.file(rule).is_some();
        self.fits.borrow_mut().insert(at, shown);
        shown
    }

    fn hit(&self, rule: &Value) -> Option<&String> {
        if let Some(wanted) = rule.get("root") {
            // an Xcode project is a folder
            let stands = |n: &str| {
                let at = self.project.join(n);
                at.is_file() || n.ends_with(".xcodeproj") && at.is_dir()
            };
            return self.names().iter().find(|n| listed(wanted, n) && stands(n));
        }
        let pattern = ["json", "text"].iter().find_map(|k| jget(rule, &[k]).as_str())?;
        self.names().iter().find(|n| name_fits(n, pattern) && self.manifest(n).fits(rule))
    }
}

impl Manifest {
    /// Does the file say what the rule wants? `keys` = objects of a JSON file that list packages, `pattern` = a regular
    /// expression over the text.
    fn fits(&self, rule: &Value) -> bool {
        let Some(body) = &self.text else { return false };
        if let Some(pattern) = jget(rule, &["pattern"]).as_str() {
            return Re::new(pattern, flags::I | flags::M).is_ok_and(|r| r.is_match(body));
        }
        let data = self.json.get_or_init(|| pyjson::loads(body.trim_start_matches('\u{feff}')).unwrap_or(Value::Null));
        let deps: Vec<&Obj> = strs(jget(rule, &["keys"])).iter().filter_map(|k| jget(data, &[k]).as_object()).collect();
        let has = |key: &str| strs(jget(rule, &[key])).iter().any(|w| deps.iter().any(|d| d.contains_key(*w)));
        has("packages") && !has("not")
    }
}

/// The q-stack skills that fit the project root, with the file that shows it; in the order of the table.
pub fn stack(project: &Path) -> Vec<Skill> {
    let root = Root::new(project);
    let hit = |row: &'static Value| {
        let file = jget(row, &["project"]).as_array().into_iter().flatten().find_map(|r| root.file(r))?;
        Skill::new(row, Some(file))
    };
    rows(STACK).filter_map(hit).collect()
}

/// Does the prompt hold a word of this skill? What `not` names is out: "add a test user" asks for no test, "no liquid
/// glass" for no glass. An entry between two `/` is a pattern; those are compiled only when a word is there.
fn said(row: &Value, prompt: &str) -> bool {
    let words = strs(jget(row, &["words"]));
    if words.is_empty() {
        return false;
    }
    let hit = |t: &str| words.iter().any(|w| has_keyword(t, w, Edge::Router));
    let pattern = |n: &&str| n.len() > 2 && n.starts_with('/') && n.ends_with('/');
    let (patterns, phrases): (Vec<&str>, Vec<&str>) = strs(jget(row, &["not"])).into_iter().partition(pattern);
    let mut low = asked(prompt, &phrases);
    if !hit(&low) {
        return false;
    }
    for re in patterns.iter().filter_map(|p| Re::new(p.get(1..p.len() - 1)?, 0).ok()) {
        low = re.sub_fn(&low, 0, |_| " ".to_owned());
    }
    hit(&low)
}

/// The skills for the files at hand (paths inside the project) and the words of a prompt, best first: words, then file by
/// file in the order they were named. For one file: what it says itself (`holds`), what the project root shows about a file
/// of that kind (the framework), then a folder of the path, then the name of the file, and last its extension; a file that
/// fits by its name does not count again by its extension, so a Blade page brings no PHP rules.
/// Two of one kind stand in the order of the table, by name: the next event brings the second.
/// `work`: the user named the files or a tool wrote them; one that is only read or run is not enough for `edited`.
fn fitting(rows: &[&'static Value], project: &Path, files: &[String], prompt: &str, work: bool) -> Vec<Skill> {
    let by_word = |row: &&&Value| !prompt.is_empty() && said(row, prompt);
    let mut found: Vec<&'static Value> = rows.iter().filter(by_word).copied().collect();
    let root = Root::new(project);
    for rel in files {
        let (at, base) = rel.rsplit_once('/').unwrap_or(("", rel));
        let list = |row: &'static Value, key: &str| jget(row, &[key]).as_array().map_or(&[][..], Vec::as_slice);
        let scoped = |rule: &Value| rule.get("for").is_none_or(|w| listed(w, base));
        let page = OnceCell::new();
        let says = |rule: &Value| {
            let text = || page.get_or_init(|| read_small(&project.join(rel))).as_deref().unwrap_or("");
            let pattern = jget(rule, &["holds"]).as_str().filter(|_| scoped(rule));
            pattern.is_some_and(|p| Re::new(p, flags::I | flags::M).is_ok_and(|r| r.is_match(text())))
        };
        let by_content = |row: &'static Value| list(row, "content").iter().any(says);
        let by_project = |row: &'static Value| list(row, "project").iter().any(|r| scoped(r) && root.shows(r));
        let inside = |rule: &Value| strs(jget(rule, &["dirs"])).iter().any(|d| format!("/{at}/").contains(&format!("/{d}/")));
        let by_folder = |row: &'static Value| list(row, "folders").iter().any(|r| scoped(r) && inside(r));
        let by_name = |row: &'static Value| strs(jget(row, &["files"])).iter().any(|w| name_fits(base, w));
        let named = table().iter().chain(rows.iter().copied()).any(by_name);
        let by_ext = |row: &'static Value| {
            !named && (listed(jget(row, &["files"]), base) || work && listed(jget(row, &["edited"]), base))
        };
        let stages: [&dyn Fn(&'static Value) -> bool; 5] = [&by_content, &by_project, &by_folder, &by_name, &by_ext];
        for fits in stages {
            found.extend(rows.iter().copied().filter(|r| fits(r)));
        }
    }
    let mut out: Vec<Skill> = Vec::new();
    for row in found {
        out.extend(Skill::new(row, None).filter(|s| !out.iter().any(|o| o.name == s.name)));
    }
    out
}

// where a file name ends: the rest of it is taken by hand, since a pattern for the whole name backtracks on a long text
re_static!(FILE_END, r"\.[A-Za-z][A-Za-z0-9]{0,9}(?![A-Za-z0-9_])|Dockerfile(?![A-Za-z0-9_])");
// a program that is only run is not the code at hand
re_static!(RUNS, r"(?:^|[\s;&|(/\\])(?:python[\d.]*|py|node|bun|tsx|ts-node|php|ruby)(?:\.exe)?(?:\s+-\S+)*\s+[\x22']?$");

// two words side by side, or a line: no argument of a call
re_static!(REMARK, r"\w\s+\w|^\s*[Ll]\d+");
// "viết script x.sh", "add a check to x.sh": the verb, then only words that lead to the name, or a word such as "to"
re_static!(
    WRITE_IT,
    concat!(
        r"(?<!\w)(?:write|rewrite|create|make|generate|add|fix|change|edit|update|modify|refactor",
        r"|viết|viet|tạo|tao|thêm|them|sửa|sua|chỉnh|đổi|cập nhật|bổ sung|soạn|làm)(?!\w)",
        r"(?:(?:\s+(?:me|us|a|an|the|this|new|our|my|small|simple|shell|bash|posix|script|file|bug|lại|giúp|cho|em|anh|mình|một|cái",
        r"|tệp|lỗi|mới|nội|dung|hàm|trong))*|[^.!?;\n]{0,60}\s(?:to|into|in|as|named|called|script|file|vào|trong|tên|tệp))\s+[\x22'`*]*$",
    ),
    flags::I
);
// "x.shを作成", "x.sh を新しく書いて", "x.sh に引数の確認を追加", "x.sh の修正"
re_static!(
    WRITTEN,
    concat!(
        r"^[\x22'`*」』]*\s*(?:という(?:名前の)?\s*)?(?:シェル)?(?:スクリプト|ファイル)?\s*",
        r"(?:を\s*(?:新しく|新規に?|少し)?\s*(?:作|書|直|修正|追加|変更|更新|編集|改修|生成)",
        r"|に[^。、\n]{0,20}を(?:追加|書き足|入れ|足)|の\s*(?:作成|修正|変更|更新|編集|改修)(?!者|日|元|点|情報|履歴|内容))",
    )
);
// "add a link to bun.sh", "tạo tài khoản trong fly.sh", "一覧に bun.sh を追加": the name is an address ..
re_static!(
    LINK_TO,
    concat!(
        r"(?:(?<!\w)(?:links?|url|host|domain|accounts?|liên kết|đường dẫn|tài khoản|máy chủ|tên miền|địa chỉ)",
        r"\s+(?:to|into|in|on|at|for|vào|trong|trên|sang|tới|đến|thành)|(?:リスト|一覧|表|リンク集?|ページ)に)\s*[\x22'`*「『]*$",
    ),
    flags::I
);
// .. "add bun.sh to the list", "fix the bun.sh link", "thêm bun.sh vào bảng"
re_static!(
    ON_A_LIST,
    concat!(
        r"^[\x22'`*]*\s+(?:links?|urls?|accounts?",
        r"|(?:in)?to\s+(?:(?:the|a|an|this|our|my)\s+)?(?:\w+\s+)?(?:lists?|table|comparison|links|bookmarks|menu|footer|readme)",
        r"|vào\s+(?:bảng|danh sách|menu|readme|trang|bài)(?!\s*tính))(?!\w)",
    ),
    flags::I
);

/// Names that end like a file but are products.
const PRODUCTS: [&str; 27] = [
    "node", "next", "vue", "nuxt", "react", "express", "nest", "three", "d3", "chart", "angular", "ember", "backbone", "discord",
    "socket", "alpine", "moment", "solid", "svelte", "tensorflow", "p5", "pdf", "handlebars", "mustache", "knockout", "electron",
    "asp",
];
const DOMAINS: [&str; 8] = [".com", ".org", ".net", ".io", ".jp", ".vn", ".edu", ".gov"];
const MAX_NAMES: usize = 40;
/// Characters before a name in a command that can say that it is only run.
const MAX_RUN: isize = 120;

/// The texts that end like a file name, each with the folders before it and its place.
fn names_in(s: &str) -> Vec<(usize, &str)> {
    let Some(pattern) = FILE_END.get() else { return vec![] };
    let cjk = |c: char| is_cjk(c.encode_utf8(&mut [0; 4]));
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for end in pattern.find_iter(s) {
        let last = spans.last().map_or(0, |l| l.1);
        let Some(head) = s.get(last..end.start()) else { continue };
        let run = head.trim_end_matches(|c| ".:/\\~@-".contains(c) || is_word(c)).len();
        let name = head.get(run..).unwrap_or("");
        // `a.test.ts` is one name, `a.pyとb.py` are two
        let joined = run == 0 && last > 0 && !name.starts_with(cjk);
        // no space stands between a Japanese word and the name after it
        let skip = name.char_indices().rfind(|(_, c)| cjk(*c)).map(|(i, c)| i + c.len_utf8()).filter(|i| {
            let rest = name.get(*i..).unwrap_or("");
            if rest.is_empty() { !end.as_str().starts_with('.') } else { !rest.starts_with(['/', '\\', '.', '_', '-']) }
        });
        let start = last + run + skip.unwrap_or(0);
        let before = s.get(..end.start()).and_then(|h| h.chars().next_back());
        let named = if end.as_str().starts_with('.') {
            before.is_some_and(|c| is_word(c) || c == '-')
        } else {
            !before.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        };
        if joined {
            if let Some(l) = spans.last_mut() {
                l.1 = end.end();
            }
        } else if named {
            spans.push((start, end.end()));
        }
    }
    spans.into_iter().take(MAX_NAMES).filter_map(|(a, b)| Some((a, s.get(a..b)?))).collect()
}

/// Is this a part of an address (`https://…`, a mail address, `example.com/a.py`), a path under the home folder or a call
/// (`spark.sql("…")`)?
fn no_file(s: &str, at: usize, name: &str) -> bool {
    let before = s.get(..at).unwrap_or("");
    let token = before.rsplit(|c: char| c.is_whitespace() || "\"'`<>()".contains(c) || is_cjk(c.encode_utf8(&mut [0; 4])));
    let after = s.get(at + name.len()..).unwrap_or("");
    let first = name.split('/').next().unwrap_or("");
    name.starts_with('~')
        || name.contains("://")
        || token.into_iter().next().is_some_and(|t| t.contains("://"))
        || first.contains('@') && !name.contains('/')
        || first.len() < name.len() && DOMAINS.iter().any(|d| first.ends_with(d))
        || ["(\"", "('", "()"].iter().any(|c| after.starts_with(c))
}

/// Extensions that are method names too: `db.sql(query)`, `this.state.go(1)`, `$(row).css(style)`.
const METHODS: [&str; 5] = [".sql", ".go", ".css", ".html", ".less"];

/// Is this a call with an argument? Not asked about a file that exists: `main.go(120)` can name a line of it. Words in
/// the brackets are a remark on a file: `style.css(12行目)`, `schema.sql(bảng users)`, `index.html(line 12)`.
fn method(s: &str, at: usize, name: &str) -> bool {
    let argument = s.get(at + name.len()..).and_then(|after| after.strip_prefix('('));
    let code = |a: &str| {
        let a = a.split([')', '\n']).next().unwrap_or("");
        a.is_ascii() && (a.contains(|c| "([{=>+*\"'".contains(c)) || !REMARK.get().is_some_and(|r| r.is_match(a)))
    };
    argument.is_some_and(code) && !name.contains('/') && METHODS.contains(&ext_of(name).as_str())
}

/// A bare `x.sh` is as often an address (`bun.sh`) as a script. Where the project has no such file, it counts when the
/// prompt asks to write or change it.
fn address(s: &str, at: usize, name: &str) -> bool {
    let before = text::slice(s.get(..at).unwrap_or(""), -MAX_RUN, None);
    let after = text::slice(s.get(at + name.len()..).unwrap_or(""), 0, Some(MAX_RUN));
    let work = || WRITE_IT.get().is_some_and(|r| r.is_match(before)) || WRITTEN.get().is_some_and(|r| r.is_match(after));
    let listed = || LINK_TO.get().is_some_and(|r| r.is_match(before)) || ON_A_LIST.get().is_some_and(|r| r.is_match(after));
    ext_of(name) == ".sh" && !name.contains('/') && (!work() || listed())
}

/// The files that a prompt or a shell command names, as paths inside the project. A prompt may name one that is still
/// to be written; of a command only files that exist count, and not the program it runs.
fn named_files(project: &Path, s: &str, base: Option<&str>, command: bool) -> Vec<String> {
    let s = text::slice(s, 0, Some(MAX_MATCH_TEXT));
    let mut out: Vec<String> = Vec::new();
    for (at, name) in names_in(s) {
        if no_file(s, at, name) {
            continue;
        }
        let name = if cfg!(windows) { name.to_owned() } else { name.replace('\\', "/") };
        let rel = rel_inside(project, &name, base);
        if rel.is_empty() || out.contains(&rel) {
            continue;
        }
        let exists = project.join(&rel).is_file();
        let skip = if command {
            let head = text::slice(s.get(..at).unwrap_or(""), -MAX_RUN, None);
            let run = || RUNS.get().is_some_and(|r| r.is_match(head));
            !exists || run()
        } else {
            let stem = name.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |(stem, _)| stem).to_lowercase();
            !exists && (PRODUCTS.contains(&stem.as_str()) || method(s, at, &name) || address(s, at, &name))
        };
        if !skip {
            out.push(rel);
        }
    }
    out
}

/// The folder of an installed skill: next to the folder of q-core (a marketplace folder, `--plugin-dir`), else as Claude
/// Code recorded the installation, else in its cache, else among the plugins synced from claude.ai (any folder name).
fn folder(skill: &str, project: &Path, entry: &Obj) -> Option<PathBuf> {
    if cfg!(test) && project.join("no-folder").join(skill.replace(':', "-")).is_file() {
        return None; // a test of a skill that is not installed
    }
    let own = if cfg!(test) {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core")
    } else {
        let recorded = || entry.get("plugins").and_then(|p| p.get(ROUTER)).and_then(Value::as_str).map(PathBuf::from);
        env("CLAUDE_PLUGIN_ROOT").map(PathBuf::from).or_else(recorded).unwrap_or_default()
    };
    folder_near(&own, &claude_home(), skill, project)
}

fn folder_near(own: &Path, home: &Path, skill: &str, project: &Path) -> Option<PathBuf> {
    let (plugin, name) = skill.split_once(':')?;
    let has = |root: PathBuf| Some(root.join("skills").join(name)).filter(|d| d.join("SKILL.md").is_file());
    let near = own.parent()?;
    has(near.join(plugin))
        .or_else(|| recorded_root(home, plugin, project).and_then(has))
        .or_else(|| has(near.parent()?.join(plugin).join(own.file_name()?)))
        .or_else(|| {
            let is = |d: &PathBuf| {
                let meta = config::read_json(&d.join(".claude-plugin").join("plugin.json")).0.unwrap_or_default();
                meta.get("name").and_then(Value::as_str) == Some(plugin)
            };
            list_dir(near).into_iter().take(100).map(|n| near.join(n)).find(is).and_then(has)
        })
}

/// `installPath` of a plugin in `installed_plugins.json`: the installation of this project, else one of the user.
fn recorded_root(home: &Path, plugin: &str, project: &Path) -> Option<PathBuf> {
    let data = config::read_json(&home.join("plugins").join("installed_plugins.json")).0?;
    let all = data.get("plugins").and_then(Value::as_object)?;
    let of_plugin = all.iter().filter(|(k, _)| k.split('@').next() == Some(plugin));
    let rows: Vec<&Value> = of_plugin.filter_map(|(_, v)| v.as_array()).flatten().collect();
    let place = |r: &Value| jget(r, &["projectPath"]).as_str().map(qfs::normcase);
    let here = qfs::normcase(&project.to_string_lossy());
    let row = rows.iter().find(|r| place(r).as_ref() == Some(&here)).or_else(|| rows.iter().find(|r| place(r).is_none()))?;
    jget(row, &["installPath"]).as_str().map(PathBuf::from)
}

/// The text of a skill below its frontmatter, without the line that takes what a user typed after the command.
fn body(file: &Path) -> Option<String> {
    let all = read_small(file)?.replace("\r\n", "\n");
    let rest = match all.strip_prefix("---\n") {
        Some(r) => r.split_once("\n---\n")?.1,
        None => &all,
    };
    let kept: Vec<&str> = rest.lines().filter(|l| !l.contains("$ARGUMENTS")).collect();
    Some(text::strip(&kept.join("\n")).replace("\n\n\n", "\n\n")).filter(|b| !b.is_empty())
}

/// The whole text for one skill: a line that says where it comes from, its body, the rules that go along.
fn full_text(s: &Skill, folder: &Path, lang: &str) -> Option<String> {
    let mut out = line_text("skill-insert", lang, &[("skill", s.name), ("what", &s.what)]);
    let place = folder.display().to_string();
    if ["references", "assets"].iter().any(|d| folder.join(d).is_dir()) {
        out.push_str(&format!("\nThe files it names (references/, assets/) are in {place}"));
    }
    out.push_str("\n\n");
    // Claude Code fills this in for a skill that it opens itself; here nobody else does
    out.push_str(&body(&folder.join("SKILL.md"))?.replace("${CLAUDE_SKILL_DIR}", &place));
    let rules = strs(jget(s.row, &["rules"]));
    if !rules.is_empty() {
        out.push_str(&format!("\n\nRules of this skill for the code you write or change (`3.10+`: from that version on):\n- {}", rules.join("\n- ")));
    }
    Some(out).filter(|t| text::len(t) <= MAX_TEXT)
}

fn said_to<'a>(entry: &'a Obj, who: &str) -> Vec<&'a str> {
    entry.get(SAID).and_then(|v| v.get(who)).map_or_else(Vec::new, strs)
}

/// Before the name of a skill that was looked for and not found: noted for the sub-agent, never sent.
const MUTE: char = '!';

/// The skills whose text the router put into the context of the sub-agent that this event is about.
pub fn brought(data: &Obj) -> Vec<String> {
    if !agent_session(data) {
        return vec![];
    }
    let field = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or("");
    let entry = Store::new(&project_of("", field("cwd")), None).session(field("session_id"));
    sent_to(&entry, field("agent_id"))
}

pub fn sent_to(entry: &Obj, who: &str) -> Vec<String> {
    said_to(entry, who).into_iter().filter(|s| !s.starts_with(MUTE)).map(str::to_owned).collect()
}

/// Has this context got its share? The skills for paper stand in the record, but their text is not the router's.
fn full<S: AsRef<str>>(said: &[S]) -> bool {
    said.iter().filter(|s| !PAPER.contains(&s.as_ref())).count() >= MAX_SKILLS
}

/// Note a skill for `who`; false when another process was first or the session has enough.
fn record(entry: &mut Obj, who: &str, skill: &str, typed: bool) -> bool {
    let mut said: Vec<String> = said_to(entry, who).into_iter().map(str::to_owned).collect();
    if said.iter().any(|s| s == skill) || !typed && full(&said) {
        return false;
    }
    said.push(skill.to_owned());
    let Some(all) = sub_map(entry, SAID) else { return false };
    all.insert(who.to_owned(), Value::from(said));
    while all.len() > MAX_AGENTS {
        let Some(old) = all.keys().find(|k| *k != MAIN && *k != who).cloned() else { break };
        all.shift_remove(&old);
    }
    true
}

/// After a compact or a clear the texts are gone from the main context.
pub fn forget(entry: &mut Obj, all: bool) {
    if all {
        entry.shift_remove(SAID);
    } else if let Some(m) = entry.get_mut(SAID).and_then(Value::as_object_mut) {
        m.shift_remove(MAIN);
    }
}

/// Note a skill that the user or Claude opened: the router does not bring it again. One for paper keeps the rules for web
/// pages away from its file until `WEB` is opened.
fn note(store: &Store, sid: &str, who: &str, skill: &str) {
    let skill = skill.trim_start_matches('/');
    if skill == WEB {
        store.update(sid, |e| {
            let said: Vec<String> = said_to(e, who).into_iter().filter(|s| !PAPER.contains(s)).map(str::to_owned).collect();
            if let Some(m) = e.get_mut(SAID).and_then(Value::as_object_mut).filter(|m| m.contains_key(who)) {
                m.insert(who.to_owned(), Value::from(said));
            }
        });
    }
    if PAPER.contains(&skill) || table().iter().any(|r| jget(r, &["skill"]).as_str() == Some(skill)) {
        store.update(sid, |e| {
            record(e, who, skill, true);
        });
    }
}

/// Is this the file of a skill for paper? One that is still to be written counts.
fn on_paper(path: &Path) -> bool {
    use std::io::Read;
    if !matches!(ext_of(&path.to_string_lossy()).as_str(), ".html" | ".htm") {
        return false;
    }
    // a pipe with such a name would never end
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else { return true };
    let mut head = Vec::new();
    // the rule of a style sheet, not a part of a mail address
    let rule = |s: &str| s.split("@page").skip(1).any(|after| after.starts_with(|c: char| c.is_whitespace() || "{:".contains(c)));
    file.take(MAX_HEAD).read_to_end(&mut head).is_ok() && rule(&String::from_utf8_lossy(&head))
}

/// The text of the first skill that this event calls for and this context does not hold yet; recorded before it is said.
pub fn insertion(data: &Obj, event: &str, caller: &str, project: &Path, store: &Store, sid: &str) -> Option<String> {
    let cwd = data.get("cwd").and_then(Value::as_str);
    let agent = agent_session(data).then(|| py_str(data.get("agent_id")));
    let who = agent.as_deref().unwrap_or(MAIN);
    let mut prompt = "";
    let mut work = event == "UserPromptSubmit";
    let mut files = match event {
        "UserPromptSubmit" => {
            prompt = text::strip(data.get("prompt").and_then(Value::as_str).unwrap_or(""));
            let typed = prompt.strip_prefix('/').and_then(|p| p.split(text::is_space).next());
            if let Some(skill) = typed {
                note(store, sid, who, skill);
            }
            named_files(project, prompt, cwd, false)
        }
        "PostToolUse" => {
            let tool = data.get("tool_name").and_then(Value::as_str).unwrap_or("");
            if tool == "Skill" {
                note(store, sid, who, jget(data.get("tool_input").unwrap_or(&NULL), &["skill"]).as_str().unwrap_or(""));
                vec![]
            } else if SHELL_TOOLS.contains(&tool) {
                named_files(project, command_text(data), cwd, true)
            } else if tool == "Read" || EDIT_TOOLS.contains(&tool) {
                work = tool != "Read";
                Some(rel_inside(project, tool_path(data), None)).filter(|r| !r.is_empty()).into_iter().collect()
            } else {
                vec![]
            }
        }
        _ => return None,
    };
    if prompt.starts_with('/') {
        prompt = ""; // a command has its own skill: only the files it names count
    }
    if files.is_empty() && prompt.is_empty() {
        return None;
    }
    let entry = store.session(sid);
    let said = said_to(&entry, who);
    if full(&said) {
        return None;
    }
    if said.iter().any(|s| PAPER.contains(s)) {
        files.retain(|f| !on_paper(&project.join(f)));
    }
    let present = present_plugins(&entry, caller, project);
    // what is on and not said yet: no manifest is read for the rest
    let open = |r: &&Value| {
        let name = jget(r, &["skill"]).as_str().unwrap_or("");
        name.split(':').next().is_some_and(|p| present.contains(p))
            && !said.iter().any(|s| s.trim_start_matches(MUTE) == name)
    };
    let rows: Vec<&Value> = table().iter().filter(open).collect();
    let next = fitting(&rows, project, &files, prompt, work).into_iter().next()?;
    let lang = language(project, data.get("prompt").and_then(Value::as_str));
    let whole = folder(next.name, project, &entry).and_then(|f| full_text(&next, &f, &lang));
    // no user could type it in a sub-agent: recorded, so that the folder is not looked for again, but not said
    let mute = whole.is_none() && agent.is_some();
    let line = || fit(&line_text(KEY, &lang, &[("skill", next.name), ("what", &next.what)]));
    let out = whole.unwrap_or_else(line);
    let note = if mute { format!("{MUTE}{}", next.name) } else { next.name.to_owned() };
    let mut won = false;
    let saved = store.update(sid, |e| {
        won = record(e, who, &note, false);
        if let Some(l) = sub_map(e, "last").filter(|_| won) {
            l.insert(KEY.into(), pyjson::f64_value(now()));
        }
    });
    (saved && won && !mute).then_some(out)
}

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> [&'static qlib::re::StaticRe; 5] {
    [&FILE_END, &RUNS, &REMARK, &WRITE_IT, &WRITTEN]
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn project(files: &[(&str, &str)]) -> Tmp {
        let t = Tmp(qfs::temp_dir("qhook-stack-").unwrap());
        for (name, body) in files {
            std::fs::write(t.0.join(name), body).unwrap();
        }
        t
    }

    fn found(files: &[(&str, &str)]) -> Vec<(&'static str, String)> {
        stack(&project(files).0).into_iter().map(|s| (s.name, s.what)).collect()
    }

    #[test]
    fn a_file_name_is_enough() {
        for (file, skill) in [
            ("main.tf", "q-stack:infra"),
            ("Chart.yaml", "q-stack:infra"),
            ("Dockerfile", "q-stack:infra"),
            ("next.config.mjs", "q-stack:frontend"),
            ("nuxt.config.ts", "q-stack:frontend"),
            ("angular.json", "q-stack:frontend"),
            ("manage.py", "q-stack:backend"),
            ("artisan", "q-stack:backend"),
            ("nest-cli.json", "q-stack:backend"),
            ("pubspec.yaml", "q-stack:mobile"),
            ("dbt_project.yml", "q-stack:data"),
            ("firebase.json", "q-stack:backend"),
            ("sfdx-project.json", "q-stack:backend"),
            ("airflow.cfg", "q-stack:data"),
            ("Podfile", "q-stack:mobile"),
            ("shopify.app.toml", "q-stack:backend"),
        ] {
            assert_eq!(found(&[(file, "")]), [(skill, file.to_owned())]);
        }
    }

    #[test]
    fn the_content_of_a_manifest() {
        let dep = |name: &str| format!(r#"{{"dependencies": {{"left-pad": "1", "{name}": "1"}}}}"#);
        for (name, skill) in [
            ("react", "frontend"),
            ("next", "frontend"),
            ("vue", "frontend"),
            ("nuxt", "frontend"),
            ("@angular/core", "frontend"),
            ("@playwright/test", "frontend"),
            ("@nestjs/core", "backend"),
            ("express", "backend"),
            ("fastify", "backend"),
            ("hono", "backend"),
            ("react-native", "mobile"),
            ("expo", "mobile"),
        ] {
            let hits = found(&[("package.json", &dep(name))]);
            assert_eq!(hits, [(format!("q-stack:{skill}").as_str(), "package.json".to_owned())], "{name}");
        }
        for (file, body) in [
            ("pyproject.toml", "[project]\ndependencies = [\"httpx\", \"FastAPI>=0.1\"]\n"),
            ("pyproject.toml", "[tool.poetry.dependencies]\ndjango = \"^5\"\n"),
            ("requirements.txt", "httpx\nflask==3.0\n"),
            ("pom.xml", "<groupId>org.springframework.boot</groupId>"),
            ("build.gradle", "id 'org.springframework.boot' version '3'"),
            ("build.gradle.kts", "id(\"org.springframework.boot\")"),
            ("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\">"),
            ("composer.json", r#"{"require": {"laravel/framework": "^11"}}"#),
            ("Gemfile", "source 'x'\n  gem \"rails\", '~> 8'\n"),
        ] {
            assert_eq!(found(&[(file, body)]), [("q-stack:backend", file.to_owned())], "{body}");
        }
        // the same rows serve the line that offers q-stack while it is off
        for (file, body, skill) in [
            ("requirements.txt", "pandas>=3\n", "q-stack:data"),
            ("pyproject.toml", "[tool.poetry.dependencies]\npandas = \"^3\"\n", "q-stack:data"),
            ("build.gradle.kts", "id(\"com.android.application\")", "q-stack:mobile"),
        ] {
            assert_eq!(found(&[(file, body)]), [(skill, file.to_owned())], "{body}");
        }
        let apart = found(&[("requirements.txt", "flask\n"), ("requirements-dev.txt", "pandas\n")]);
        assert_eq!(apart, [("q-stack:backend", "requirements.txt".to_owned())]);
        let apart = found(&[("pyproject.toml", "dependencies = [\"pandas\"]\n"), ("requirements.txt", "fastapi\n")]);
        assert_eq!(apart, [("q-stack:backend", "requirements.txt".to_owned())]);
        // React Native also lists react: that is no web UI
        let both = found(&[("package.json", r#"{"dependencies": {"react": "1"}, "devDependencies": {"expo": "1"}}"#)]);
        assert_eq!(both, [("q-stack:mobile", "package.json".to_owned())]);
    }

    #[test]
    fn nothing_to_say() {
        let huge = format!("{{\"dependencies\": {{\"react\": \"1\"}}, \"x\": \"{}\"}}", "y".repeat(MAX_MANIFEST as usize));
        for (file, body) in [
            ("package.json", r#"{"name": "react", "dependencies": {"left-pad": "1"}}"#),
            ("package.json", "{ broken"),
            ("package.json", "[1]"),
            ("package.json", &huge),
            ("requirements.txt", "flask-login\npytest-django\n# flask\n"),
            ("Gemfile", "gem 'rails-i18n'"),
            ("App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">"),
            ("composer.json", r#"{"require": {"php": "^8"}}"#),
            ("README.md", "react"),
        ] {
            assert!(found(&[(file, body)]).is_empty(), "{file}");
        }
        let folder = project(&[]);
        std::fs::create_dir(folder.0.join("Dockerfile")).unwrap();
        assert!(stack(&folder.0).is_empty() && stack(&folder.0.join("gone")).is_empty());
    }

    fn first(files: &[(&str, &str)], rel: &str) -> Vec<&'static str> {
        fitting(&table().iter().collect::<Vec<_>>(), &project(files).0, &[rel.to_owned()], "", false).into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn the_skills_of_a_file() {
        for (rel, skill) in [
            ("src/a.py", "q-lang:python"),
            ("a.ts", "q-lang:typescript"),
            ("a.mts", "q-lang:typescript"),
            ("a.js", "q-lang:javascript"),
            ("a.JSX", "q-lang:javascript"),
            ("a.mjs", "q-lang:javascript"),
            ("a.html", "q-lang:html"),
            ("a.vue", "q-lang:html"),
            ("a.scss", "q-lang:css"),
            ("A.java", "q-lang:java"),
            ("a.cs", "q-lang:csharp"),
            ("a.php", "q-lang:php"),
            ("a.kt", "q-lang:kotlin"),
            ("a.swift", "q-lang:swift"),
            ("db/a.sql", "q-lang:sql"),
            ("a.go", "q-code:go"),
            ("src/a.hpp", "q-code:cpp"),
            ("a.zig", "q-lang:zig"),
            ("deploy/Dockerfile", "q-stack:infra"),
        ] {
            assert_eq!(first(&[], rel), [skill], "{rel}");
        }
        for rel in ["a.rs", "a.md", "Makefile", "migrations", "a.h", "package.json"] {
            assert!(first(&[], rel).is_empty(), "{rel}");
        }
        assert_eq!(first(&[], "app/migrations/0001_initial.py"), ["q-lang:sql", "q-lang:python"]);
        assert_eq!(first(&[], "views/a.blade.php"), ["q-lang:html"], "a page, not PHP code");
    }

    #[test]
    fn a_script_counts_when_it_is_the_work() {
        let of = |rel: &str, work: bool| -> Vec<&str> {
            let files = [rel.to_owned()];
            fitting(&table().iter().collect::<Vec<_>>(), &project(&[]).0, &files, "", work).into_iter().map(|s| s.name).collect()
        };
        for rel in ["tools/build.sh", "a.bash", "a.PS1", "lib.psm1", "run.bat", "run.cmd"] {
            assert_eq!(of(rel, true), ["q-code:script"], "{rel}");
            assert!(of(rel, false).is_empty(), "{rel} is only read");
        }
        for rel in ["a.shtml", "sh", "script.md", "a.fish"] {
            assert!(of(rel, true).is_empty(), "{rel}");
        }
        for rel in ["out/film.srt", "film.vi.vtt"] {
            assert_eq!(of(rel, false), ["q-video:subtitle"], "{rel}");
        }
        assert!(of("film.ass", true).is_empty() && of("srt", true).is_empty());
    }

    #[test]
    fn gsap_comes_with_a_file_that_uses_it() {
        let deps = ("package.json", r#"{"dependencies": {"react": "1", "gsap": "3"}}"#);
        for (rel, body) in [
            ("a.tsx", "import { useRef } from 'react';\nimport gsap from \"gsap\";\n"),
            ("a.jsx", "import { useGSAP } from '@gsap/react'"),
            ("a.js", "import { ScrollTrigger } from 'gsap/ScrollTrigger';"),
            ("a.mjs", "const { gsap } = require('gsap/dist/gsap');"),
            ("a.ts", "const m = await import('gsap');"),
            ("a.vue", "<script setup>\nimport 'gsap'\n</script>"),
            ("a.html", "<script>gsap.timeline().to('.a', {x: 1})</script>"),
        ] {
            assert_eq!(first(&[deps, (rel, body)], rel).first(), Some(&"q-motion:gsap"), "{rel}");
        }
        // the project has gsap, this file does not
        for (rel, body) in [
            ("a.tsx", "import React from 'react';\n// no gsap here"),
            ("a.js", "import x from './gsap-config'; import y from 'gsapify'; mygsap.to(1)"),
            ("a.html", "<p>gsap</p>"),
            ("a.md", "import gsap from 'gsap'"),
        ] {
            assert!(!first(&[deps, (rel, body)], rel).contains(&"q-motion:gsap"), "{rel}");
        }
        assert!(!first(&[deps], "new.tsx").contains(&"q-motion:gsap"), "a file still to be written");
        assert_eq!(first(&[deps, ("a.tsx", "import gsap from 'gsap'")], "a.tsx"), ["q-motion:gsap", "q-stack:frontend", "q-lang:typescript"]);
    }

    #[test]
    fn a_call_is_no_file() {
        let p = project(&[("main.go", "")]);
        let of = |s: &str| named_files(&p.0, s, None, false);
        for s in ["db.sql(query) trả sai", "why does this.state.go(1) fail?", "el.css(style)を直す", "$.html(x)", "history.go(-1)"] {
            assert!(of(s).is_empty(), "{s}: {:?}", of(s));
        }
        assert_eq!(of("fix main.go(120)"), ["main.go"], "a file that is there, with a line");
        assert_eq!(of("viết db.sql (bảng đơn) và src/a.sql(mới)"), ["db.sql", "src/a.sql"]);
        assert_eq!(of("a.py(12行目) [x](q.sql)"), ["a.py", "q.sql"]);
        for (s, file) in [
            ("style.css(12行目)を直す", "style.css"),
            ("sửa schema.sql(bảng users)", "schema.sql"),
            ("index.html(12行目)の色", "index.html"),
            ("sửa style.css(dòng 12) và gửi lại", "style.css"),
            ("fix index.html(line 12)", "index.html"),
            ("fix index.html(L12-20)", "index.html"),
            ("schema.sql(bang don hang)", "schema.sql"),
        ] {
            assert_eq!(of(s), [file], "{s}");
        }
        for s in ["$.html(a, b)", "x.go(a + b)", "db.sql(new Query(x))", "el.css({color: red})", "db.sql(q => q)", "el.css(style"] {
            assert!(of(s).is_empty(), "{s}: {:?}", of(s));
        }
    }

    #[test]
    fn an_address_that_ends_in_sh_is_no_script() {
        let p = project(&[("b.sh", "")]);
        let of = |s: &str| named_files(&p.0, s, None, false);
        for s in [
            "bun.sh là gì",
            "astral.sh の料金を比較して",
            "so sánh fly.sh với render",
            "viết bài so sánh bun.sh với deno",
            "write a post about astral.sh",
            "is bun.sh down?",
            "bun.sh の記事を書いて",
            "tạo tài khoản. fly.sh có miễn phí không?",
            "add a link to astral.sh",
            "add bun.sh to the list",
            "add `bun.sh` to our comparison table",
            "change host to fly.sh",
            "fix astral.sh link in README",
            "create an account in fly.sh",
            "thêm bun.sh vào bảng",
            "thêm liên kết tới bun.sh",
            "tạo tài khoản trên fly.sh",
            "bun.sh の更新情報を教えて",
            "astral.sh の作成者は誰",
            "一覧に bun.sh を追加して",
        ] {
            assert!(of(s).is_empty(), "{s}: {:?}", of(s));
        }
        for (s, file) in [
            ("viết deploy.sh giúp em", "deploy.sh"),
            ("tạo script tên `backup.sh`", "backup.sh"),
            ("thêm kiểm tra tham số vào deploy.sh", "deploy.sh"),
            ("fix build.sh", "build.sh"),
            ("Write a shell script named backup.sh", "backup.sh"),
            ("add a dry run to deploy.sh", "deploy.sh"),
            ("backup.shを作成して", "backup.sh"),
            ("deploy.sh に引数の確認を追加して", "deploy.sh"),
            ("deploy.sh の更新をお願い", "deploy.sh"),
            ("add a flag to list hosts to deploy.sh", "deploy.sh"),
            ("create list.sh in the docs folder", "list.sh"),
            ("thêm bước kiểm tra tài khoản và quyền vào deploy.sh", "deploy.sh"),
            ("b.sh chạy lỗi gì?", "b.sh"),
            ("so sánh tools/build.sh với bản cũ", "tools/build.sh"),
            ("what does scripts/new.sh do", "scripts/new.sh"),
            ("run.bat là gì", "run.bat"),
        ] {
            assert_eq!(of(s), [file], "{s}");
        }
    }

    #[test]
    fn the_framework_comes_before_the_language() {
        let web = [("package.json", r#"{"dependencies": {"react": "1"}}"#), ("manage.py", "")];
        assert_eq!(first(&web, "src/a.tsx"), ["q-stack:frontend", "q-lang:typescript"]);
        assert_eq!(first(&web, "src/a.py"), ["q-stack:backend", "q-lang:python"]);
        assert_eq!(first(&web, "styles/a.css"), ["q-stack:frontend", "q-lang:css"]);
        assert!(first(&web, "README.md").is_empty(), "a file of another kind says nothing about the framework");
    }

    #[test]
    fn the_first_file_named_comes_first() {
        let flask = project(&[("requirements.txt", "flask\n")]);
        let of = |files: &[&str]| -> Vec<&str> {
            let files: Vec<String> = files.iter().map(|f| (*f).to_owned()).collect();
            fitting(&table().iter().collect::<Vec<_>>(), &flask.0, &files, "", false).into_iter().map(|s| s.name).collect()
        };
        assert_eq!(of(&["static/a.css", "app.py"]), ["q-lang:css", "q-stack:backend", "q-lang:python"]);
        assert_eq!(of(&["app.py", "static/a.css"]), ["q-stack:backend", "q-lang:python", "q-lang:css"]);
    }

    #[test]
    fn two_that_fit_stand_by_name() {
        let deps = r#"{"dependencies": {"react": "1", "@nestjs/core": "1"}}"#;
        let both = [("package.json", deps), ("main.tf", ""), ("pubspec.yaml", ""), ("dbt_project.yml", "")];
        let names: Vec<&str> = found(&both).into_iter().map(|(s, _)| s).collect();
        assert_eq!(names, ["q-stack:backend", "q-stack:data", "q-stack:frontend", "q-stack:infra", "q-stack:mobile"]);
        assert_eq!(first(&both, "src/a.ts"), ["q-stack:backend", "q-stack:frontend", "q-lang:typescript"]);
        assert_eq!(first(&both, "src/a.tsx"), ["q-stack:frontend", "q-lang:typescript"], "no server code in a .tsx");
    }

    #[test]
    fn rows_with_words_and_with_names_that_start_with_a_dot() {
        const ROWS: &str = r#"[{"skill": "q-x:ci", "name": "CI", "files": [".gitlab-ci.yml", ".dockerignore", ".py"]},
            {"skill": "q-x:doubt", "name": "doubt", "words": ["pre-mortem", "phản biện", "悪魔の代弁者"]},
            {"skill": "q-x:tool", "name": "tools", "files": ["*.tool.py"]},
            {"skill": "q-x:ios", "name": "iOS", "project": [{"for": [".m"], "root": ["*.xcodeproj"]}]}]"#;
        let rows: &'static [Value] = pyjson::loads(ROWS).unwrap().as_array().unwrap().clone().leak();
        let p = project(&[]);
        let of = |file: &str, prompt: &str| -> Vec<&str> {
            let files: Vec<String> = Some(file.to_owned()).filter(|f| !f.is_empty()).into_iter().collect();
            fitting(&rows.iter().collect::<Vec<_>>(), &p.0, &files, prompt, false).into_iter().map(|s| s.name).collect()
        };
        for file in [".gitlab-ci.yml", "sub/.dockerignore", "a.PY"] {
            assert_eq!(of(file, ""), ["q-x:ci"], "{file}");
        }
        assert!(of("a.yml", "").is_empty() && of("gitlab-ci.yml", "").is_empty());
        for prompt in ["Phản  biện giúp kế hoạch này", "run a Pre-Mortem.", "悪魔の代弁者をお願いします"] {
            assert_eq!(of("", prompt), ["q-x:doubt"], "{prompt}");
        }
        assert!(of("", "phan bien, premortem, pre-mortems").is_empty(), "whole words, with their marks");
        assert!(of("a.m", "").is_empty());
        std::fs::create_dir(p.0.join("App.xcodeproj")).unwrap();
        assert_eq!(of("a.m", ""), ["q-x:ios"], "an Xcode project is a folder");
        assert_eq!(of("a.tool.py", ""), ["q-x:tool"], "a name says more than an extension");
        assert_eq!(of("a.py", "phản biện"), ["q-x:doubt", "q-x:ci"], "what the user says comes first");
    }

    #[test]
    fn a_header_counts_in_a_cpp_project() {
        for (cmake, cxx) in [
            ("cmake_minimum_required(VERSION 3.20)\nproject(demo CXX)\n", true),
            ("project(demo)\n", true),
            ("project(demo VERSION 1.0 LANGUAGES C CXX)\n", true),
            ("project(demo C)\nenable_language(CXX)\n", true),
            ("project(demo C)\n", false),
            ("project(demo VERSION 1.0 LANGUAGES C)\nadd_library(a a.c)\n", false),
        ] {
            assert_eq!(first(&[("CMakeLists.txt", cmake)], "a.h") == ["q-code:cpp"], cxx, "{cmake}");
        }
    }

    #[test]
    fn data_infrastructure_and_mobile_files() {
        for (file, body, rel, skills) in [
            ("requirements.txt", "pandas==3.0\n", "load.py", &["q-stack:data", "q-lang:python"][..]),
            ("requirements.txt", "apache-airflow[postgres]>=3\n", "jobs/a.py", &["q-stack:data", "q-lang:python"]),
            ("pyproject.toml", "dependencies = [\"scikit-learn>=1.8\"]\n", "a.py", &["q-stack:data", "q-lang:python"]),
            ("requirements.txt", "flask\npandas\n", "app.py", &["q-stack:backend", "q-lang:python"]),
            ("requirements.txt", "pandas\nflask\n", "app.py", &["q-stack:backend", "q-lang:python"]),
            ("requirements.txt", "flask\npyspark\n", "app.py", &["q-stack:backend", "q-stack:data", "q-lang:python"]),
            ("pyproject.toml", "[[tool.mypy.overrides]]\nmodule = \"pandas.*\"\n", "a.py", &["q-lang:python"]),
            ("requirements.txt", "pandas-stubs\n", "a.py", &["q-lang:python"]),
            ("README.md", "", "dags/daily.py", &["q-stack:data", "q-lang:python"]),
            ("README.md", "", "eda.ipynb", &["q-stack:data"]),
            ("README.md", "", ".github/workflows/ci.yml", &["q-stack:infra"]),
            ("README.md", "", "deploy/k8s/web.yaml", &["q-stack:infra"]),
            ("README.md", "", ".github/PULL_REQUEST_TEMPLATE.md", &[]),
            ("README.md", "", ".github/dependabot.yml", &[]),
            ("README.md", "", ".github/actions/setup/action.yml", &["q-stack:infra"]),
            ("pyproject.toml", "dependencies = [\n  \"httpx[http2]\",\n  \"pandas\",\n]\n", "a.py", &["q-stack:data", "q-lang:python"]),
            ("pyproject.toml", "dependencies = [\"scikit-learn\", \"numpy\"]\n", "a.py", &["q-stack:data", "q-lang:python"]),
            ("pyproject.toml", "dependencies = [\"httpx\"]\nkeywords = [\"pandas\"]\n", "a.py", &["q-lang:python"]),
            ("README.md", "", "x.github/workflows/ci.yml", &[]),
            ("README.md", "", "overlays/prod/kustomization.yml", &["q-stack:infra"]),
            ("requirements.txt", "Flask-Login\npandas\n", "app.py", &["q-lang:python"]),
            ("pyproject.toml", "[tool.ruff.lint.flake8-import-conventions.aliases]\npandas = \"pd\"\n", "a.py", &["q-lang:python"]),
            ("pyproject.toml", "module = [\"pandas\", \"numpy\"]\nkeywords = [\"transformers\"]\n", "a.py", &["q-lang:python"]),
            ("README.md", "", "pkg/k8s/client.go", &["q-code:go"]),
            ("README.md", "", "dags/README.md", &[]),
            ("README.md", "", "src/workflows/run.yml", &[]),
            ("build.gradle.kts", "alias(libs.plugins.android.application) apply false", "app/A.kt", &["q-stack:mobile", "q-lang:kotlin"]),
            ("build.gradle", "id 'com.android.library'", "lib/A.kt", &["q-stack:mobile", "q-lang:kotlin"]),
            ("build.gradle", "classpath 'com.android.tools.build:gradle:8.1.0'", "A.kt", &["q-stack:mobile", "q-lang:kotlin"]),
            ("build.gradle.kts", "kotlin(\"jvm\")", "A.kt", &["q-lang:kotlin"]),
            ("Podfile", "", "ios/A.swift", &["q-stack:mobile", "q-lang:swift"]),
        ] {
            assert_eq!(first(&[(file, body)], rel), skills, "{file} {body} {rel}");
        }
    }

    #[test]
    fn files_named_in_a_prompt_or_a_command() {
        let p = project(&[("a.py", ""), ("Dockerfile", ""), ("tool.py", ""), ("b.sql", "")]);
        let prompt = |s: &str| named_files(&p.0, s, None, false);
        assert_eq!(prompt("Sửa hàm total trong src/new.py, rồi chạy test."), ["src/new.py"]);
        assert_eq!(prompt("a.pyを修正してください"), ["a.py"]);
        assert_eq!(prompt("sửa .github/workflows/ci.yml"), [".github/workflows/ci.yml"]);
        assert!(prompt("sửa .venv/lib/a.py").is_empty());
        assert_eq!(prompt("fix `a.py:12` and Dockerfile."), ["a.py", "Dockerfile"]);
        for none in ["dùng Node.js và next.js", "xem https://example.com/x/a.py", "sửa ../other/a.py", "viết mail cho sếp", "/etc/x.py", "v1.2"] {
            assert!(!prompt(none).iter().any(|f| f.ends_with("py") || f.ends_with("js")), "{none}: {:?}", prompt(none));
        }
        for none in [
            "dùng React.js/Next.js và TensorFlow.js", "xem example.com/x/a.py", "https://example.com/search?q=main.py",
            "chạy spark.sql(\"select 1\")", "sửa myDockerfile", "~/work/a.py", "đuôi .py", "*.py",
        ] {
            assert!(prompt(none).is_empty(), "{none}: {:?}", prompt(none));
        }
        assert!(prompt(&format!("gửi an{}host.cc", '@')).is_empty(), "a mail address");
        assert_eq!(prompt("a.pyとb.sqlを直して"), ["a.py", "b.sql"]);
        assert_eq!(prompt("修正対象はsrc/x.test.tsです。https://example.com/a.pyを見て"), ["src/x.test.ts"]);
        assert_eq!(prompt("集計_tool.pyとmy.app/src/a.py")[1], "my.app/src/a.py");
        assert_eq!(prompt("集計_tool.pyを直して"), ["集計_tool.py"]);
        assert_eq!(prompt("このDockerfileを直して"), ["Dockerfile"]);
        assert_eq!(prompt("docs/設計/a.pyと設計.sql")[0], "docs/設計/a.py");
        assert_eq!(prompt("sửa báo_cáo.py và a.py(dòng 3)"), ["báo_cáo.py", "a.py"]);
        let long = format!("{} sửa a.py", "a/b:c-d".repeat(500));
        assert_eq!(prompt(&long), ["a.py"], "a long run without a name does not stop the search");
        let command = |s: &str| named_files(&p.0, s, None, true);
        assert_eq!(command("cat a.py gone.py && sed -n 1,5p b.sql"), ["a.py", "b.sql"]);
        assert_eq!(command("python3 -m pytest a.py"), ["a.py"]);
        assert!(command("python3 -I tool.py --x && node 'tool.py'; ls *.py").is_empty());
    }

    #[test]
    fn the_record_of_who_knows_what() {
        let mut e = Obj::new();
        assert!(record(&mut e, MAIN, "q-lang:python", false) && !record(&mut e, MAIN, "q-lang:python", false));
        assert!(record(&mut e, "a1", "q-lang:python", false), "a sub-agent has its own context");
        assert!(record(&mut e, MAIN, "q-design:deck", true), "a skill for paper takes no place");
        for s in ["q-lang:sql", "q-lang:css", "q-lang:html", "q-code:go"] {
            assert!(record(&mut e, MAIN, s, false), "{s}");
        }
        assert!(!record(&mut e, MAIN, "q-lang:php", false), "five are enough");
        assert!(record(&mut e, MAIN, "q-lang:php", true), "but what the user typed is noted");
        for n in 0..30 {
            record(&mut e, &format!("b{n}"), "q-lang:sql", false);
        }
        assert_eq!(e.get(SAID).unwrap().as_object().unwrap().len(), MAX_AGENTS);
        assert!(!said_to(&e, MAIN).is_empty() && said_to(&e, "a1").is_empty());
        forget(&mut e, false);
        assert!(said_to(&e, MAIN).is_empty() && !said_to(&e, "b29").is_empty());
        forget(&mut e, true);
        assert!(e.is_empty());
    }

    /// Each hit costs a whole skill text: the cases of the neighbours stay silent, and every language has a way in.
    #[test]
    fn the_words_of_a_skill_fit_its_own_trigger_cases() {
        let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
        for row in table().iter().filter(|r| !jget(r, &["words"]).is_null()) {
            let (plugin, skill) = jget(row, &["skill"]).as_str().and_then(|s| s.split_once(':')).unwrap();
            let file = plugins.join(plugin).join("evals").join(format!("{skill}.triggers.json"));
            let cases = pyjson::loads(&std::fs::read_to_string(file).unwrap()).unwrap();
            let mut found = std::collections::BTreeMap::new();
            for case in jget(&cases, &["cases"]).as_array().unwrap() {
                let get = |key: &str| jget(case, &[key]).as_str().unwrap_or("");
                let hit = said(row, get("query"));
                if jget(case, &["on_topic"]).as_bool() == Some(true) {
                    // requests for tests come in few forms: each case is one that was missed before
                    assert!(hit || skill != "test", "{}: {}", get("id"), get("query"));
                    *found.entry(get("lang")).or_insert(0) += usize::from(hit);
                } else {
                    assert!(!hit, "{}: {}", get("id"), get("query"));
                }
            }
            assert!(found.len() == 3 && found.values().all(|n| *n > 0), "{skill}: {found:?}");
        }
    }

    /// Written before the patterns: "recording" and "video" stand in many requests that want no text.
    #[test]
    fn a_recording_that_shall_become_text_brings_transcribe() {
        let row = table().iter().find(|r| jget(r, &["skill"]).as_str() == Some("q-write:transcribe")).unwrap();
        let wrong = |list: &[&str], want: bool| list.iter().filter(|q| said(row, q) != want).map(|q| (*q).to_owned()).collect::<Vec<_>>();
        let asked = [
            "Em gỡ băng buổi phỏng vấn khách hàng hôm qua cho anh, file ở Downloads/pv.wav nhé",
            "Chuyển mấy đoạn voice trong thư mục zalo thành text giúp mình",
            "Nghe file cuoc-hop-thang-12.mp3 rồi ghi lại từng người nói gì",
            "Anh có video họp dài 1 tiếng rưỡi, chép ra chữ có mốc thời gian cho anh",
            "Nhờ bạn bóc băng 12 file ghi âm trong thư mục phong-van",
            "go bang giup anh file ghi am hop tuan nay",
            "この音声ファイルをテキスト化してもらえますか。日本語とベトナム語が混ざっています",
            "昨日の打ち合わせの録音を文字起こしお願いします",
            "インタビュー動画の書き起こしを作成してほしい、話者も分けて",
            "ボイスメモを文字にしてください",
            "会議の録画データから誰が何を話したかをテキストで出して",
            "セミナー音声を全部文字起こしして、タイムスタンプ付きで",
            "Can you transcribe yesterday's client call? It's in calls/0412.m4a",
            "Turn this voice memo into text please, it's mostly Vietnamese",
            "I've got six interview recordings, get me transcripts with speaker labels",
            "Transcribe lecture03.mp4 locally, nothing should leave my laptop",
            "Convert the audio from our board meeting to text and tell me who said what",
            "Type up what's said in standup.mp3",
            "Đã thu âm xong, giờ gỡ băng giúp anh",
            "Anh có 3 tiếng ghi âm hội thảo, làm ra bản text đầy đủ cho anh",
            "録音ファイルを聞いて、発言内容を文章にしてください",
            "動画の中で話している内容を全部書き出して",
            "Need this Zoom recording transcribed by tonight",
            "Listen to the recording and tell me what each person said, as text",
        ];
        let other = [
            "Refactor the transcribe function so that it accepts a language argument",
            "Đã gỡ băng rồi, giờ tóm tắt giúp anh các quyết định chính",
            "Dưới đây là transcript buổi họp, viết lại thành biên bản",
            "Thêm nút ghi âm vào app React Native, bấm giữ để thu",
            "Video nền trang chủ bị giật trên Safari, sửa giúp",
            "Viết unit test cho module speech_to_text.py",
            "文字起こし済みのテキストを要約してください",
            "アプリに録音機能を追加したい、停止ボタンも必要",
            "文字起こしサービスの料金を比較して表にして",
            "The transcript is in notes/call.txt, pull out the action items",
            "Our app uploads audio files to S3 and the upload fails over 50 MB",
            "Fix the bug where the recording indicator stays on after the call ends",
            "Không cần gỡ băng đâu, chỉ cần cắt file audio làm hai",
            "この文字起こしを英語に翻訳してください",
            "文字起こしは終わったので、録音を削除してください",
            "動画の文字に影を付けてください",
            "We already transcribed the call; draft the follow-up mail",
            "Don't transcribe the recording, just trim the silence",
        ];
        assert_eq!((wrong(&asked, true), wrong(&other, false)), (vec![], vec![]));
    }

    #[test]
    fn a_refused_thing_brings_no_skill() {
        let row = table().iter().find(|r| jget(r, &["skill"]).as_str() == Some("q-design:liquid-glass")).unwrap();
        let hit = |q: &str| said(row, q);
        for q in [
            "Turn the header into liquid glass",
            "Replace the toolbar background with liquid glass",
            "I don't know how to add liquid glass to the dock, help",
            "Don't use a flat bar, make it liquid glass",
            "Bỏ nền đặc, thay bằng liquid glass",
            "Không biết cách thêm liquid glass vào navbar, giúp mình",
            "リキッドグラスのドックの影を消してください",
        ] {
            assert!(hit(q), "{q}");
        }
        for q in [
            "Do not use liquid glass here, keep it flat",
            "Get rid of the liquid glass effect",
            "Bỏ hiệu ứng liquid glass đi, dùng nền đặc",
            "リキッドグラスはやめて、普通の背景にしてください",
            "What is liquid glass?",
            "Liquid glass coating for car windows",
        ] {
            assert!(!hit(q), "{q}");
        }
    }

    #[test]
    fn a_refusal_of_gsap_or_its_price_brings_no_skill() {
        let row = table().iter().find(|r| jget(r, &["skill"]).as_str() == Some("q-motion:gsap")).unwrap();
        for (q, want) in [
            ("viết hiệu ứng cuộn bằng gsap", true),
            ("không dùng CSS, dùng gsap", true),
            ("sao gsap không chạy trên mobile?", true),
            ("animation không chạy với gsap, sửa giúp", true),
            ("bỏ marker trong gsap timeline", true),
            ("thay hiệu ứng CSS bằng gsap", true),
            ("remove the gsap markers and fix the timeline", true),
            ("don't use gsap.from in a loop, use a stagger", true),
            ("no css transitions, use gsap", true),
            ("the page does not animate with gsap", true),
            ("GSAPでスクロールアニメーションを作って", true),
            ("GSAPのタイムラインが動かない", true),
            ("gỡ gsap ra khỏi dự án", false),
            ("đừng dùng GSAP, chỉ CSS thôi", false),
            ("thay gsap bằng css", false),
            ("do not use gsap", false),
            ("Don't use GSAP here. CSS only", false),
            ("fade the card in without gsap", false),
            ("remove gsap from package.json", false),
            ("GSAPは使わないで、CSSだけで", false),
            ("GSAP のライセンス費用は", false),
            ("gsap license for a paid product?", false),
        ] {
            assert_eq!(said(row, q), want, "{q}");
        }
    }

    #[test]
    fn every_skill_of_the_table_has_a_text_that_fits() {
        assert!(table().len() >= 16, "{}", table().len());
        for row in table() {
            let s = Skill::new(row, None).unwrap();
            let at = folder(s.name, Path::new("x"), &Obj::new()).unwrap_or_else(|| panic!("{}", s.name));
            for lang in ["vi", "en", "ja"] {
                let t = full_text(&s, &at, lang).unwrap_or_else(|| panic!("{} is too long", s.name));
                assert!(t.contains(s.name) && !t.contains("$ARGUMENTS") && !t.contains("${CLAUDE_") && !t.contains("disable-model-invocation"), "{t}");
                assert!(text::len(&t) > 1000, "{}", s.name);
                let rules = strs(jget(row, &["rules"]));
                assert_eq!(t.contains("\n\nRules of this skill for the code"), !rules.is_empty(), "{}", s.name);
                assert!(rules.iter().all(|r| t.contains(&format!("\n- {r}"))), "{}", s.name);
            }
        }
    }

    #[test]
    fn where_the_folder_of_a_skill_lies() {
        let t = project(&[]);
        let make = |rel: &str| {
            let at = t.0.join(rel).join("skills/python");
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("SKILL.md"), "x").unwrap();
            at
        };
        let find = |own: &str| folder_near(&t.0.join(own), &t.0.join("home"), "q-lang:python", Path::new("/w"));
        assert_eq!(find("market/q-core"), None);
        let at = make("market/q-lang");
        assert_eq!(find("market/q-core"), Some(at), "next to q-core");
        let at = make("cache/q-lang/4.1.0");
        assert_eq!(find("cache/q-core/4.1.0"), Some(at), "the cache: plugin, then version");
        assert_eq!(find("cache/q-core/4.0.0"), None, "not the text of another version");
        let at = make("synced/plugin_01");
        std::fs::create_dir(t.0.join("synced/plugin_01/.claude-plugin")).unwrap();
        std::fs::write(t.0.join("synced/plugin_01/.claude-plugin/plugin.json"), r#"{"name": "q-lang"}"#).unwrap();
        assert_eq!(find("synced/plugin_02"), Some(at), "synced: by the name in plugin.json");
    }

    #[test]
    fn where_claude_code_recorded_the_plugin() {
        let home = project(&[]);
        std::fs::create_dir(home.0.join("plugins")).unwrap();
        let list = r#"{"plugins": {"q-lang@qkit": [{"scope": "project", "projectPath": "/w/one", "installPath": "/c/1"},
                       {"scope": "user", "installPath": "/c/2"}], "q-lang-x@qkit": [{"installPath": "/c/3"}]}}"#;
        std::fs::write(home.0.join("plugins/installed_plugins.json"), list).unwrap();
        let at = |p: &str| recorded_root(&home.0, "q-lang", Path::new(p));
        assert_eq!(at("/w/one"), Some(PathBuf::from("/c/1")));
        assert_eq!(at("/w/two"), Some(PathBuf::from("/c/2")));
        assert_eq!(recorded_root(&home.0, "q-stack", Path::new("/w/one")), None);
    }
}
