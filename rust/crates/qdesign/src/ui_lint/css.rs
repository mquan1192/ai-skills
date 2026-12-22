//! The light CSS reader of ui-lint: rules, declarations, `var()` values and font sizes. It cannot run the cascade.

use qlib::re::StaticRe;
use qlib::re::flags::{I, S};
use qlib::{re_static, text};
use std::collections::{BTreeSet, HashMap};

re_static!(COMMENT, r"/\*.*?\*/", S);
re_static!(HTML_COMMENT, r"<!--.*?-->", S);
re_static!(AT_NAME, r"^@(-?[\w-]+)");
re_static!(IMPORTANT, r"\s*!\s*important\s*$", I);
re_static!(VAR, r"var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*))?\)");
re_static!(CLAMP, r"^clamp\((.*)\)$");
re_static!(LENGTH, r"^([+-]?\d*\.?\d+)(px|rem)?$");
re_static!(FONT_LENGTH, r"(?<![\w./-])(\d*\.?\d+)(px|rem)(?![\w%])");

pub fn statics() -> Vec<&'static StaticRe> {
    vec![&COMMENT, &HTML_COMMENT, &AT_NAME, &IMPORTANT, &VAR, &CLAMP, &LENGTH, &FONT_LENGTH]
}

/// `@` rules that only group other rules.
const GROUP_AT: &[&str] =
    &["media", "supports", "layer", "container", "document", "-moz-document", "scope", "starting-style"];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Rule,
    /// A keyframe (`50% { … }`).
    Frame,
    /// `@font-face` and the like.
    At,
    /// `@media`, `@supports` …; kept as a rule only when declarations stand directly in it.
    Group,
    Keyframes,
}

pub struct Decl {
    pub prop: String,
    pub value: String,
    pub line: usize,
}

impl Decl {
    pub fn is(&self, props: &[&str]) -> bool {
        props.contains(&self.prop.as_str())
    }

    /// The value, trimmed and in lower case.
    pub fn low(&self) -> String {
        text::strip(&self.value).to_lowercase()
    }
}

pub struct Rule {
    pub selector: String,
    pub decls: Vec<Decl>,
    /// The `@` groups around the rule, outermost first.
    pub at_stack: Vec<String>,
    pub line: usize,
    pub kind: Kind,
    /// The `@keyframes` prelude of a frame.
    pub parent: String,
}

impl Rule {
    /// The selector on one line, at most 60 characters.
    pub fn label(&self) -> String {
        let s = text::split_ws(&self.selector).join(" ");
        if text::len(&s) > 60 { format!("{}...", text::slice(&s, 0, Some(60))) } else { s }
    }
}

/// Replace comments by spaces, keeping line breaks so line numbers stay valid.
pub fn blank_comments(s: &str, html: bool) -> String {
    let cut = |rx: &StaticRe, s: &str| rx.get().map_or_else(|| s.to_owned(), |r| r.sub_fn(s, 0, |m| blank(m.as_str())));
    let s = cut(&COMMENT, s);
    if html { cut(&HTML_COMMENT, &s) } else { s }
}

pub fn blank(s: &str) -> String {
    s.chars().map(|c| if c == '\n' { c } else { ' ' }).collect()
}

/// Split on `sep` outside parentheses and quotes.
pub fn split_top(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quote) = (Vec::new(), 0, 0_usize, None);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), _) => quote = Some(q).filter(|q| *q != c),
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            _ if c == sep && depth == 0 => {
                out.push(s.get(from..i).unwrap_or(""));
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s.get(from..).unwrap_or(""));
    out
}

/// The non-empty pieces between separators outside parentheses.
pub fn pieces(s: &str, open: &[char], close: &[char], is_sep: fn(char) -> bool) -> Vec<String> {
    let (mut out, mut buf, mut depth) = (Vec::new(), String::new(), 0_usize);
    for c in text::strip(s).chars() {
        if open.contains(&c) {
            depth += 1;
        } else if close.contains(&c) {
            depth = depth.saturating_sub(1);
        }
        if depth > 0 || !is_sep(c) {
            buf.push(c);
        } else if !buf.is_empty() {
            out.push(std::mem::take(&mut buf));
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

pub fn split_selectors(sel: &str) -> Vec<&str> {
    split_top(sel, ',').into_iter().map(text::strip).filter(|s| !s.is_empty()).collect()
}

struct Entry {
    kind: Kind,
    prelude: String,
    line: usize,
    decls: Vec<Decl>,
    at_stack: Vec<String>,
}

fn block_kind(prelude: &str, parent: Option<&Entry>) -> Kind {
    if !prelude.starts_with('@') {
        return if parent.is_some_and(|p| p.kind == Kind::Keyframes) { Kind::Frame } else { Kind::Rule };
    }
    let m = AT_NAME.get().and_then(|r| r.search(prelude));
    let name = m.map(|m| m.group_str(1).to_lowercase()).unwrap_or_default();
    if name.ends_with("keyframes") {
        Kind::Keyframes
    } else if GROUP_AT.contains(&name.as_str()) {
        Kind::Group
    } else {
        Kind::At
    }
}

fn declaration(raw: &str, line: usize) -> Option<Decl> {
    let raw = text::strip(raw);
    let (prop, value) = raw.split_once(':').filter(|_| !raw.starts_with('@'))?;
    let prop = text::strip(prop);
    let prop = if prop.starts_with("--") { prop.to_owned() } else { prop.to_lowercase() };
    let value = text::strip(value);
    let value = IMPORTANT.get().map_or_else(|| value.to_owned(), |r| r.sub_fn(value, 0, |_| String::new()));
    (!prop.is_empty()).then_some(Decl { prop, value, line })
}

fn close(e: Entry, stack: &[Entry]) -> Option<Rule> {
    let (mut selector, mut at_stack, mut parent) = (e.prelude, e.at_stack, String::new());
    match e.kind {
        Kind::Keyframes => return None,
        Kind::Group if e.decls.is_empty() => return None,
        Kind::Group => {
            // declarations written straight inside a nested @media
            let outer = stack.iter().rev().find(|x| x.kind == Kind::Rule);
            at_stack.push(std::mem::replace(&mut selector, outer.map(|x| x.prelude.clone()).unwrap_or_default()));
        }
        Kind::Frame => parent = stack.last().map(|x| x.prelude.clone()).unwrap_or_default(),
        Kind::Rule | Kind::At => {}
    }
    Some(Rule { selector, decls: e.decls, at_stack, line: e.line, kind: e.kind, parent })
}

/// Every rule of a CSS text whose first line is `line0`, in the order the blocks close.
pub fn parse(css: &str, line0: usize) -> Vec<Rule> {
    let (mut rules, mut stack): (Vec<Rule>, Vec<Entry>) = (Vec::new(), Vec::new());
    let (mut buf, mut blank, mut buf_line) = (String::new(), true, line0);
    let (mut line, mut depth, mut quote) = (line0, 0_usize, None);
    for c in blank_comments(css, false).chars() {
        line += usize::from(c == '\n');
        if let Some(q) = quote {
            buf.push(c);
            quote = Some(q).filter(|q| *q != c);
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '{' if depth == 0 => {
                let prelude = text::strip(&buf).to_owned();
                let groups = stack.iter().filter(|e| e.kind == Kind::Group);
                let at_stack = groups.map(|e| e.prelude.clone()).collect();
                let kind = block_kind(&prelude, stack.last());
                stack.push(Entry { kind, prelude, line: buf_line, decls: Vec::new(), at_stack });
                buf.clear();
                (blank, buf_line) = (true, line);
                continue;
            }
            ';' | '}' if depth == 0 => {
                if let Some(top) = stack.last_mut().filter(|t| t.kind != Kind::Keyframes) {
                    top.decls.extend(declaration(&buf, buf_line));
                }
                buf.clear();
                (blank, buf_line) = (true, line);
                if c == '}'
                    && let Some(e) = stack.pop()
                {
                    rules.extend(close(e, &stack));
                }
                continue;
            }
            _ => {}
        }
        if blank && !text::is_space(c) {
            (blank, buf_line) = (false, line);
        }
        buf.push(c);
    }
    rules
}

// ---------------------------------------------------------------------------------------------- values
/// `--name` -> every value it is given in the files of one run.
pub type Vars = HashMap<String, BTreeSet<String>>;

pub fn vars<'a>(rules: impl IntoIterator<Item = &'a Rule>) -> Vars {
    let mut out = Vars::new();
    for d in rules.into_iter().flat_map(|r| &r.decls).filter(|d| d.prop.starts_with("--")) {
        out.entry(d.prop.clone()).or_default().insert(text::strip(&d.value).to_owned());
    }
    out
}

/// Replace `var(--x)` where `--x` has exactly one value in the run (at most five levels deep).
pub fn resolve(value: &str, vars: &Vars) -> String {
    let mut value = value.to_owned();
    for _ in 0..5 {
        let Some(rx) = VAR.get().filter(|_| value.contains("var(")) else { break };
        let new = rx.sub_fn(&value, 0, |m| match vars.get(m.group_str(1)) {
            Some(set) if set.len() == 1 => set.first().cloned().unwrap_or_default(),
            _ => m.as_str().to_owned(),
        });
        if new == value {
            break;
        }
        value = new;
    }
    value
}

pub fn float(s: &str) -> f64 {
    text::py_float(s).unwrap_or(0.0)
}

/// `12px` -> 12, `.75rem` -> 12, `clamp(a, b, c)` -> a; `None` = not known.
pub fn to_px(value: &str) -> Option<f64> {
    let v = text::strip(value).to_lowercase();
    if let Some(m) = CLAMP.get()?.search(&v) {
        return to_px(split_top(m.group_str(1), ',').first()?);
    }
    let m = LENGTH.get()?.search(&v)?;
    let n = float(m.group_str(1));
    match m.group(2) {
        None => (n == 0.0).then_some(0.0),
        Some(unit) => Some(if unit == "rem" { n * 16.0 } else { n }),
    }
}

/// The size in px of a `font-size` / `font` declaration.
pub fn font_size(d: &Decl, vars: &Vars) -> Option<f64> {
    let v = resolve(&d.value, vars);
    match d.prop.as_str() {
        "font-size" if matches!(text::strip(&v).to_lowercase().as_str(), "xx-small" | "x-small") => Some(10.0),
        "font-size" => to_px(&v),
        "font" => FONT_LENGTH.get()?.search(&v).and_then(|m| to_px(m.as_str())),
        _ => None,
    }
}
