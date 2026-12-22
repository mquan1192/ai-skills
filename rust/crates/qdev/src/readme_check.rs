//! Port of tools/readme_check.py @03ec61a5b666 (RS-16): READMEs agree with marketplace.json and stay within the
//! README limits of tools/budget.json (key "readme").
//!
//! Root README against .claude-plugin/marketplace.json: every plugin is named, a count of plugins is right, file names
//! and tags carry the bundle version. A difference is a warning, with --strict an error.
//! Limits, each at its level of budget.json "readme.level": size, skill_size, pair (VI / EN with the same structure),
//! images (the file and its spec exist), sections (icons of a plugin README), icons, version.
//! Always warnings: a long summary section, a large SVG. --strict makes every limit but skill_size an error.

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const READMES: [&str; 2] = ["README.md", "README.en.md"];
const NUMBERS: [(&str, i64); 18] = [
    ("hai", 2), ("ba", 3), ("bốn", 4), ("năm", 5), ("sáu", 6), ("bảy", 7), ("tám", 8), ("chín", 9), ("mười", 10),
    ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10),
];
/// x.y.z; a following "-portable.zip" is not part of it.
const SEMVER: &str = r"\d+\.\d+\.\d+(?![\d.]*\d)";
const LEVEL_KEYS: [&str; 7] = ["size", "skill_size", "pair", "images", "sections", "icons", "version"];
/// `--strict` does not raise these.
const STRICT_KEEPS: [&str; 1] = ["skill_size"];
const LANGS: [&str; 3] = [".vi", ".en", ".ja"];
const SPEC_EXT: [&str; 2] = [".json", ".csv"];

re_static!(HEAD_VERSION, r"(?<![\w.])(phiên bản|version)\s+v?(\d+\.\d+\.\d+(?![\d.]*\d))", I);
re_static!(BARE_TAG, r"(?<![\w./-])v(\d+\.\d+\.\d+(?![\d.]*\d))\b");
re_static!(IMAGE_MD, r#"!\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)"#);
re_static!(IMAGE_HTML, r#"<img\s[^>]*\bsrc=["']([^"']+)["']"#, I);
re_static!(INLINE_CODE, r"`+[^`]*`+");
re_static!(FENCE, r"^\s*(```+|~~~+)\s*(\w*)");
re_static!(HEADING, r"^(#{1,6})\s+(.*?)\s*#*\s*$");
re_static!(TABLE_RULE, r"[\s|:-]+");
re_static!(WEB, r"^([a-z][a-z0-9+.-]*:|//|#)", I);
re_static!(WORD_CHAR, r"\w");

const SPEC: Spec = Spec::new(
    "qdev readme-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::value("budget").help("budget.json (default: <root>/tools/budget.json)"),
        Opt::flag("strict").help("every difference is an error (release)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(Clone::clone)
}

/// `str(value)`.
fn show(v: &Value) -> String {
    v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned)
}

/// A version field as text; `None` when it is missing or empty.
fn version_text(v: Option<&Value>) -> Option<String> {
    v.filter(|v| pyjson::truthy(v)).map(show)
}

fn label_of(path: &Path, root: &Path) -> String {
    qlib::fs::relpath(path, root)
        .map(|r| qlib::fs::as_posix(Path::new(&r)))
        .unwrap_or_else(|_| qlib::fs::as_posix(path))
}

/// `(stem, extension with its dot)` of a file name.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if !name.trim_start_matches('.').is_empty() && name.get(..i).is_some_and(|s| !s.trim_matches('.').is_empty()) => {
            name.split_at(i)
        }
        _ => (name, ""),
    }
}

// ---------------------------------------------------------------- root README against marketplace.json

struct Counts {
    count: Re,
    versioned: Re,
}

impl Counts {
    fn new(names: &[String]) -> Result<Counts, QErr> {
        let numbers: Vec<&str> = NUMBERS.iter().map(|(w, _)| *w).collect();
        let count = format!(r"(?<![\w.-])(\d+|{})\s+(gói|plugins)\b(?!\s+(cả bộ|zip))", numbers.join("|"));
        Ok(Counts { count: Re::new(&count, I)?, versioned: versioned(names)? })
    }
}

/// `qkit-v<x.y.z>`, `<plugin>-v<x.y.z>`, `<plugin>--v<x.y.z>`.
fn versioned(names: &[String]) -> Result<Re, QErr> {
    let names: Vec<String> = names.iter().map(|n| qlib::re::escape(n)).collect();
    Re::new(&format!(r"(?<![\w.-])(qkit|{})(--?)v({SEMVER})", names.join("|")), 0)
}

fn check_file(rep: &mut Report, path: &Path, label: &str, names: &[String], version: Option<&str>, strict: bool) -> Result<(), QErr> {
    let (pats, bare_tag) = (Counts::new(names)?, re(&BARE_TAG)?);
    let mut say = |t: String| if strict { rep.error(t) } else { rep.warn(t) };
    let source = repo_lib::read_text(path)?;
    for name in names {
        if !source.contains(&format!("`{name}`")) {
            say(format!("{label}: plugin `{name}` of marketplace.json is not named; add it (with backticks)"));
        }
    }
    let total = names.len();
    for (i, line) in text::splitlines(&source, false).into_iter().enumerate() {
        let no = i + 1;
        for m in pats.count.find_iter(line) {
            let word = m.group_str(1).to_lowercase();
            // a number too long for i64 is no right count either
            let n = NUMBERS.iter().find(|(w, _)| *w == word).map_or_else(|| text::py_int(&word).unwrap_or(i64::MAX), |(_, n)| *n);
            if n >= 2 && usize::try_from(n) != Ok(total) {
                say(format!(
                    "{label}:{no}: '{}' but marketplace.json has {total} plugins; write {total} (or use another noun if \
                     this is not a count of plugins)",
                    m.as_str()
                ));
            }
        }
        let Some(version) = version else { continue };
        for m in pats.versioned.find_iter(line).iter().filter(|m| m.group_str(3) != version) {
            say(format!("{label}:{no}: {} names version {}; the bundle version is {version}", m.as_str(), m.group_str(3)));
        }
        for m in bare_tag.find_iter(line).iter().filter(|m| m.group_str(1) != version) {
            say(format!("{label}:{no}: tag v{}; the bundle version is {version}", m.group_str(1)));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- README limits

struct Heading {
    no: usize,
    level: usize,
    title: String,
}

/// One Markdown file read once: headings, figures, tables, images (outside code blocks).
struct Doc {
    path: PathBuf,
    label: String,
    size: usize,
    headings: Vec<Heading>,
    /// line, target
    images: Vec<(usize, String)>,
    mermaid: usize,
    tables: usize,
    /// line, text outside code blocks
    prose: Vec<(usize, String)>,
}

impl Doc {
    fn read(root: &Path, path: &Path) -> Result<Doc, QErr> {
        let (fence_line, heading, rule) = (re(&FENCE)?, re(&HEADING)?, re(&TABLE_RULE)?);
        let (inline, image_md, image_html) = (re(&INLINE_CODE)?, re(&IMAGE_MD)?, re(&IMAGE_HTML)?);
        let data = qlib::fs::read_bytes(path)?;
        let mut doc = Doc {
            path: path.to_path_buf(),
            label: label_of(path, root),
            size: data.len(),
            headings: Vec::new(),
            images: Vec::new(),
            mermaid: 0,
            tables: 0,
            prose: Vec::new(),
        };
        let source = String::from_utf8_lossy(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data));
        let mut fence: Option<char> = None;
        for (i, line) in text::splitlines(&source, false).into_iter().enumerate() {
            let no = i + 1;
            if let Some(m) = fence_line.match_start(line) {
                let mark = m.group_str(1).chars().next();
                if fence.is_none() {
                    fence = mark;
                    doc.mermaid += usize::from(m.group_str(2).to_lowercase() == "mermaid");
                } else if fence == mark {
                    fence = None;
                }
                continue;
            }
            if fence.is_some() {
                continue;
            }
            doc.prose.push((no, line.to_owned()));
            if let Some(h) = heading.match_start(line) {
                doc.headings.push(Heading { no, level: h.group_str(1).len(), title: h.group_str(2).to_owned() });
            }
            let s = text::strip(line);
            doc.tables += usize::from(s.contains('|') && s.contains("---") && rule.fullmatch(s).is_some());
            let plain = inline.sub("", line, 0)?;
            for pattern in [image_md, image_html] {
                doc.images.extend(pattern.find_iter(&plain).iter().map(|m| (no, m.group_str(1).to_owned())));
            }
        }
        Ok(doc)
    }

    /// Headings, figures, tables.
    fn counts(&self) -> (usize, usize, usize) {
        (self.headings.len(), self.images.len() + self.mermaid, self.tables)
    }
}

/// Text without variation selectors and zero-width joiners.
fn strip_vs(s: &str) -> String {
    s.replace(['\u{fe0f}', '\u{200d}'], "")
}

fn is_icon(c: char) -> bool {
    matches!(c, '\u{2300}'..='\u{23ff}' | '\u{2600}'..='\u{27bf}' | '\u{2b00}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}')
}

fn heading_icons(title: &str) -> Vec<String> {
    strip_vs(title).chars().filter(|c| is_icon(*c)).map(String::from).collect()
}

struct Limits<'a> {
    rep: &'a mut Report,
    cfg: &'a Map<String, Value>,
    strict: bool,
    /// The checks at level "error".
    errors: BTreeSet<&'static str>,
    icons: BTreeSet<String>,
}

impl<'a> Limits<'a> {
    fn new(rep: &'a mut Report, cfg: &'a Map<String, Value>, strict: bool) -> Limits<'a> {
        // a value of a wrong type stopped the Python script; here it must not switch a limit off
        for (key, value) in cfg.iter().filter(|(_, v)| pyjson::truthy(v)) {
            let texts = |v: &Value| v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
            let good = match key.as_str() {
                "max_bytes" | "skill_max_bytes" | "svg_max_bytes" | "summary_max_words" => value.is_u64(),
                "max_bytes_files" | "skill_max_bytes_files" | "icons" => texts(value),
                "level" | "plugin_sections" => value.is_object(),
                "summary_icon" => value.is_string(),
                _ => true,
            };
            if !good {
                rep.error(format!("budget.json readme.{key}: {} has the wrong type", pyjson::repr(value)));
            }
        }
        let mut errors = BTreeSet::new();
        for (key, value) in cfg.get("level").and_then(Value::as_object).into_iter().flatten() {
            match (LEVEL_KEYS.iter().find(|k| *k == key), value.as_str()) {
                (Some(k), Some("error")) => {
                    errors.insert(*k);
                }
                (Some(_), Some("warn")) => {}
                _ => rep.error(format!(
                    "budget.json readme.level: {}: {} is not a check with \"warn\" or \"error\" (checks: {})",
                    text::repr(key),
                    pyjson::repr(value),
                    LEVEL_KEYS.join(", ")
                )),
            }
        }
        let icons = strings(cfg.get("icons")).iter().map(|i| strip_vs(i)).collect();
        Limits { rep, cfg, strict, errors, icons }
    }

    fn say(&mut self, key: &str, line: String) {
        if self.errors.contains(key) || (self.strict && !STRICT_KEEPS.contains(&key)) {
            self.rep.error(line);
        } else {
            self.rep.warn(line);
        }
    }

    /// A number of the budget; `None` when it is missing or 0 (no limit).
    fn cap(&self, key: &str) -> Option<u64> {
        self.cfg.get(key).and_then(Value::as_u64).filter(|n| *n > 0)
    }

    fn pairs(&mut self, docs: &[Doc]) {
        let mut by_stem: BTreeMap<String, [Option<&Doc>; 2]> = BTreeMap::new();
        for doc in docs {
            let (stem, english) = pair_name(&doc.path);
            let [vi, en] = by_stem.entry(stem).or_default();
            *(if english { en } else { vi }) = Some(doc);
        }
        for (stem, pair) in &by_stem {
            let (have, ext) = match pair {
                [Some(vi), Some(en)] => {
                    let (v, e) = (vi.counts(), en.counts());
                    if v != e {
                        self.say(
                            "pair",
                            format!(
                                "{} / {}: headings, figures, tables {} / {} / {} vs {} / {} / {}; both languages need the \
                                 same structure",
                                vi.label,
                                repo_lib::base_name(&en.path),
                                v.0,
                                v.1,
                                v.2,
                                e.0,
                                e.1,
                                e.2
                            ),
                        );
                    }
                    continue;
                }
                [None, Some(en)] => (en, ".md"),
                [Some(vi), None] => (vi, ".en.md"),
                [None, None] => continue,
            };
            let missing = repo_lib::base_name(Path::new(stem)) + ext;
            self.say("pair", format!("{}: no {missing} next to it; write both languages", have.label));
        }
    }

    fn images(&mut self, root: &Path, doc: &Doc, svgs: &mut BTreeSet<String>) -> Result<(), QErr> {
        let web = re(&WEB)?;
        for (no, target) in &doc.images {
            if web.is_match(target) {
                continue; // web address or anchor: not a file of the repository
            }
            let rel = unquote(target.split(['?', '#']).next().unwrap_or_default());
            let base = if rel.starts_with('/') { root } else { doc.path.parent().unwrap_or(root) };
            let full = rel.trim_start_matches('/').split('/').fold(base.to_path_buf(), |p, part| p.join(part));
            let path = PathBuf::from(qlib::fs::normpath(&full.to_string_lossy()));
            if !path.is_file() {
                self.say("images", format!("{}:{no}: image {target} not found", doc.label));
                continue;
            }
            let name = repo_lib::base_name(&path);
            let (stem, ext) = split_ext(&name);
            let ext = ext.to_lowercase();
            if ext == ".svg" {
                svgs.insert(path.to_string_lossy().into_owned());
            }
            if [".svg", ".png"].contains(&ext.as_str()) && !has_spec(&path, stem) {
                self.say(
                    "images",
                    format!(
                        "{}:{no}: image {target} has no spec next to it ({stem}.json or {stem}.csv); draw it from a spec \
                         with the design plugin",
                        doc.label
                    ),
                );
            }
        }
        Ok(())
    }

    fn heading_icons(&mut self, doc: &Doc) {
        for h in &doc.headings {
            let found = heading_icons(&h.title);
            let unknown: Vec<&str> = found.iter().filter(|i| !self.icons.contains(*i)).map(String::as_str).collect();
            if !unknown.is_empty() {
                self.say(
                    "icons",
                    format!(
                        "{}:{}: heading icon {} is not in the icon set (docs/maintainers/STANDARDS.md); use an icon of \
                         the set or none",
                        doc.label,
                        h.no,
                        unknown.join(" ")
                    ),
                );
            }
            if found.len() > 1 {
                self.say("icons", format!("{}:{}: {} icons in one heading; at most one", doc.label, h.no, found.len()));
            }
        }
    }

    fn sections(&mut self, doc: &Doc) {
        let have: BTreeSet<String> = doc.headings.iter().flat_map(|h| heading_icons(&h.title)).collect();
        for (icon, meaning) in self.cfg.get("plugin_sections").and_then(Value::as_object).into_iter().flatten() {
            if !have.contains(&strip_vs(icon)) {
                self.say(
                    "sections",
                    format!(
                        "{}: no heading with {icon} ({}); copy the section from tools/templates/readme/",
                        doc.label,
                        show(meaning)
                    ),
                );
            }
        }
    }

    fn head_version(&mut self, doc: &Doc, expected: Option<&str>, what: &str) -> Result<(), QErr> {
        let (inline, pattern) = (re(&INLINE_CODE)?, re(&HEAD_VERSION)?);
        let Some(expected) = expected else { return Ok(()) };
        for (no, line) in doc.prose.iter().take_while(|(_, l)| !l.starts_with("## ")) {
            let plain = inline.sub("", line, 0)?;
            for m in pattern.find_iter(&plain).iter().filter(|m| m.group_str(2) != expected) {
                self.say(
                    "version",
                    format!("{}:{no}: '{}' but {what} is {expected}; write {expected}", doc.label, m.as_str()),
                );
            }
        }
        Ok(())
    }

    fn file_versions(&mut self, doc: &Doc, plugin: &str, expected: Option<&str>) -> Result<(), QErr> {
        let pattern = versioned(&[plugin.to_owned()])?;
        let Some(expected) = expected else { return Ok(()) };
        for (no, line) in &doc.prose {
            for m in pattern.find_iter(line).iter().filter(|m| m.group_str(3) != expected) {
                self.say(
                    "version",
                    format!(
                        "{}:{no}: {} names version {}; the plugin version is {expected}",
                        doc.label,
                        m.as_str(),
                        m.group_str(3)
                    ),
                );
            }
        }
        Ok(())
    }

    /// Warn when the summary section (from the heading with the summary icon to the next one of its level) is long.
    fn summary(&mut self, doc: &Doc) -> Result<(), QErr> {
        let word = re(&WORD_CHAR)?;
        let icon = strip_vs(self.cfg.get("summary_icon").and_then(Value::as_str).filter(|i| !i.is_empty()).unwrap_or("\u{23f1}"));
        let mut from = doc.headings.iter().skip_while(|h| !strip_vs(&h.title).contains(&icon));
        let (Some(first), Some(cap)) = (from.next(), self.cap("summary_max_words")) else { return Ok(()) };
        let last = from.find(|h| h.level <= first.level).map_or(usize::MAX, |h| h.no);
        let words: usize = doc
            .prose
            .iter()
            .filter(|(no, _)| *no > first.no && *no < last)
            .map(|(_, l)| text::split_ws(l).iter().filter(|w| word.is_match(w)).count())
            .sum();
        if words as u64 > cap {
            self.rep.warn(format!(
                "{}:{}: summary section has {words} words > {cap} (budget.json readme.summary_max_words)",
                doc.label, first.no
            ));
        }
        Ok(())
    }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The files of the glob patterns, each pattern sorted, no file twice.
fn files_of(root: &Path, patterns: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for pattern in patterns {
        let full = pattern.split('/').fold(root.to_path_buf(), |p, part| p.join(part));
        let mut found: Vec<String> =
            qlib::glob::glob(&full.to_string_lossy()).iter().map(|p| p.to_string_lossy().into_owned()).collect();
        found.sort();
        for path in found.into_iter().map(PathBuf::from) {
            if path.is_file() && !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// README.md -> (README, false); README.en.md -> (README, true); other .md files likewise. The folder is kept.
fn pair_name(path: &Path) -> (String, bool) {
    let name = repo_lib::base_name(path);
    let base = name.strip_suffix(".md").unwrap_or(&name);
    let (stem, english) = base.strip_suffix(".en").map_or((base, false), |s| (s, true));
    (path.with_file_name(stem).to_string_lossy().into_owned(), english)
}

/// Is `<stem>.json` / `.csv`, or the same without the language part, next to the image?
fn has_spec(image: &Path, stem: &str) -> bool {
    let short = LANGS.iter().filter_map(|l| stem.strip_suffix(l));
    std::iter::once(stem).chain(short).any(|s| SPEC_EXT.iter().any(|e| image.with_file_name(format!("{s}{e}")).is_file()))
}

/// `urllib.parse.unquote`.
fn unquote(s: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let [first, tail @ ..] = rest {
        let hex = |b: u8| char::from(b).to_digit(16);
        if let (b'%', [a, b, after @ ..]) = (*first, tail)
            && let (Some(a), Some(b)) = (hex(*a), hex(*b))
        {
            out.extend(u8::try_from(a * 16 + b));
            rest = after;
            continue;
        }
        out.push(*first);
        rest = tail;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Folder name of each plugin -> (name, version of its plugin.json, else of marketplace.json, else the bundle's).
fn plugin_versions(root: &Path, data: &Value, version: Option<&str>) -> BTreeMap<String, Option<String>> {
    let entries = data.get("plugins").and_then(Value::as_array);
    repo_lib::plugin_dirs(root)
        .into_iter()
        .map(|(name, folder)| {
            let own = repo_lib::read_json(&folder.join(".claude-plugin").join("plugin.json"))
                .ok()
                .and_then(|v| version_text(v.get("version")));
            let listed = || {
                let entry = entries?.iter().find(|e| e.get("name").and_then(Value::as_str) == Some(name.as_str()))?;
                version_text(entry.get("version"))
            };
            let found = own.or_else(listed).or_else(|| version.map(str::to_owned));
            (name, found)
        })
        .collect()
}

/// The README limits; the number of files read.
fn check_limits(lim: &mut Limits<'_>, root: &Path, data: &Value, version: Option<&str>) -> Result<usize, QErr> {
    let main_files = files_of(root, &strings(lim.cfg.get("max_bytes_files")));
    let skill_files = files_of(root, &strings(lim.cfg.get("skill_max_bytes_files")));
    let paths = main_files.iter().chain(skill_files.iter().filter(|p| !main_files.contains(p)));
    let mut docs = paths.map(|p| Doc::read(root, p)).collect::<Result<Vec<Doc>, QErr>>()?;
    docs.sort_by(|a, b| a.label.cmp(&b.label));
    let versions = plugin_versions(root, data, version);
    let mut svgs: BTreeSet<String> = BTreeSet::new();
    for doc in &docs {
        let main = main_files.contains(&doc.path);
        let (key, limit) = if main { ("size", "max_bytes") } else { ("skill_size", "skill_max_bytes") };
        if let Some(cap) = lim.cap(limit).filter(|cap| doc.size as u64 > *cap) {
            lim.say(
                key,
                format!("{}: {} bytes > {cap} (budget.json readme.{limit}); move detail to a linked page", doc.label, doc.size),
            );
        }
        lim.images(root, doc, &mut svgs)?;
        lim.heading_icons(doc);
        let parts: Vec<&str> = doc.label.split('/').collect();
        match parts.as_slice() {
            [_] if main => {
                lim.head_version(doc, version, "metadata.version of marketplace.json")?;
                lim.summary(doc)?;
            }
            ["plugins", folder, _] if main => {
                let pv = versions.get(*folder).map_or(version, |v| v.as_deref());
                lim.sections(doc);
                lim.head_version(doc, pv, &format!("the version of plugins/{folder}/.claude-plugin/plugin.json"))?;
                lim.file_versions(doc, folder, pv)?;
            }
            _ => {}
        }
    }
    lim.pairs(&docs);
    let drawn = files_of(root, &["docs/img/*.svg".to_owned(), "plugins/*/docs/img/*.svg".to_owned()]);
    svgs.extend(drawn.iter().map(|p| p.to_string_lossy().into_owned()));
    if let Some(cap) = lim.cap("svg_max_bytes") {
        for path in &svgs {
            let path = Path::new(path);
            let size = std::fs::metadata(path)?.len();
            if size > cap {
                lim.rep.warn(format!(
                    "{}: SVG {size} bytes > {cap} (budget.json readme.svg_max_bytes); simplify the figure or split it",
                    label_of(path, root)
                ));
            }
        }
    }
    Ok(docs.len())
}

/// The "readme" object of the budget: the given file, else the one of `root`, else the one of the repository around
/// the current folder (Python: the folder of the script).
fn load_budget(root: &Path, path: Option<&str>) -> Result<Option<Value>, QErr> {
    let in_repo = |r: &Path| r.join("tools").join("budget.json");
    let path = match path {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ if in_repo(root).is_file() => in_repo(root),
        _ => in_repo(&repo_lib::repo_root(None)),
    };
    Ok(repo_lib::read_json(&path)?.get("readme").filter(|v| !v.is_null()).cloned())
}

fn run(root: &Path, strict: bool, quiet: bool, budget: Option<&str>) -> Result<i32, QErr> {
    let mut rep = Report::new("readme");
    let data = match repo_lib::read_json(&root.join(".claude-plugin").join("marketplace.json")) {
        Ok(d) => d,
        Err(e) => {
            rep.error(format!("marketplace.json not readable: {}", e.msg));
            return Ok(rep.finish(quiet, ""));
        }
    };
    let names: Vec<String> = data
        .get("plugins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| e.get("name")?.as_str())
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect();
    let raw_version = data.get("metadata").and_then(|m| m.get("version")).unwrap_or(&Value::Null);
    let version = version_text(Some(raw_version));
    let version = version.as_deref();
    if raw_version.as_str().and_then(repo_lib::semver_tuple).is_none() {
        rep.error(format!(
            "marketplace.json: metadata.version {} is not SemVer (tools/version_check.py)",
            pyjson::repr(raw_version)
        ));
    }
    for name in READMES {
        let path = root.join(name);
        if path.is_file() {
            check_file(&mut rep, &path, name, &names, version, strict)?;
        } else {
            rep.error(format!("{name} missing"));
        }
    }
    let (mut count, mut mode) = (0, String::new());
    match load_budget(root, budget) {
        Err(e) => rep.error(format!("budget.json not readable: {}", e.msg)),
        Ok(Some(Value::Object(cfg))) => {
            let mut lim = Limits::new(&mut rep, &cfg, strict);
            count = check_limits(&mut lim, root, &data, version)?;
            let errors: Vec<&str> = LEVEL_KEYS.iter().filter(|k| lim.errors.contains(*k)).copied().collect();
            if !errors.is_empty() {
                mode = format!(" (errors: {})", errors.join(", "));
            }
        }
        Ok(Some(_)) => rep.error("budget.json has no \"readme\" object (README limits)"),
        // Python says it only when nothing else is wrong
        Ok(None) if rep.errors.is_empty() => rep.error("budget.json has no \"readme\" object (README limits)"),
        Ok(None) => {}
    }
    if !strict {
        mode.push_str(if mode.is_empty() { " (warnings only; --strict at release)" } else { "; --strict at release" });
    }
    Ok(rep.finish(
        quiet,
        &format!("{} plugin(s), version {}, {count} README file(s){mode}", names.len(), show(raw_version)),
    ))
}

/// `qdev readme-check [--root <repo>] [--budget <budget.json>] [--strict] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    run(&repo_lib::repo_root(a.value("root")), a.flag("strict"), a.flag("quiet"), a.value("budget"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        let all = [
            &HEAD_VERSION, &BARE_TAG, &IMAGE_MD, &IMAGE_HTML, &INLINE_CODE, &FENCE, &HEADING, &TABLE_RULE, &WEB, &WORD_CHAR,
        ];
        assert!(qlib::re::force_all(&all).is_empty());
        assert!(Counts::new(&["q-kb".to_owned()]).is_ok());
    }

    #[test]
    fn names_and_icons() {
        assert_eq!(unquote("a%20b%C3%A9%2"), "a b\u{e9}%2");
        assert_eq!(split_ext("k1.vi.svg"), ("k1.vi", ".svg"));
        assert_eq!(split_ext(".hidden"), (".hidden", ""));
        assert!(pair_name(Path::new("d/a.en.md")).1);
        assert_eq!(heading_icons("\u{23f1}\u{fe0f} x \u{1f40d}"), vec!["\u{23f1}", "\u{1f40d}"]);
    }
}
