//! Port of plugins/q-design/skills/web/scripts/ui_lint.py.
//!
//! Small static linter for CSS / HTML / JSX / TSX: rules QL01-QL31 of the web skill (limits and known gaps are in the
//! skill's references). Regex plus a light CSS reader, not a browser. One line per finding:
//! `file:line QLnn rule-name: message`. Exit code: 0 = nothing found (or `--warn-only`), 1 = findings, 2 = bad usage.
//! `ui-lint-ignore QL03` (or `all`) in a comment covers its own line and the next.

mod a11y;
pub mod css;
mod markup;
pub mod rules;
mod theme;

use css::{Rule, Vars};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::StaticRe;
use qlib::re::flags::{I, S};
use qlib::{fs, out, re_static};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

const RULES: &[(&str, &str)] = &[
    ("QL01", "transition-all"),
    ("QL02", "animate-layout-prop"),
    ("QL03", "outline-none-no-focus-visible"),
    ("QL04", "backdrop-no-supports-or-webkit"),
    ("QL05", "blur-over-30px"),
    ("QL06", "backdrop-count-over-3"),
    ("QL07", "animation-without-reduced-motion"),
    ("QL08", "will-change-static"),
    ("QL09", "font-under-12px"),
    ("QL10", "100vh-without-dvh"),
    ("QL11", "input-font-under-16px"),
    ("QL12", "hover-transform-outside-hover-media"),
    ("QL13", "user-scalable-no"),
    ("QL14", "infinite-animation-no-stop"),
    ("QL15", "lazy-img-above-fold"),
    ("QL16", "img-without-dimensions"),
    ("QL17", "video-autoplay-without-muted-playsinline"),
    ("QL18", "opacity-0-unguarded"),
    ("QL19", "scroll-listener"),
    ("QL20", "hero-100vh"),
    ("QL21", "marquee-infinite-without-pause"),
    ("QL22", "input-inherits-small-font"),
    ("QL23", "hard-coded-color-outside-tokens"),
    ("QL24", "100vw-overflow"),
    ("QL25", "hover-without-focus-visible"),
    ("QL26", "html-without-lang"),
    ("QL27", "control-without-label"),
    ("QL28", "click-on-non-interactive"),
    ("QL29", "theme-without-color-lock"),
    ("QL30", "color-scheme-without-only"),
    ("QL31", "theme-script-late"),
];
const SKIP_DIRS: &[&str] =
    &["node_modules", ".git", "dist", "build", ".next", "coverage", "__pycache__", ".venv", "venv"];

re_static!(STYLE, r"<style\b[^>]*>(.*?)</style\s*>", S | I);
re_static!(INLINE_STYLE, r#"<(\w+)\b[^<>]*?\sstyle\s*=\s*(?:"([^"]*)"|'([^']*)')"#, S);
re_static!(IGNORE, r"ui-lint-ignore\s*:?\s*((?:all|QL\d+)(?:\s*[, ]\s*(?:all|QL\d+))*)", I);
re_static!(IGNORE_ID, r"all|QL\d+", I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut all = vec![&STYLE, &INLINE_STYLE, &IGNORE, &IGNORE_ID];
    all.extend(css::statics());
    all.extend(rules::statics());
    all.extend(a11y::statics());
    all.extend(theme::statics());
    all
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    Css,
    Html,
    /// JSX / TSX / JS / TS: text rules only.
    Jsx,
}

fn lang(path: &Path) -> Option<Lang> {
    match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "css" => Some(Lang::Css),
        "html" | "htm" => Some(Lang::Html),
        "jsx" | "tsx" | "js" | "mjs" | "ts" => Some(Lang::Jsx),
        _ => None,
    }
}

/// One source of the run.
pub struct Ctx {
    path: String,
    lang: Lang,
    /// The source with its comments blanked.
    text: String,
    rules: Vec<Rule>,
    elements: Vec<markup::Element>,
    /// HTML for a mail client, which has its own rules for dark mode.
    mail: bool,
    /// line -> rule ids (or `all`) that a comment switches off there
    ignored: HashMap<usize, HashSet<String>>,
}

fn line_of(s: &str, offset: usize) -> usize {
    s.bytes().take(offset).filter(|b| *b == b'\n').count() + 1
}

impl Ctx {
    fn new(path: String, lang: Lang, raw: &str) -> Ctx {
        let text = css::blank_comments(raw, lang == Lang::Html);
        let rules = match lang {
            Lang::Css => css::parse(raw, 1),
            Lang::Html => html_rules(&text),
            Lang::Jsx => Vec::new(),
        };
        let elements = markup::read(&path, lang, raw);
        Ctx { path, lang, text, rules, elements, mail: theme::is_mail(raw), ignored: ignored_lines(raw) }
    }

    fn line(&self, offset: usize) -> usize {
        line_of(&self.text, offset)
    }

    fn is_ignored(&self, line: usize, rule: &str) -> bool {
        self.ignored.get(&line).is_some_and(|ids| ids.contains(rule) || ids.contains("all"))
    }
}

/// The rules of the `<style>` blocks, then of the `style` attributes (as a rule on the tag name).
fn html_rules(t: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    for m in STYLE.get().map(|r| r.find_iter(t)).unwrap_or_default() {
        let start = m.group_span(1).map_or(0, |s| s.0);
        rules.extend(css::parse(m.group_str(1), line_of(t, start)));
    }
    for m in INLINE_STYLE.get().map(|r| r.find_iter(t)).unwrap_or_default() {
        let start = m.group_span(2).or(m.group_span(3)).map_or(0, |s| s.0);
        let body = m.group(2).or(m.group(3)).unwrap_or("");
        rules.extend(css::parse(&format!("{}{{{body}}}", m.group_str(1).to_lowercase()), line_of(t, start)));
    }
    rules
}

fn ignored_lines(raw: &str) -> HashMap<usize, HashSet<String>> {
    let mut out: HashMap<usize, HashSet<String>> = HashMap::new();
    for m in IGNORE.get().map(|r| r.find_iter(raw)).unwrap_or_default() {
        let ids = IGNORE_ID.get().map(|r| r.findall(m.group_str(1))).unwrap_or_default();
        let ids = ids.iter().map(|x| if x.eq_ignore_ascii_case("all") { "all".to_owned() } else { x.to_uppercase() });
        let ids: Vec<String> = ids.collect();
        let line = line_of(raw, m.start());
        for target in [line, line + 1] {
            out.entry(target).or_default().extend(ids.iter().cloned());
        }
    }
    out
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    path: String,
    line: usize,
    rule: &'static str,
    message: String,
}

/// Lint several sources as one run (QL22 and QL23 need all files together); sorted.
fn lint(ctxs: &[Ctx], ignore: &BTreeSet<String>) -> Vec<Finding> {
    let vars: Vars = css::vars(ctxs.iter().flat_map(|c| &c.rules));
    let mut found = Vec::new();
    let mut add = |c: &Ctx, rule: &'static str, hits: Vec<rules::Hit>| {
        let mut seen = HashSet::new();
        for (line, message) in hits {
            if !c.is_ignored(line, rule) && seen.insert((line, message.clone())) {
                found.push(Finding { path: c.path.clone(), line, rule, message });
            }
        }
    };
    for c in ctxs {
        for (rule, check) in rules::CHECKS.iter().filter(|(r, _)| !ignore.contains(*r)) {
            add(c, rule, check(c, &vars));
        }
    }
    if !ignore.contains("QL22") {
        for (c, hit) in rules::inherited_small_fonts(ctxs, &vars) {
            add(c, "QL22", vec![hit]);
        }
    }
    found.sort();
    found
}

/// Expand files and folders into sources; the second list holds what could not be used.
fn collect(paths: &[String]) -> (Vec<(String, Lang)>, Vec<String>) {
    let (mut files, mut problems) = (Vec::new(), Vec::new());
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            fs::walk(path, &mut |w| {
                w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
                w.dirs.sort();
                let mut names = w.files.to_vec();
                names.sort();
                for name in names {
                    let low = name.to_lowercase();
                    let file = w.dir.join(&name);
                    if let Some(l) = lang(&file).filter(|_| !low.contains(".min.") && !low.ends_with(".d.ts")) {
                        files.push((file.to_string_lossy().into_owned(), l));
                    }
                }
            });
        } else if path.is_file() {
            match lang(path) {
                Some(l) => files.push((p.clone(), l)),
                None => problems.push(format!("skipped (not .css/.html/.jsx/.tsx/.js/.ts): {p}")),
            }
        } else {
            problems.push(format!("not found: {p}"));
        }
    }
    (files, problems)
}

/// Python's decoding order: utf-8-sig, utf-16, cp1252, utf-8 with replacement characters.
fn decode(data: Vec<u8>) -> String {
    let data = match String::from_utf8(data) {
        Ok(s) => return s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s),
        Err(e) => e.into_bytes(),
    };
    utf16(&data).or_else(|| cp1252(&data)).unwrap_or_else(|| String::from_utf8_lossy(&data).into_owned())
}

fn utf16(data: &[u8]) -> Option<String> {
    let (body, big) = match data {
        [0xff, 0xfe, rest @ ..] => (rest, false),
        [0xfe, 0xff, rest @ ..] => (rest, true),
        _ => (data, false),
    };
    let (pairs, rest) = body.as_chunks::<2>();
    let units: Vec<u16> =
        pairs.iter().map(|p| if big { u16::from_be_bytes(*p) } else { u16::from_le_bytes(*p) }).collect();
    String::from_utf16(&units).ok().filter(|_| rest.is_empty())
}

fn cp1252(data: &[u8]) -> Option<String> {
    // 0x80-0x9f; '?' = not defined
    const HIGH: &str = "€?‚ƒ„…†‡ˆ‰Š‹Œ?Ž??‘’“”•–—˜™š›œ?žŸ";
    let one = |b: &u8| match b {
        0x80..=0x9f => HIGH.chars().nth(usize::from(b - 0x80)).filter(|c| *c != '?'),
        _ => Some(char::from(*b)),
    };
    data.iter().map(one).collect()
}

const SPEC: Spec = Spec::new(
    "q design ui-lint",
    &[
        Opt::flag("warn-only").help("print findings but exit 0"),
        Opt::value("ignore").help("comma-separated rule ids to skip, e.g. QL06,QL07"),
        Opt::flag("list-rules").help("print the rule ids and exit"),
    ],
    &[Pos::many("paths").help(".css / .html / .jsx / .tsx files or folders")],
);

/// `q design ui-lint …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    if a.flag("list-rules") {
        RULES.iter().for_each(|(id, name)| out::line(&format!("{id} {name}")));
        return Ok(0);
    }
    let paths = a.pos_all("paths");
    if paths.is_empty() {
        out::err_line("usage: q design ui-lint [-h] [--warn-only] [--ignore IDS] [--list-rules] [paths ...]");
        return Err(QErr::usage("ui_lint: give at least one file or folder"));
    }
    let ids = a.value("ignore").unwrap_or("").split(',').map(|x| qlib::text::strip(x).to_uppercase());
    let ignore: BTreeSet<String> = ids.filter(|x| !x.is_empty()).collect();
    let bad = ignore.iter().filter(|x| !RULES.iter().any(|(id, _)| id == x));
    let bad: Vec<&str> = bad.map(String::as_str).collect();
    if !bad.is_empty() {
        return Err(QErr::usage(format!("ui_lint: unknown rule id: {}", bad.join(", "))));
    }
    let (files, mut problems) = collect(paths);
    let mut ctxs = Vec::new();
    for (path, l) in files {
        match std::fs::read(&path) {
            Ok(data) => ctxs.push(Ctx::new(path, l, &decode(data))),
            Err(e) => problems.push(format!("cannot read {path}: {e}")),
        }
    }
    problems.iter().for_each(|m| out::err_line(&format!("ui_lint: {m}")));
    if ctxs.is_empty() {
        return Err(QErr::usage("ui_lint: no readable .css / .html / .jsx / .tsx / .js / .ts input"));
    }
    let found = lint(&ctxs, &ignore);
    for f in &found {
        let name = RULES.iter().find(|(id, _)| *id == f.rule).map_or("", |r| r.1);
        out::line(&format!("{}:{} {} {name}: {}", f.path, f.line, f.rule, f.message));
    }
    out::err_line(&format!("ui_lint: {} finding(s) in {} file(s) checked", found.len(), ctxs.len()));
    Ok(i32::from(!found.is_empty() && !a.flag("warn-only")))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn ids(sources: &[(&str, Lang)]) -> Vec<(&'static str, usize)> {
        let ctxs: Vec<Ctx> = sources.iter().map(|(s, l)| Ctx::new("a".into(), *l, s)).collect();
        lint(&ctxs, &BTreeSet::new()).iter().map(|f| (f.rule, f.line)).collect()
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn lines_nesting_and_comments() {
        let css = "/* é\n */\n.a{\n  transition: all .2s;\n  @media (x){ font-size:\n 9px }\n}\n\
                   /* ui-lint-ignore QL09 */\n.b{font-size:9px}";
        assert_eq!(ids(&[(css, Lang::Css)]), [("QL01", 4), ("QL09", 5)]);
        let html = "<!-- é -->\n<style>\n.f{font-size:14px} select{font:inherit}</style>\n<div class=f><p class='f'>\n\
                    <select title=a></select>";
        assert_eq!(ids(&[(html, Lang::Html)]), [("QL22", 3)]);
    }

    #[test]
    fn decoding_order() {
        assert_eq!(decode(b"\xef\xbb\xbfa".to_vec()), "a");
        assert_eq!(decode(b"\xff\xfea\x00".to_vec()), "a");
        assert_eq!(decode(b"a\x80b".to_vec()), "a€b");
        assert_eq!(decode(b"a\x81b".to_vec()), "a\u{fffd}b");
    }

    #[test]
    fn an_empty_folder_is_a_usage_error() -> Result<(), QErr> {
        let folder = fs::temp_dir("q-ui-lint-")?;
        let r = main(&[folder.to_string_lossy().into_owned()]);
        std::fs::remove_dir(&folder)?;
        let want = "ui_lint: no readable .css / .html / .jsx / .tsx / .js / .ts input";
        assert_eq!(r, Err(QErr::usage(want)));
        Ok(())
    }
}
