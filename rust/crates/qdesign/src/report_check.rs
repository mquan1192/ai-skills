//! Port of plugins/q-design/skills/print/scripts/report_check.py.
//!
//! Structure check of a finished report file (HTML or PDF). One line per finding, then one summary line per file.
//! Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error. The rules are listed in the print skill.

mod fonts;
mod images;
pub mod pdf;
mod sample;
mod totals;

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::html::{self, Token};
use qlib::re::StaticRe;
use qlib::re::flags::{I, S};
use qlib::{out, re_static, text};
use std::collections::{BTreeMap, HashMap};
use std::ops::AddAssign;
use std::path::Path;

const URL_ATTRS: &[&str] = &[
    "src", "href", "xlink:href", "data", "poster", "action", "formaction", "background", "longdesc", "lowsrc", "dynsrc",
    "manifest", "codebase", "archive", "icon", "profile", "ping",
];
const SAFE_SCHEMES: &[&str] = &["data", "about", "cid", "mailto", "tel", "javascript"]; // javascript: is rule H12
const EMBEDDED: &[&str] = &["iframe", "frame", "object", "embed", "applet", "portal"];
const VOID: &[&str] = &["meta", "link", "br", "img", "hr", "input", "col", "source", "wbr", "area", "base"];
const GENERIC: &[&str] = &[
    "sans-serif", "serif", "monospace", "system-ui", "cursive", "fantasy", "inherit", "initial", "unset",
    "ui-sans-serif", "ui-serif", "ui-monospace", "var(",
];
const WAIVABLE: &[&str] = &["H04", "H05", "H09", "H13", "H14", "H15", "H16"];
/// Closed class set: every class the two templates use or style. Keep in step with templates/*.html.
const REPORT_CLASSES: &[&str] = &[
    "meta", "summary", "num", "source", "status", "status-ok", "status-risk", "status-late", "appendix", "keep", "grid",
    "box", "note", "text",
];
/// Fixed parts per report type, in order (report-structure.md); types sorted by name.
const REPORT_PARTS: &[(&str, &[&str])] = &[
    ("data", &["summary", "key-figures", "definitions"]),
    ("one-page", &["background", "current", "goal", "analysis", "actions", "follow-up"]),
    ("status", &["summary", "progress", "risks", "next"]),
    ("technical", &["summary", "purpose", "method", "results", "conclusion"]),
];
/// Pixels per printed inch below which an image looks soft on paper (P10): 1260 px across 160 mm.
const MIN_PPI: f64 = 200.0;
/// Rule H20, in columns of half-width characters: a cell longer than this holds a sentence, one up to this a short value.
const LONG_CELL: usize = 30;
const SHORT_CELL: usize = 20;
const STATUS_SYMBOLS: &str = "✓✔✗✘×✕○●◯◎△▲▼▽◆◇■□★☆⚠✅❌⭕❗❓❎🔴🟡🟢🟠🔵⚪⚫";
const SYMBOL_FILLER: &str = " \t\r\n\u{a0}\u{fe0e}\u{fe0f}\u{200d}";

re_static!(CSS_CANDIDATE, r#"url\(\s*(?:"([^"]*)"|'([^']*)'|([^)\s]*))\s*\)|"([^"]*)"|'([^']*)'"#, I);
re_static!(META_URL, r#"url\s*=\s*['"]?\s*([^'"\s;]+)"#, I);
re_static!(NUMERIC, r"^[\s(+\-−]*[\d.,\s]+\s*%?[)\s]*$");
re_static!(DIGIT, r"\d");
re_static!(ISO_DATE, r"^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$");
re_static!(CSS_COMMENT, r"/\*.*?\*/", S);
re_static!(AT_PAGE, r"@page\b");
re_static!(BREAK_INSIDE, r"(page-)?break-inside\s*:");
re_static!(FONT_FAMILY, r"font-family\s*:\s*([^;}]+)");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let own = vec![
        &CSS_CANDIDATE, &META_URL, &NUMERIC, &DIGIT, &ISO_DATE, &CSS_COMMENT, &AT_PAGE, &BREAK_INSIDE, &FONT_FAMILY,
    ];
    own.into_iter().chain(totals::statics()).collect()
}

pub(crate) fn is_match(rx: &StaticRe, s: &str) -> bool {
    rx.get().is_some_and(|r| r.is_match(s))
}

pub(crate) fn strip_css_comments(css: &str) -> String {
    CSS_COMMENT.get().map_or_else(|| css.to_owned(), |r| r.sub_fn(css, 0, |_| String::new()))
}

/// The attributes of a tag as Python's `dict(attrs)`: a name given twice keeps its place and takes the last value.
pub(crate) fn attr_map(attrs: &[(String, Option<String>)]) -> Vec<(&str, &str)> {
    let mut out: Vec<(&str, &str)> = Vec::new();
    for (k, v) in attrs {
        let v = v.as_deref().unwrap_or("");
        match out.iter_mut().find(|(n, _)| n == k) {
            Some(slot) => slot.1 = v,
            None => out.push((k, v)),
        }
    }
    out
}

pub(crate) fn attr<'a>(a: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    a.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

pub(crate) fn has_class(a: &[(&str, &str)], name: &str) -> bool {
    text::split_ws(attr(a, "class").unwrap_or("")).contains(&name)
}

/// URL text as a browser reads it: tabs and line breaks removed, outer spaces and control characters cut.
pub(crate) fn clean_url(value: &str) -> String {
    let s: String = value.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    s.trim_matches(|c: char| c <= ' ').to_owned()
}

/// True when the browser would fetch the URL from another machine (or cannot be shown to stay local).
fn is_network(value: &str) -> bool {
    let url = clean_url(value).to_lowercase();
    let slash = |c: char| c == '/' || c == '\\';
    let slashes = |s: &str| s.chars().take_while(|c| slash(*c)).count();
    if slashes(&url) > 3 {
        return true; // ////host/... is file:////host/..., again a UNC path
    }
    if slashes(&url) == 2 && url.chars().nth(2).is_some_and(|c| !text::is_space(c)) {
        return true; // //host/... (scheme-relative) or a UNC path (two backslashes, opened through SMB)
    }
    let scheme = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-');
    let Some((name, rest)) = url.split_once(':') else { return false };
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !name.chars().all(scheme) {
        return false; // relative path
    }
    if name.len() == 1 || SAFE_SCHEMES.contains(&name) {
        return false; // drive letter (C:/...), inline data
    }
    if name != "file" {
        return true; // http, https, ftp, ws, wss and any other scheme
    }
    match slashes(rest) {
        0 | 1 => return false,
        2 | 3 => {}
        _ => return true, // file:////host/share
    }
    let host = rest.get(2..).and_then(|r| r.split(slash).next()).unwrap_or("");
    let mut drive = host.chars();
    let is_drive = drive.next().is_some_and(|c| c.is_ascii_lowercase()) && matches!(drive.as_str(), ":" | "|");
    !matches!(host, "" | "localhost" | "127.0.0.1") && !is_drive
}

/// The URL of every candidate in a srcset value (data: URLs may contain commas).
fn srcset_urls(value: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = value;
    loop {
        rest = rest.trim_start_matches(|c| text::is_space(c) || c == ',');
        if rest.is_empty() {
            return urls;
        }
        let (url, tail) = rest.split_at(rest.find(text::is_space).unwrap_or(rest.len()));
        rest = tail;
        urls.push(url.trim_end_matches(',').to_owned());
        if url.ends_with(',') {
            continue;
        }
        let mut depth = 0;
        let end = rest.find(|c| {
            let stop = c == ',' && depth == 0;
            depth += i32::from(c == '(') - i32::from(c == ')');
            stop
        });
        rest = end.and_then(|e| rest.get(e..)).unwrap_or("");
    }
}

// ---------------------------------------------------------------------------------------------- HTML scan
#[derive(Default)]
struct Cell {
    text: String,
    right: bool,
    /// Class `text`: the column that takes the free width.
    free: bool,
}

#[derive(Default)]
struct Table {
    line: usize,
    thead: bool,
    in_thead: bool,
    th: usize,
    caption: bool,
    body_merge: usize,
    head_merge: usize,
    rows: Vec<Vec<Cell>>,
    /// Every cell of the body with its text, `<th>` too (rule H19); `row_merge` = a cell covers several rows.
    grid: Vec<totals::Row>,
    row_merge: bool,
}

struct Status {
    line: usize,
    text: String,
    depth: usize,
    open: bool,
}

#[derive(Default)]
struct Scan {
    lang: String,
    title: String,
    in_title: bool,
    in_style: bool,
    headings: Vec<(u32, usize)>,
    styles: Vec<String>,
    inline_styles: Vec<String>,
    tables: Vec<Table>,
    stack: Vec<String>,
    imgs_no_alt: Vec<usize>,
    /// `(line, has a title or label)`
    svgs: Vec<(usize, bool)>,
    /// `(line, has a caption)`
    figures: Vec<(usize, bool)>,
    /// `(line, tag, attribute)`
    network: Vec<(usize, String, String)>,
    code: Vec<(usize, String)>,
    /// The open `<td>`: the last cell of the last row of this table.
    cell: Option<usize>,
    /// The open cell of `Table::grid`, `<th>` too.
    grid_cell: Option<usize>,
    metas: HashMap<String, String>,
    parts: Vec<String>,
    /// class name -> lines
    classes: BTreeMap<String, Vec<usize>>,
    style_attrs: Vec<usize>,
    style_blocks: usize,
    status: Vec<Status>,
    /// `(line, sentence of the template)`, outside code (rule H21)
    samples: Vec<(usize, &'static str)>,
}

fn span(v: Option<&str>) -> i64 {
    v.and_then(text::py_int).unwrap_or(1)
}

impl Scan {
    fn in_svg(&self) -> bool {
        self.stack.iter().any(|t| t == "svg")
    }

    fn start(&mut self, line: usize, tag: &str, a: &[(&str, &str)]) {
        let get = |name: &str| attr(a, name).unwrap_or("");
        let inside = self.in_svg();
        let meta_name = text::strip(get("name")).to_lowercase();
        if tag == "meta" && meta_name.starts_with("report-") {
            self.metas.entry(meta_name).or_insert_with(|| text::strip(get("content")).to_owned());
        }
        if let Some(part) = attr(a, "data-part") {
            self.parts.push(text::strip(part).to_lowercase());
        }
        if tag != "svg" && !inside {
            for name in text::split_ws(get("class")) {
                self.classes.entry(name.to_owned()).or_default().push(line);
            }
            if attr(a, "style").is_some() {
                self.style_attrs.push(line);
            }
            self.style_blocks += usize::from(tag == "style");
            if has_class(a, "status") {
                self.status.push(Status { line, text: String::new(), depth: self.stack.len(), open: true });
            }
        }
        match tag {
            "html" => self.lang = text::strip(get("lang")).to_owned(),
            "title" if !inside => (self.in_title, self.title) = (true, String::new()),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.headings.push((tag.chars().nth(1).and_then(|c| c.to_digit(10)).unwrap_or(0), line));
            }
            "style" => {
                self.in_style = true;
                self.styles.push(String::new());
            }
            "script" => self.code.push((line, "<script>".to_owned())),
            _ if EMBEDDED.contains(&tag) => self.code.push((line, format!("<{tag}> (embedded document)"))),
            _ => {}
        }
        if let Some(style) = attr(a, "style") {
            self.inline_styles.push(style.to_owned());
        }
        self.urls(line, tag, a);
        match tag {
            "img" if attr(a, "alt").is_none() => self.imgs_no_alt.push(line),
            "svg" => self.svgs.push((line, !text::strip(get("aria-label")).is_empty())),
            "title" if inside => self.svgs.iter_mut().rev().take(1).for_each(|s| s.1 = true),
            "figure" => self.figures.push((line, false)),
            "figcaption" => self.figures.iter_mut().rev().take(1).for_each(|f| f.1 = true),
            "table" => self.tables.push(Table { line, ..Table::default() }),
            _ => {}
        }
        self.table_part(line, tag, a);
        if !VOID.contains(&tag) {
            self.stack.push(tag.to_owned());
        }
    }

    fn urls(&mut self, line: usize, tag: &str, a: &[(&str, &str)]) {
        let link = matches!(tag, "a" | "area"); // a link the reader may click is not loaded when the page prints
        for (key, value) in a {
            if key.starts_with("on") {
                self.code.push((line, format!("<{tag} {key}> event attribute")));
            }
            let url_attr = URL_ATTRS.contains(key);
            let urls = if url_attr && !(link && matches!(*key, "href" | "xlink:href" | "ping")) {
                vec![(*value).to_owned()]
            } else if matches!(*key, "srcset" | "imagesrcset") {
                srcset_urls(value)
            } else if tag == "meta"
                && *key == "content"
                && text::strip(attr(a, "http-equiv").unwrap_or("")).to_lowercase() == "refresh"
            {
                let found = META_URL.get().map(|r| r.findall(value)).unwrap_or_default();
                found.into_iter().map(str::to_owned).collect()
            } else {
                Vec::new()
            };
            if urls.iter().any(|u| is_network(u)) {
                self.network.push((line, tag.to_owned(), (*key).to_owned()));
            }
            if url_attr && clean_url(value).to_lowercase().starts_with("javascript:") {
                self.code.push((line, format!("<{tag} {key}> javascript: URL")));
            }
        }
    }

    fn table_part(&mut self, line: usize, tag: &str, a: &[(&str, &str)]) {
        let last = self.tables.len().saturating_sub(1);
        let Some(t) = self.tables.last_mut() else { return };
        match tag {
            "thead" => (t.thead, t.in_thead) = (true, true),
            "tbody" => t.in_thead = false,
            "caption" => t.caption = true,
            "tr" if !t.in_thead => {
                t.rows.push(Vec::new());
                t.grid.push(totals::Row { line, ..totals::Row::default() });
            }
            "td" | "th" => {
                t.th += usize::from(tag == "th");
                if span(attr(a, "colspan")).max(span(attr(a, "rowspan"))) > 1 {
                    if t.in_thead { &mut t.head_merge } else { &mut t.body_merge }.add_assign(1);
                }
                if let Some(row) = t.grid.last_mut().filter(|_| !t.in_thead) {
                    row.cells.push((String::new(), span(attr(a, "colspan")).clamp(1, 1000) as usize));
                    t.row_merge |= span(attr(a, "rowspan")) > 1;
                    self.grid_cell = Some(last);
                }
                if tag == "td" && !t.in_thead {
                    let style = attr(a, "style").unwrap_or("").replace(' ', "").to_lowercase();
                    let right = has_class(a, "num") || style.contains("text-align:right");
                    let cell = Cell { text: String::new(), right, free: has_class(a, "text") };
                    match t.rows.last_mut() {
                        Some(row) => row.push(cell),
                        None => t.rows.push(vec![cell]),
                    }
                    self.cell = Some(last);
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: &str) {
        let first = self.stack.iter().position(|t| t == tag);
        if let (Some(at), Some(s)) = (first, self.status.last_mut())
            && at <= s.depth
        {
            s.open = false;
        }
        match tag {
            "title" => self.in_title = false,
            "style" => self.in_style = false,
            "td" | "th" => (self.cell, self.grid_cell) = (None, None),
            "thead" => self.tables.iter_mut().rev().take(1).for_each(|t| t.in_thead = false),
            _ => {}
        }
        if let Some(at) = self.stack.iter().rposition(|t| t == tag) {
            self.stack.truncate(at);
        }
    }

    fn data(&mut self, line: usize, s: &str) {
        if !self.in_style && !self.stack.iter().any(|t| matches!(t.as_str(), "code" | "pre")) {
            self.samples.extend(sample::of(s).into_iter().map(|found| (line, found)));
        }
        if self.in_title && !self.in_svg() {
            self.title.push_str(s);
        }
        if self.in_style
            && let Some(css) = self.styles.last_mut()
        {
            css.push_str(s);
        }
        let row = self.cell.and_then(|t| self.tables.get_mut(t)).and_then(|t| t.rows.last_mut());
        if let Some(cell) = row.and_then(|r| r.last_mut()) {
            cell.text.push_str(s);
        }
        let row = self.grid_cell.and_then(|t| self.tables.get_mut(t)).and_then(|t| t.grid.last_mut());
        if let Some((cell, _)) = row.and_then(|r| r.cells.last_mut()) {
            cell.push_str(s);
        }
        self.status.iter_mut().filter(|i| i.open).for_each(|i| i.text.push_str(s));
    }

    /// All CSS of the page (style elements and style attributes).
    fn css(&self) -> String {
        self.styles.iter().chain(&self.inline_styles).map(String::as_str).collect::<Vec<_>>().join("\n")
    }

    /// `(rule, message)` for H08 (network) and H12 (code, embedded documents); all are FAIL.
    fn offline(&self) -> Vec<(&'static str, String)> {
        let mut found: Vec<(&'static str, String)> = self
            .network
            .iter()
            .map(|(line, tag, key)| ("H08", format!("line {line}: <{tag} {key}> loads from the network")))
            .collect();
        let css = strip_css_comments(&self.css());
        for m in CSS_CANDIDATE.get().map(|r| r.find_iter(&css)).unwrap_or_default() {
            let value = m.groups().into_iter().flatten().next().unwrap_or("");
            if is_network(value) {
                let url = clean_url(value);
                found.push(("H08", format!("CSS loads {} from the network", text::slice(&url, 0, Some(80)))));
            }
        }
        found.extend(self.code.iter().map(|(line, what)| {
            ("H12", format!("line {line}: {what}: a report runs no code (remove it; write the values into the HTML)"))
        }));
        found
    }
}



fn scan_html(s: &str) -> Result<Scan, QErr> {
    let mut scan = Scan::default();
    for (line, token) in html::scan(s)? {
        match token {
            Token::Start { tag, attrs, self_closing } => {
                scan.start(line, &tag, &attr_map(&attrs));
                if self_closing {
                    scan.end(&tag);
                }
            }
            Token::End(tag) => scan.end(&tag),
            Token::Text(s) => scan.data(line, &s),
            Token::Comment(_) => {}
        }
    }
    Ok(scan)
}

/// H08 / H12 findings of an HTML text; html-to-pdf and deck-check run them before the browser starts.
pub fn offline_problems(s: &str) -> Result<Vec<(&'static str, String)>, QErr> {
    Ok(scan_html(s)?.offline())
}

/// Ids used more than once, in order of first use, with their lines. A `<template>` holds no live elements and a
/// `<textarea>` only text, so ids inside them do not count.
pub(crate) fn duplicate_ids(s: &str) -> Result<Vec<(String, Vec<usize>)>, QErr> {
    let mut ids: Vec<(String, Vec<usize>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut inert: Option<(String, usize)> = None;
    for (line, token) in html::scan(s)? {
        match token {
            Token::Start { tag, attrs, self_closing } => {
                if let Some((name, depth)) = &mut inert {
                    *depth += usize::from(*name == tag);
                    continue;
                }
                let id = attrs.into_iter().find(|(k, _)| k == "id").and_then(|(_, v)| v).filter(|v| !v.is_empty());
                if let Some(id) = id {
                    let at = *index.entry(id.clone()).or_insert(ids.len());
                    match ids.get_mut(at) {
                        Some((_, lines)) => lines.push(line),
                        None => ids.push((id, vec![line])),
                    }
                }
                if matches!(tag.as_str(), "template" | "textarea") && !self_closing {
                    inert = Some((tag, 1));
                }
            }
            Token::End(tag) => {
                if let Some((name, depth)) = &mut inert
                    && *name == tag
                {
                    *depth -= 1;
                    if *depth == 0 {
                        inert = None;
                    }
                }
            }
            Token::Text(_) | Token::Comment(_) => {}
        }
    }
    ids.retain(|(_, lines)| lines.len() > 1);
    Ok(ids)
}

/// `id 't' is used 2 times (lines 4, 9): …`
pub(crate) fn id_used(id: &str, lines: &[usize]) -> String {
    let mut shown: Vec<String> = lines.iter().take(8).map(usize::to_string).collect();
    if lines.len() > shown.len() {
        shown.push("...".to_owned());
    }
    let (id, n) = (text::repr(text::slice(id, 0, Some(40))), lines.len());
    let what = "url(#...), href=\"#...\" and aria-labelledby find only the first one";
    format!("id {id} is used {n} times (lines {}): {what}", shown.join(", "))
}

/// The text of an HTML file (`open(path, encoding="utf-8-sig")`); `Ok(None)` = not UTF-8.
pub(crate) fn read_html(path: &Path) -> Result<Option<String>, QErr> {
    let data = std::fs::read(path)?;
    Ok(String::from_utf8(data).ok().map(|s| qlib::fs::universal_newlines(s.strip_prefix('\u{feff}').unwrap_or(&s))))
}

// ---------------------------------------------------------------------------------------------- findings
struct Report<'a> {
    path: &'a str,
    quiet: bool,
    fail: usize,
    check: usize,
    waived: usize,
    waivers: HashMap<String, String>,
}

impl Report<'_> {
    fn fail(&mut self, rule: &str, message: &str) {
        if let Some(reason) = self.waivers.get(rule) {
            self.waived += 1;
            if !self.quiet {
                out::line(&format!("WAIVED {rule} {}: {message} (reason: {reason})", self.path));
            }
            return;
        }
        self.fail += 1;
        out::line(&format!("FAIL {rule} {}: {message}", self.path));
    }

    fn check(&mut self, rule: &str, message: &str) {
        self.check += 1;
        if !self.quiet {
            out::line(&format!("CHECK {rule} {}: {message}", self.path));
        }
    }
}

fn check_html(rep: &mut Report) -> Result<(), QErr> {
    let Some(s) = read_html(Path::new(rep.path))? else {
        rep.fail("H00", "not UTF-8 text");
        return Ok(());
    };
    let scan = scan_html(&s)?;
    waivers(&scan, rep);
    if scan.lang.is_empty() {
        rep.fail("H01", "<html> has no lang attribute (fonts and hyphenation depend on it)");
    }
    if text::strip(&scan.title).is_empty() {
        rep.fail("H02", "no document <title>");
    }
    let mut previous = 0;
    for (level, line) in &scan.headings {
        if previous > 0 && *level > previous + 1 {
            rep.fail("H03", &format!("line {line}: h{level} follows h{previous} (a level is skipped)"));
        }
        previous = *level;
    }
    if scan.headings.iter().filter(|h| h.0 == 1).count() > 1 {
        rep.check("H03", "more than one <h1>");
    }
    let text_class = scan.css().contains("td.text"); // an older copy of the template does not have the class
    scan.tables.iter().for_each(|t| check_table(t, text_class, rep));
    for line in &scan.imgs_no_alt {
        rep.fail("H06", &format!("line {line}: <img> without alt"));
    }
    for (line, _) in scan.svgs.iter().filter(|s| !s.1) {
        rep.fail("H06", &format!("line {line}: <svg> without <title> or aria-label"));
    }
    for (line, _) in scan.figures.iter().filter(|f| !f.1) {
        rep.check("H07", &format!("line {line}: <figure> without <figcaption>"));
    }
    for (rule, message) in scan.offline() {
        rep.fail(rule, &message);
    }
    for (id, lines) in duplicate_ids(&s)? {
        rep.fail("H18", &format!("{}; give each element its own id and change its references too", id_used(&id, &lines)));
    }
    let css = strip_css_comments(&scan.css());
    if !is_match(&AT_PAGE, &css) {
        rep.fail("H09", "no @page rule (page size, margins, page numbers)");
    }
    if !is_match(&BREAK_INSIDE, &css) {
        rep.check("H09", "no break-inside rule: tables, figures and rows may split across pages");
    }
    for decl in FONT_FAMILY.get().map(|r| r.findall(&css)).unwrap_or_default() {
        let decl = text::strip(decl);
        let last = text::strip(decl.rsplit(',').next().unwrap_or("")).trim_matches(['\'', '"']).to_lowercase();
        if !GENERIC.iter().any(|g| last.starts_with(g)) {
            let shown = text::repr(text::slice(decl, 0, Some(60)));
            rep.check("H10", &format!("font-family {shown} ends without a generic family"));
        }
    }
    sample_findings(&scan, &css, rep);
    frame_findings(&scan, rep);
    closed_set_findings(&scan, rep);
    Ok(())
}

/// H21: sentences of the template that are still in the report.
fn sample_findings(scan: &Scan, css: &str, rep: &mut Report) {
    let mut left: Vec<String> = Vec::new();
    for (line, text) in &scan.samples {
        left.push(format!("line {line}: \"{}\"", if text::len(text) > 60 { format!("{}…", text::slice(text, 0, Some(59))) } else { (*text).to_owned() }));
    }
    left.extend(sample::header(css).map(str::to_owned));
    if !left.is_empty() {
        let more = if left.len() > 3 { format!("; {} more", left.len() - 3) } else { String::new() };
        left.truncate(3);
        rep.fail("H21", &format!("sample text of the template is left: {}{more}; write the real content or remove it", left.join(", ")));
    }
}

/// The first column (from 1) of sentences next to three or more columns of short values, when no cell has class `text`:
/// the browser then gives the short columns too much width, or breaks their values.
fn unmarked_text_column(t: &Table) -> Option<usize> {
    let columns = t.rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns < 5 || t.rows.iter().flatten().any(|c| c.free) {
        return None;
    }
    let longest = |col: usize| {
        let words = |c: &Cell| text::width(&c.text.split_whitespace().collect::<Vec<_>>().join(" "));
        t.rows.iter().filter_map(|r| r.get(col)).map(words).max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..columns).map(longest).collect();
    let short = widths.iter().filter(|w| (1..=SHORT_CELL).contains(*w)).count();
    (short >= 3).then(|| widths.iter().position(|w| *w > LONG_CELL).map(|i| i + 1)).flatten()
}

fn check_table(t: &Table, text_class: bool, rep: &mut Report) {
    let line = t.line;
    if !t.thead || t.th == 0 {
        rep.fail("H04", &format!("line {line}: table without <thead> / <th> header cells"));
    }
    if t.body_merge > 0 {
        rep.fail("H05", &format!("line {line}: {} merged cell(s) in the table body", t.body_merge));
    }
    if t.head_merge > 0 {
        rep.check("H05", &format!("line {line}: {} merged header cell(s)", t.head_merge));
    }
    if !t.caption {
        rep.check("H07", &format!("line {line}: table without <caption>"));
    }
    for col in 0..t.rows.iter().map(Vec::len).max().unwrap_or(0) {
        let column = t.rows.iter().filter_map(|r| r.get(col));
        let cells: Vec<&Cell> = column.filter(|c| !text::strip(&c.text).is_empty()).collect();
        let numeric: Vec<&&Cell> =
            cells.iter().filter(|c| is_match(&NUMERIC, &c.text) && is_match(&DIGIT, &c.text)).collect();
        if cells.len() >= 2 && numeric.len() as f64 >= 0.8 * cells.len() as f64 && !numeric.iter().all(|c| c.right) {
            let n = col + 1;
            let m = format!("line {line}: column {n} holds numbers that are not right aligned (class \"num\")");
            rep.check("H11", &m);
        }
    }
    if let Some(n) = unmarked_text_column(t).filter(|_| text_class) {
        let m = format!("line {line}: column {n} holds sentences: give its cells and its header class \"text\"");
        rep.check("H20", &format!("{m}, so that it gets the free width and short values do not wrap"));
    }
    if !t.row_merge {
        for (line, message) in totals::check(&t.grid) {
            rep.check("H19", &format!("line {line}: {message}; correct the number, or say what the row holds"));
        }
    }
}

/// Read `<meta name="report-check-waive" content="H15: reason; H14: reason">` into `rep.waivers`; H17 on misuse.
fn waivers(scan: &Scan, rep: &mut Report) {
    let raw = scan.metas.get("report-check-waive").map_or("", String::as_str);
    for entry in raw.split(';').map(text::strip).filter(|e| !e.is_empty()) {
        let (rule, reason) = entry.split_once(':').unwrap_or((entry, ""));
        let (rule, reason) = (text::strip(rule).to_uppercase(), text::strip(reason));
        if !WAIVABLE.contains(&rule.as_str()) {
            let shown = text::slice(&rule, 0, Some(10));
            let m = format!("waiver for {shown}: this rule cannot be waived (tier 1) or does not exist");
            rep.fail("H17", &m);
        } else if text::len(reason) < 10 {
            rep.fail("H17", &format!("waiver for {rule} has no reason (10 characters or more)"));
        } else {
            rep.waivers.insert(rule, text::slice(reason, 0, Some(120)).to_owned());
        }
    }
}

/// H13 (meta block and fixed parts per report type) and H14 (status symbol without a word).
fn frame_findings(scan: &Scan, rep: &mut Report) {
    let kind = scan.metas.get("report-type").map(|k| k.to_lowercase()).unwrap_or_default();
    let parts = REPORT_PARTS.iter().find(|(k, _)| *k == kind);
    if kind.is_empty() {
        rep.check(
            "H13",
            "no meta block: add <meta name=\"report-type\"> and \"report-date\" (report-structure.md)",
        );
    } else if let Some((_, parts)) = parts {
        let mut position = 0;
        for part in *parts {
            match scan.parts.iter().position(|p| p == part) {
                None => {
                    rep.fail("H13", &format!("{kind} report: required part data-part=\"{part}\" is missing"));
                }
                Some(at) if at < position => {
                    rep.fail("H13", &format!("{kind} report: part \"{part}\" is out of order"));
                }
                Some(at) => position = at,
            }
        }
    } else {
        let known: Vec<&str> = REPORT_PARTS.iter().map(|(k, _)| *k).collect();
        let shown = text::repr(text::slice(&kind, 0, Some(30)));
        rep.fail("H13", &format!("report-type {shown} is not one of {}", known.join(", ")));
    }
    let date = scan.metas.get("report-date");
    if !kind.is_empty() && date.is_none_or(String::is_empty) {
        rep.fail("H13", "no <meta name=\"report-date\"> (YYYY-MM-DD)");
    } else if let Some(date) = date.filter(|d| !is_match(&ISO_DATE, d)) {
        let shown = text::repr(text::slice(date, 0, Some(20)));
        rep.fail("H13", &format!("report-date {shown} is not YYYY-MM-DD"));
    }
    let cells = scan.tables.iter().flat_map(|t| t.rows.iter().flatten().map(|c| (t.line, c.text.as_str())));
    for (line, value) in cells.chain(scan.status.iter().map(|s| (s.line, s.text.as_str()))) {
        let mut chars = value.chars().filter(|c| !SYMBOL_FILLER.contains(*c)).peekable();
        if chars.peek().is_some() && chars.all(|c| STATUS_SYMBOLS.contains(c)) {
            let shown = text::repr(text::slice(text::strip(value), 0, Some(8)));
            rep.fail("H14", &format!("line {line}: status symbol {shown} without a word (\"✓ Done\", not \"✓\")"));
        }
    }
}

/// H15 (class outside the closed set) and H16 (inline style attribute, extra `<style>` block).
fn closed_set_findings(scan: &Scan, rep: &mut Report) {
    for (name, lines) in scan.classes.iter().filter(|(n, _)| !REPORT_CLASSES.contains(&n.as_str())) {
        let m = format!(
            "line {}: class {} is not in the template set ({} use(s)); use a template class",
            lines.first().unwrap_or(&0),
            text::repr(text::slice(name, 0, Some(40))),
            lines.len()
        );
        rep.fail("H15", &m);
    }
    if let Some(first) = scan.style_attrs.first() {
        let n = scan.style_attrs.len();
        rep.fail("H16", &format!("line {first}: {n} inline style attribute(s); move the styling to a template class"));
    }
    if scan.style_blocks > 1 {
        let m = format!("{} <style> blocks; keep the one style block of the template", scan.style_blocks);
        rep.fail("H16", &m);
    }
}

// ---------------------------------------------------------------------------------------------- command line
/// The scripts' own `ArgParser.error`: the text goes to stdout as well as stderr, exit 2 (4.0.0, L4).
/// `usage` = the usage line, program name included.
pub(crate) fn arg_error(usage: &str, msg: &str) -> QErr {
    let prog = usage.split(" [").next().unwrap_or("");
    let text = match msg.split_once("required:") {
        Some((_, rest)) => format!("{prog}: missing parameter(s): {}", text::strip(rest)),
        None => format!("{prog}: {msg}"),
    };
    let line = format!("{text}; usage: {usage} (--help for all)");
    out::line(&line);
    QErr::usage(line)
}

const USAGE: &str = "q design report-check [-h] [--pages PAGES] [--quiet] FILE.html|FILE.pdf [FILE.html|FILE.pdf ...]";
const SPEC: Spec = Spec::new(
    "q design report-check",
    &[
        Opt::value("pages").int().help("expected page count of a PDF"),
        Opt::flag("quiet").help("print FAIL lines and the summary only"),
    ],
    &[Pos::one_or_more("FILE.html|FILE.pdf")],
)
.on_error(|m| arg_error(USAGE, m));

/// `q design report-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let (mut total, mut usage) = (0, false);
    for path in a.pos_all("FILE.html|FILE.pdf") {
        let file = Path::new(path);
        let mut rep =
            Report { path, quiet: a.flag("quiet"), fail: 0, check: 0, waived: 0, waivers: HashMap::new() };
        let ext = file.extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
        if !file.is_file() {
            out::line(&format!("report_check: {path}: no such file"));
            usage = true;
            continue;
        }
        match ext.as_str() {
            "html" | "htm" => check_html(&mut rep)?,
            "pdf" => {
                let (found, info) = pdf::check(&std::fs::read(file)?, a.int("pages").unwrap_or(0), MIN_PPI);
                for (fail, rule, message) in found {
                    if fail { rep.fail(rule, &message) } else { rep.check(rule, &message) }
                }
                if let Some(info) = info.filter(|_| !rep.quiet) {
                    out::line(&format!("INFO {path}: {info}"));
                }
            }
            _ => {
                out::line(&format!("report_check: {path}: only .html and .pdf are checked in this version"));
                usage = true;
                continue;
            }
        }
        let waived = if rep.waived > 0 { format!(", {} WAIVED", rep.waived) } else { String::new() };
        out::line(&format!("report_check: {path}: {} FAIL, {} CHECK{waived}", rep.fail, rep.check));
        total += rep.fail;
    }
    Ok(if usage { 2 } else { i32::from(total > 0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn network_urls() {
        for u in ["http://a", "//host/x", r"\\srv\s", "////srv/a", r"\\/\srv\a", "file://srv/a", "file:////srv/a", "\tht\ntp://a", "x-y:z"] {
            assert!(is_network(u), "{u}");
        }
        for u in ["a/b.png", "C:/x", "data:,x", "file:///C:/x", "file://localhost/x", "file://c:/x", "#a", "", "///x"] {
            assert!(!is_network(u), "{u}");
        }
        assert_eq!(srcset_urls("a.png 1x, b.png 2x (1,2),,c.png,"), vec!["a.png", "b.png", "c.png"]);
    }

    #[test]
    fn a_usage_error_names_the_whole_command() {
        let m = arg_error(USAGE, "the following arguments are required: FILE").to_string();
        assert!(m.contains("q design report-check: missing parameter(s): FILE; usage: q design report-check [-h]"), "{m}");
    }

    #[test]
    fn a_column_of_sentences_without_its_class() {
        let column = |cells: &[&str]| {
            let row: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
            let page = format!("<table><tbody><tr>{row}</tr><tr><td>x</td></tr></tbody></table>");
            unmarked_text_column(&scan_html(&page).unwrap().tables[0])
        };
        let vi = "Rò nước ở trần, phải đặt thùng hứng và rào lối đi";
        let ja = "空調の音が大きいため、会議室の変更を希望";
        for long in [vi, ja, "The supplier delivers the spare parts late"] {
            assert_eq!(column(&["SC-001", "Thang máy A", long, "90", "Rồi"]), Some(3), "{long}");
            // two short columns only, four columns, columns of middle length
            assert_eq!(column(&["1", long, long, long, "90"]), None);
            assert_eq!(column(&["SC-001", long, "90", "Rồi"]), None);
            assert_eq!(column(&["a value of 25 characters.", "a value of 25 characters.", long, "9", "8"]), None);
        }
        assert_eq!(column(&["1", "2", "3", "4", "Thang\n      máy\n      A\n      và\n      B"]), None);
        let marked = format!("<table><tr><td>1<td>2<td>3<td class=\"text\">{vi}<td>5</table>");
        assert_eq!(unmarked_text_column(&scan_html(&marked).unwrap().tables[0]), None);
    }

    /// The H19 lines of a table body.
    fn totals_of(body: &str) -> Vec<String> {
        let page = format!("<table><thead><tr><th>Item<th class=num>Days</tr></thead>\n<tbody>{body}</tbody></table>");
        let scan = scan_html(&page).unwrap();
        scan.tables.iter().filter(|t| !t.row_merge).flat_map(|t| totals::check(&t.grid)).map(|(_, m)| m).collect()
    }

    fn rows(cells: &[(&str, &str)]) -> String {
        cells.iter().map(|(a, b)| format!("<tr><td>{a}</td><td class=\"num\">{b}</td></tr>")).collect()
    }

    #[test]
    fn a_total_that_is_not_the_sum() {
        assert_eq!(
            totals_of(&rows(&[("a", "66"), ("b", "8"), ("Total", "84")])),
            ["row 'Total', column 2: 84 is written, the rows above give 74"]
        );
        for (label, shown) in [("Tổng cộng", "Tổng cộng"), ("合計", "合計"), ("<b>Cộng:</b>", "Cộng")] {
            let found = totals_of(&rows(&[("a", "1.200,5"), ("b", "800,5"), (label, "2.100")]));
            assert_eq!(found, [format!("row '{shown}', column 2: 2.100 is written, the rows above give 2001")]);
        }
        // the thousands mark in some numbers only: the other style would read 1.24 beside 980
        for (cells, message) in [
            (&[("a", "1.240"), ("b", "980"), ("Tổng", "2.320")][..], "row 'Tổng', column 2: 2.320 is written, the rows above give 2220"),
            (&[("a", "1,200円"), ("b", "800円"), ("合計", "2,100円")], "row '合計', column 2: 2,100円 is written, the rows above give 2000"),
            (&[("a", "1,240"), ("b", "980"), ("c", "1,100"), ("Total", "4,320")], "row 'Total', column 2: 4,320 is written, the rows above give 3320"),
            (&[("a", "980"), ("b", "900"), ("Total", "1,980")], "row 'Total', column 2: 1,980 is written, the rows above give 1880"),
            (&[("a", "0.125"), ("b", "0.250"), ("Total", "0.475")], "row 'Total', column 2: 0.475 is written, the rows above give 0.375"),
        ] {
            assert_eq!(totals_of(&rows(cells)), [message]);
        }
        // the label as a header cell, the total in <tfoot>, a label over two columns
        for total in [
            "<tr><th scope=row>Total</th><td>84</td></tr>",
            "</tbody><tfoot><tr><th>Total</th><td>84</td></tr></tfoot>",
        ] {
            assert_eq!(totals_of(&format!("{}{total}", rows(&[("a", "66"), ("b", "8")]))).len(), 1, "{total}");
        }
        let three = "<tr><td>1<td>a<td>66<tr><td>2<td>b<td>8<tr><td colspan=2>Total<td>";
        assert_eq!(totals_of(&format!("{three}84")), ["row 'Total', column 3: 84 is written, the rows above give 74"]);
        assert_eq!(totals_of(&format!("{three}74")), Vec::<String>::new());
    }

    #[test]
    fn a_total_that_is_right_or_no_sum() {
        for good in [
            &[("a", "66"), ("b", "8"), ("Total", "74")][..],
            &[("a", "1,200円"), ("b", "△200円"), ("合計", "1,000円")],
            &[("a", "1.200"), ("b", "1.300"), ("Tổng", "2.500")],
            &[("a", "33.3"), ("b", "33.3"), ("c", "33.3"), ("Total", "100.0")],
            &[("a", "1.240"), ("b", "980"), ("Tổng", "2.220")],
            &[("a", "1,240"), ("b", "980"), ("c", "1,100"), ("Total", "3,320")],
            &[("a", "1.250"), ("b", "2"), ("Total", "3.250")],
            &[("a", "0.125"), ("b", "0.250"), ("Total", "0.375")],
            &[("a", "1.125"), ("b", "0.5"), ("Total", "1.625")],
            // the mean with three decimals, a weighted mean of thousands
            &[("a", "3"), ("b", "4"), ("c", "5.5"), ("Total", "4.167")],
            &[("a", "4"), ("b", "5"), ("Total", "4.500")],
            &[("a", "1.240"), ("b", "980"), ("Tổng", "1.100")],
            &[("a", "10"), ("小計", "10"), ("b", "5"), ("小計", "5"), ("合計", "15")],
            &[("a", "10"), ("b", "4"), ("Tổng nhóm A", "14"), ("c", "5"), ("d", "1"), ("Tổng nhóm B", "6"), ("Tổng", "20")],
            &[("a", "10"), ("b", "4"), ("Total", "14"), ("c", "5"), ("d", "1"), ("Total", "6")],
            // a rate, an average (weighted too), a unit, a dash, one row only, no number
            &[("a", "80%"), ("b", "60%"), ("Total", "70%")],
            &[("a", "4.2"), ("b", "3.6"), ("Tổng", "3.8")],
            &[("a", "3 days"), ("b", "4"), ("Total", "9")],
            &[("a", "7"), ("b", "–"), ("c", "2"), ("Total", "9")],
            &[("a", "1"), ("Total", "9")],
            &[("a", "1"), ("b", "2"), ("Total", "")],
            // a row that only starts with the word
            &[("a", "1"), ("b", "2"), ("Tổng hợp yêu cầu", "9")],
            // a part of the row above, with the word on each row or once
            &[("a", "100"), ("trong đó: x", "30"), ("b", "50"), ("Tổng", "150")],
            &[("a", "100"), ("Trong đó:", ""), ("- x", "30"), ("- y", "20"), ("b", "50"), ("Tổng cộng", "150")],
            &[("a", "100"), ("うち消費税", "10"), ("b", "50"), ("合計", "150")],
            &[("a", "100"), ("(of which x)", "30"), ("b", "50"), ("Total", "150")],
            // a discount without its sign, before a tax, and as a remark
            &[("a", "60"), ("b", "40"), ("Giảm giá", "5"), ("Tổng", "95")],
            &[("a", "1.200.000"), ("b", "800.000"), ("Tạm tính", "2.000.000"), ("Chiết khấu 5%", "100.000"), ("VAT", "190.000"), ("Tổng cộng", "2.090.000")],
            &[("a", "600"), ("b", "400"), ("値引", "50"), ("合計", "950")],
            &[("a", "60"), ("b", "40"), ("Discount given", "5"), ("Total", "100")],
            &[("a", "60"), ("b", "40"), ("Discount", "-5"), ("Total", "95")],
            // what was there, came in and went out
            &[("Tồn đầu kỳ", "10"), ("Nhập", "50"), ("Xuất", "55"), ("Tổng", "5")],
            &[("前月繰越", "10"), ("入庫", "50"), ("出庫", "55"), ("合計", "5")],
            &[("Opening balance", "10"), ("In", "50"), ("Out", "55"), ("Total", "5")],
        ] {
            assert_eq!(totals_of(&rows(good)), Vec::<String>::new(), "{good:?}");
        }
        // a discount does not hide a wrong total, and the number before the name is not the name
        assert_eq!(totals_of(&rows(&[("a", "60"), ("b", "40"), ("Giảm giá", "5"), ("Tổng", "150")])).len(), 1);
        assert_eq!(totals_of(&rows(&[("a", "60"), ("b", "40"), ("Discount", "-5"), ("Total", "101")])).len(), 1);
        assert_eq!(totals_of(&rows(&[("Khai trương đầu năm", "60"), ("Grand opening event", "40"), ("Tổng", "150")])).len(), 1);
        let numbered = "<tr><td>1<td>a<td>100<tr><td>2<td>trong đó: x<td>30<tr><td>3<td>b<td>50<tr><td colspan=2>Tổng<td>150";
        assert_eq!(totals_of(numbered), Vec::<String>::new());
        // a row named like a total is still counted when it holds no sum
        let named = [("Tổng hợp yêu cầu", "9"), ("b", "2"), ("Tổng", "13")];
        assert_eq!(totals_of(&rows(&named)), ["row 'Tổng', column 2: 13 is written, the rows above give 11"]);
        // cells over several rows shift the columns: not read
        let merged = "<tr><td rowspan=2>a<td>1<td>2<tr><td>3<td>4<tr><td>Total<td>9<td>9";
        assert_eq!(totals_of(merged), Vec::<String>::new());
    }

    #[test]
    fn a_text_of_the_template_that_was_not_replaced() {
        let said = |page: &str| {
            let scan = scan_html(page).unwrap();
            let mut rep = Report { path: "r.html", quiet: false, fail: 0, check: 0, waived: 0, waivers: HashMap::new() };
            let (text, _, _) = out::capture(|| {
                sample_findings(&scan, &strip_css_comments(&scan.css()), &mut rep);
                0
            });
            (rep.fail, text)
        };
        let template = include_str!("../../../../plugins/q-design/skills/print/templates/report.html");
        let (n, text) = said(template);
        assert!(n == 1 && text.contains("FAIL H21 r.html: sample text of the template is left: line 11: \"Report title: the main"), "{text}");
        assert!(text.contains("; 10 more; write the real content"), "{text}");
        assert_eq!(said(include_str!("../../../../plugins/q-design/skills/print/templates/one-page.html")).0, 1);
        let (_, text) = said("<p class=meta>Bản 1 · 2026-01-15 · Author or team · Kho A</p><ul>\n<li>Conclusion that follows\n from the results above.</li></ul>");
        assert!(text.contains("left: line 1: \"Author or team\", line 2: \"Conclusion that follows from the results above.\"; write"), "{text}");
        for good in [
            "<title>Báo cáo kho</title><p class=meta>Bản 1 · 2026-01-15 · Nhóm kho · Quý 4</p><li>Kết luận: đổi nhà cung cấp.</li>",
            "<p>結論を先に書く。</p><p class=meta>第1版 · 2026-01-15 · 物流チーム</p>",
            "<p>The main cause, with the evidence. Second cause. The report title is short.</p><p>Author or team: Warehouse</p>",
            "<p>The line <code>Author or team</code> is replaced.</p><pre>Next step, owner, date.</pre>",
            "<style>/* content: \"Report title\" */ @page { @top-left { content: \"Báo cáo kho\" } }</style>",
        ] {
            assert_eq!(said(good), (0, String::new()), "{good}");
        }
    }

    #[test]
    fn the_total_of_a_long_table_is_printed_once() {
        // a browser repeats a table-footer-group at the foot of every page
        let css = strip_css_comments(include_str!("../../../../plugins/q-design/skills/print/templates/report.html"));
        assert!(css.contains("tfoot { display: table-row-group; }"));
    }

    #[test]
    fn an_id_given_twice() -> Result<(), QErr> {
        let page = "<svg><title id=t>a</title></svg>\n<svg aria-labelledby=t><title id=\"t\">b</title></svg><p id=T>\n<b id=u>";
        let found = duplicate_ids(page)?;
        assert_eq!(found, [("t".to_owned(), vec![1, 2])]);
        let m = id_used("t", &[1, 2]);
        assert!(m.starts_with("id 't' is used 2 times (lines 1, 2): url(#"), "{m}");
        assert!(id_used("t", &[1; 9]).contains("used 9 times (lines 1, 1, 1, 1, 1, 1, 1, 1, ...)"));
        // a comment, a template (nested too), a script and shown text hold no second element; an empty id is none
        let page = "<p id=a><!-- <p id=a> --><template><template></template><p id=a></template><script>'<p id=a>'</script>\
                    <textarea><p id=a></textarea>&lt;p id=a&gt;<i id=\"\"><i id=\"\"><use href=\"#a\"/><b id=b data-id=a>";
        assert_eq!(duplicate_ids(page)?, []);
        Ok(())
    }
}
