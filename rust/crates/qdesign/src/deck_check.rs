//! Port of plugins/q-design/skills/deck/scripts/deck_check.py.
//!
//! Checks a 16:9 HTML slide deck (and its PDF) before it is shown or sent. Rules D01-D27 and P01-P11: see
//! references/checks.md of the deck skill. Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = wrong arguments or
//! unreadable input.

use crate::contrast_gate;
use crate::html_to_pdf::basename;
use crate::report_check::{self, arg_error, attr, attr_map, is_match, pdf, read_html};
use crate::ui_lint::css;
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::html::{self, Token};
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::re::flags::{I, S};
use qlib::{fs, num, obj, out, re_static, text};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

const SUMMARY_LINES: usize = 40;
pub(crate) const MAX_CHARS: usize = 30000;
const RATIO: f64 = 16.0 / 9.0;
const RATIO_TOLERANCE: f64 = 0.005;
const MAX_WORDS: usize = 90;
const MAX_CJK_CHARS: usize = 180;
const MAX_BULLETS: usize = 6;
const MIN_PX: f64 = 15.0;
const MIN_PT: f64 = 11.0;
/// Pixels per printed inch of an image on a slide (P10). A full HD picture that fills a 1280 px slide has 144: sharp on
/// the screens a deck is shown on, so the 200 of a paper report would be a false alarm.
const MIN_PPI: f64 = 144.0;
const TALK_MIN_PER_SLIDE: (f64, f64) = (1.0, 2.5);
pub(crate) const FRAME_KINDS: &[&str] = &["title", "section", "closing"];
const VISUAL_TAGS: &[&str] = &["svg", "img", "figure", "table", "picture", "canvas"];
const VISUAL_CLASSES: &[&str] = &["mark", "stat", "stats", "compare", "steps", "visual", "chart", "icon"];
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr",
];

re_static!(
    PLACEHOLDERS,
    concat!(
        r"lorem|ipsum|\bTODO\b|\bTBD\b|\bx{3,}\b|\[insert|\[placeholder|",
        r"Deck title:|Speaker notes for slide|Notes for slide \d|One line of evidence|What the number counts|",
        r"\bPoint (?:one|two)\b|\bStep (?:one|two|three|four)\b|Owner, date|Source: file name|",
        r"First finding|Second finding|Third finding|Presenter · |Subtitle: who it is for|Next step, owner and date"
    ),
    I
);
re_static!(PAGE_BLOCK, r"@page[^{]*\{([^}]*)\}", I);
re_static!(PAGE_SIZE, r"\bsize\s*:\s*([\d.]+)\s*(px|in|cm|mm|pt|pc)\s+([\d.]+)\s*(px|in|cm|mm|pt|pc)", I);
re_static!(WORD, r"[^\W\d_][\w'’-]*|\d[\d.,]*");
re_static!(CSS_COMMENT, r"/\*.*?\*/", S);
re_static!(MEDIA_SCREEN, r"@media\s+screen[^{]*\{(?:[^{}]*\{[^}]*\})*[^}]*\}", I);
re_static!(FONT_SIZE, r"font-size\s*:\s*([\d.]+)\s*(px|pt)\b", I);
re_static!(VAR, r"var\(\s*(--[\w-]+)");
re_static!(HEX, r"^#(?:[0-9a-f]{3}|[0-9a-f]{6})$");
re_static!(
    RGB,
    concat!(
        r"^rgba?\(\s*(\d+(?:\.\d+)?)\s*[, ]\s*(\d+(?:\.\d+)?)\s*[, ]\s*(\d+(?:\.\d+)?)\s*",
        r"(?:[,/]\s*(?:1(?:\.0+)?|100%)\s*)?\)$"
    )
);
re_static!(
    TITLE_LINE,
    r"(?:^|[},\s])h[12][^{,]*\{[^}]*(?:border-bottom\s*:\s*(?!none|0)|text-decoration\s*:\s*underline)",
    I
);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&PLACEHOLDERS, &PAGE_BLOCK, &PAGE_SIZE, &WORD, &CSS_COMMENT, &MEDIA_SCREEN, &FONT_SIZE, &VAR, &HEX, &RGB, &TITLE_LINE]
}

// ---------------------------------------------------------------------------------------------- findings
pub(crate) struct Finding {
    pub fail: bool,
    pub rule: &'static str,
    pub place: String,
    pub message: String,
    pub fix: &'static str,
}

impl Finding {
    pub(crate) fn new(fail: bool, rule: &'static str, place: &str, message: String, fix: &'static str) -> Finding {
        Finding { fail, rule, place: place.to_owned(), message, fix }
    }

    fn status(&self) -> &'static str {
        if self.fail { "FAIL" } else { "CHECK" }
    }

    pub(crate) fn line(&self) -> String {
        format!("{} {} {}: {}; fix: {}", self.status(), self.rule, self.place, self.message, self.fix)
    }

    pub(crate) fn json(&self) -> Value {
        obj! {
            "status" => self.status(), "rule" => self.rule, "where" => self.place.as_str(),
            "message" => self.message.as_str(), "fix" => self.fix,
        }
    }
}

pub(crate) fn fails(findings: &[Finding]) -> usize {
    findings.iter().filter(|f| f.fail).count()
}

/// The findings with every FAIL first, otherwise in order.
pub(crate) fn ordered(findings: &[Finding]) -> Vec<&Finding> {
    let mut list: Vec<&Finding> = findings.iter().collect();
    list.sort_by_key(|f| !f.fail);
    list
}

// ---------------------------------------------------------------------------------------------- HTML scan
#[derive(Default)]
struct Slide {
    line: usize,
    kind: String,
    layout: String,
    title: Option<String>,
    text: Vec<String>,
    /// `<title>` and `<desc>` of the figures: not seen on the slide, so not counted as its words.
    hidden: Vec<String>,
    bullets: usize,
    visual: bool,
    img_no_alt: usize,
    svg_no_title: usize,
    svg_named: bool,
    notes: bool,
    /// The classes on the slide and in it.
    classes: BTreeSet<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Plain,
    Slide,
    Notes,
    Skip,
}

/// Slides, their text, headings, visuals and notes; the CSS text; title and lang.
#[derive(Default)]
struct Scan {
    lang: String,
    title: String,
    css: Vec<String>,
    inline_css: Vec<(usize, String)>,
    slides: Vec<Slide>,
    stack: Vec<(String, Role)>,
    in_title: bool,
    in_style: bool,
    /// The text inside the first h1 / h2 of a slide.
    heading: Option<String>,
    svg_depth: usize,
}

impl Scan {
    fn is_in(&self, role: Role) -> bool {
        self.stack.iter().any(|(_, r)| *r == role)
    }

    fn start(&mut self, line: usize, tag: &str, a: &[(&str, &str)]) {
        let get = |name: &str| attr(a, name).unwrap_or("");
        let classes = text::split_ws(get("class"));
        if !get("style").is_empty() {
            self.inline_css.push((line, get("style").to_owned()));
        }
        match tag {
            "html" if !text::strip(get("lang")).is_empty() => self.lang = text::strip(get("lang")).to_owned(),
            "title" if self.svg_depth == 0 => self.in_title = true,
            "style" => self.in_style = true,
            _ => {}
        }
        let mut role = Role::Plain;
        if tag == "section" && classes.contains(&"slide") {
            role = Role::Slide;
            let (kind, layout) = (get("data-kind").to_owned(), get("data-layout").to_owned());
            let classes = classes.iter().map(|c| (*c).to_owned()).collect();
            self.slides.push(Slide { line, kind, layout, classes, ..Slide::default() });
        } else if classes.contains(&"notes") {
            role = Role::Notes;
            if let Some(s) = self.slides.last_mut() {
                s.notes = true;
            }
        } else if matches!(tag, "script" | "style" | "template") {
            role = Role::Skip;
        }
        if role == Role::Plain && self.is_in(Role::Slide) && !self.is_in(Role::Notes) {
            self.content(tag, a, &classes);
        }
        self.svg_depth += usize::from(tag == "svg");
        if !VOID.contains(&tag) {
            self.stack.push((tag.to_owned(), role));
        }
    }

    /// A tag that is content of the open slide.
    fn content(&mut self, tag: &str, a: &[(&str, &str)], classes: &[&str]) {
        let Some(slide) = self.slides.last_mut() else { return };
        slide.classes.extend(classes.iter().map(|c| (*c).to_owned()));
        slide.visual |= VISUAL_TAGS.contains(&tag) || classes.iter().any(|c| VISUAL_CLASSES.contains(c));
        match tag {
            "img" if attr(a, "alt").is_none() => slide.img_no_alt += 1,
            "svg" if self.svg_depth == 0 => {
                slide.svg_named = !text::strip(attr(a, "aria-label").unwrap_or("")).is_empty();
            }
            "title" if self.svg_depth > 0 => slide.svg_named = true,
            "li" => slide.bullets += 1,
            "h1" | "h2" if slide.title.is_none() && self.heading.is_none() => self.heading = Some(String::new()),
            _ => {}
        }
    }

    fn end(&mut self, tag: &str) {
        match tag {
            "title" if self.svg_depth == 0 => self.in_title = false,
            "style" => self.in_style = false,
            _ => {}
        }
        let in_slide = self.is_in(Role::Slide);
        let slide = self.slides.last_mut().filter(|_| in_slide);
        if tag == "svg" && self.svg_depth > 0 {
            self.svg_depth -= 1;
            if let Some(s) = slide.filter(|_| self.svg_depth == 0) {
                s.svg_no_title += usize::from(!std::mem::take(&mut s.svg_named));
            }
        } else if let (Some(s), "h1" | "h2") = (slide, tag)
            && let Some(h) = self.heading.take()
        {
            s.title = Some(text::split_ws(&h).join(" "));
        }
        if let Some(at) = self.stack.iter().rposition(|(t, _)| t == tag) {
            self.stack.truncate(at);
        }
    }

    fn data(&mut self, s: &str) {
        if self.in_title {
            self.title.push_str(s);
        } else if self.in_style {
            self.css.push(s.to_owned());
        } else if self.is_in(Role::Slide) && !self.is_in(Role::Notes) && !self.is_in(Role::Skip) {
            if let Some(h) = &mut self.heading {
                h.push_str(s);
            }
            let named = self.svg_depth > 0 && self.stack.iter().any(|(t, _)| matches!(t.as_str(), "title" | "desc" | "metadata"));
            if let Some(slide) = self.slides.last_mut() {
                if named { &mut slide.hidden } else { &mut slide.text }.push(s.to_owned());
            }
        }
    }
}

fn scan_html(s: &str) -> Result<Scan, QErr> {
    let mut scan = Scan::default();
    for (line, token) in html::scan(s)? {
        match token {
            Token::Start { tag, attrs, self_closing } => {
                scan.start(line, &tag, &attr_map(&attrs));
                if self_closing && !VOID.contains(&tag.as_str()) {
                    scan.stack.pop();
                }
            }
            Token::End(tag) => scan.end(&tag),
            Token::Text(s) => scan.data(&s),
            Token::Comment(_) => {}
        }
    }
    Ok(scan)
}

fn float(s: &str) -> Result<f64, QErr> {
    text::py_float(s).ok_or_else(|| QErr::failed(format!("could not convert string to float: {}", text::repr(s))))
}

fn to_px(value: &str, unit: &str) -> Result<f64, QErr> {
    let factor = match unit.to_lowercase().as_str() {
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        _ => 1.0,
    };
    Ok(float(value)? * factor)
}

/// `(width px, height px)` of the first `@page` size with two lengths.
fn page_size(css: &str) -> Result<Option<(f64, f64)>, QErr> {
    let blocks = PAGE_BLOCK.get().map(|r| r.findall(css)).unwrap_or_default();
    let Some(m) = blocks.into_iter().find_map(|b| PAGE_SIZE.get().and_then(|r| r.search(b))) else {
        return Ok(None);
    };
    let g = |i| m.group_str(i);
    Ok(Some((to_px(g(1), g(2))?, to_px(g(3), g(4))?)))
}

fn not_wide(w: f64, h: f64) -> bool {
    (w / h - RATIO).abs() > RATIO * RATIO_TOLERANCE
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{ff66}'..='\u{ff9f}')
}

/// `(word count, CJK character count)` of a slide's visible text.
fn words(s: &str) -> (usize, usize) {
    let latin: String = s.chars().map(|c| if is_cjk(c) { ' ' } else { c }).collect();
    (WORD.get().map_or(0, |r| r.find_iter(&latin).len()), s.chars().filter(|c| is_cjk(*c)).count())
}

/// The font sizes below the floor in one CSS text.
fn small_fonts(css: &str) -> Result<Vec<String>, QErr> {
    let cut = |rx: &StaticRe, s: &str| rx.get().map_or_else(|| s.to_owned(), |r| r.sub_fn(s, 0, |_| String::new()));
    let css = cut(&MEDIA_SCREEN, &cut(&CSS_COMMENT, css));
    let mut found = Vec::new();
    for m in FONT_SIZE.get().map(|r| r.find_iter(&css)).unwrap_or_default() {
        let floor = if m.group_str(2).eq_ignore_ascii_case("px") { MIN_PX } else { MIN_PT };
        if float(m.group_str(1))? < floor {
            found.push(m.as_str().to_owned());
        }
    }
    Ok(found)
}

/// Static checks of the deck HTML; returns the slide count.
pub(crate) fn check_html(
    name: &str, page: &str, minutes: f64, require_notes: bool, found: &mut Vec<Finding>,
) -> Result<usize, QErr> {
    let scan = scan_html(page)?;
    let mut add = |fail, rule, message: String, fix| found.push(Finding::new(fail, rule, name, message, fix));
    if scan.lang.is_empty() {
        add(true, "D01", "<html> has no lang attribute".into(), "set <html lang=\"vi|en|ja\">");
    }
    if text::strip(&scan.title).is_empty() {
        let fix = "set <title> to the deck title (it becomes the PDF title)";
        add(true, "D02", "no document <title>".into(), fix);
    }
    if scan.slides.is_empty() {
        add(true, "D03", "no <section class=\"slide\"> found".into(), "start from templates/deck.html");
    }
    for (rule, message) in report_check::offline_problems(page)? {
        let fix =
            "remove the network address, script or embedded document; a deck is one file with inline CSS and SVG";
        add(true, "D04", format!("{rule}: {message}"), fix);
    }
    for (id, lines) in report_check::duplicate_ids(page)? {
        let fix = "give each element its own id and change its references too";
        add(true, "D16", report_check::id_used(&id, &lines), fix);
    }
    let css = scan.css.join("\n");
    match page_size(&css)? {
        None => {
            let fix = "keep '@page { size: 1280px 720px; margin: 0; }'";
            add(true, "D05", "no @page size with width and height".into(), fix);
        }
        Some((w, h)) if not_wide(w, h) => {
            let m = format!("@page size {:.0} x {:.0} px is not 16:9", num::round0(w), num::round0(h));
            add(true, "D05", m, "use '@page { size: 1280px 720px; }'");
        }
        Some(_) => {}
    }
    let mut texts = vec![("<style>".to_owned(), css.as_str())];
    texts.extend(scan.inline_css.iter().map(|(n, s)| (format!("line {n}"), s.as_str())));
    for (place, css) in texts {
        for value in small_fonts(css)? {
            let m = format!("{value} in {place} is below {MIN_PX} px / {MIN_PT} pt");
            add(false, "D10", m, "cut words or split the slide instead of shrinking text");
        }
    }
    if is_match(&TITLE_LINE, &css) {
        let fix = "set the title apart with space or size, not a rule";
        add(false, "D15", "a line under slide titles".into(), fix);
    }
    contrast_findings(name, &scan, &css, page, found);
    let (mut run, mut last) = (0, "");
    for (i, s) in scan.slides.iter().enumerate() {
        run = if !s.layout.is_empty() && s.layout == last { run + 1 } else { 1 };
        last = &s.layout;
        check_slide(&format!("{name} slide {} (line {})", i + 1, s.line), s, require_notes, run == 3, found);
    }
    let n = scan.slides.len();
    if minutes != 0.0 && n > 0 {
        let (low, high) = (minutes / TALK_MIN_PER_SLIDE.1, minutes / TALK_MIN_PER_SLIDE.0);
        if !(low <= n as f64 && n as f64 <= high) {
            let (a, b) = (num::trunc(low + 0.999), num::trunc(high));
            let m = format!("{n} slides for {} minutes (about {a}-{b} fit)", num::fmt_g(minutes));
            found.push(Finding::new(false, "D14", name, m, "cut or merge slides, or ask for more time"));
        }
    }
    Ok(n)
}

// ---------------------------------------------------------------------------------------------- D23
type Shows = fn(&Slide) -> bool;

fn dark(s: &Slide) -> bool {
    s.classes.contains("dark")
}

/// `(front, back, minimum, where the template shows the pair, does this slide show it?)`: the colour pairs of
/// templates/deck.html. 4.5:1 for text; 3:1 for large text (24 px, or 18.7 px bold) (WCAG 2.2 SC 1.4.3).
const PAIRS: &[(&str, &str, f64, &str, Shows)] = &[
    ("--c-text", "--c-paper", 4.5, "text of a light slide", |s| !dark(s)),
    ("--c-muted", "--c-paper", 4.5, "captions, leads and page numbers", |s| !dark(s)),
    ("--c-muted", "--c-support", 4.5, "labels in stat and compare boxes", |s| s.classes.contains("stat")),
    ("--c-on-dark", "--c-dominant", 4.5, "text of a dark slide", |s| {
        ["dark", "pick", "mark"].iter().any(|c| s.classes.contains(*c))
    }),
    ("--c-on-dark-muted", "--c-dominant", 4.5, "lead and captions of a dark slide", dark),
    ("--c-on-dark", "--c-accent", 3.0, "the number in a mark on a dark slide", |s| {
        dark(s) && s.classes.contains("mark")
    }),
    ("--c-dominant", "--c-support", 3.0, "the big number in a stat box", |s| s.classes.contains("stat")),
];

/// `#rgb`, `#rrggbb`, `rgb()` with no transparency, `white` or `black`; anything else is `None`.
fn rgb(value: &str) -> Option<[f64; 3]> {
    let v = text::strip(value).to_lowercase();
    match v.as_str() {
        "white" => return Some([1.0; 3]),
        "black" => return Some([0.0; 3]),
        _ => {}
    }
    if is_match(&HEX, &v) {
        let long: String = if v.len() == 4 { v.chars().flat_map(|c| [c, c]).skip(2).collect() } else { v.replace('#', "") };
        let n = u32::from_str_radix(&long, 16).ok()?;
        return Some([n >> 16, n >> 8, n].map(|c| f64::from(c & 255) / 255.0));
    }
    let m = RGB.get()?.search(&v)?;
    let channel = |i| text::py_float(m.group_str(i)).filter(|x| *x <= 255.0).map(|x| x / 255.0);
    Some([channel(1)?, channel(2)?, channel(3)?])
}

/// The custom properties of `:root` as they hold on a printed slide (`@media print` counts, other groups do not).
fn root_vars(css: &str) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    for rule in css::parse(css, 1) {
        let root = css::split_selectors(&rule.selector).iter().any(|s| matches!(*s, ":root" | "html"));
        let plain = rule.at_stack.iter().all(|a| text::split_ws(a).join(" ") == "@media print");
        if rule.kind == css::Kind::Rule && root && plain {
            vars.extend(rule.decls.into_iter().filter(|d| d.prop.starts_with("--")).map(|d| (d.prop, d.value)));
        }
    }
    vars
}

/// The value of a variable, `var(--other)` followed.
fn value_of<'a>(vars: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    let mut value = text::strip(vars.get(name)?);
    for _ in 0..5 {
        let inner = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')).map(text::strip);
        match inner.and_then(|n| vars.get(n)) {
            Some(next) => value = text::strip(next),
            None => break,
        }
    }
    Some(value)
}

/// D23. FAIL when a slide shows the pair; CHECK when the palette holds it but no slide shows it yet. A variable that the
/// deck does not have or never uses is passed over: then the deck has its own design. A colour in another notation
/// is one CHECK, never a FAIL.
fn contrast_findings(name: &str, scan: &Scan, css: &str, page: &str, found: &mut Vec<Finding>) {
    let vars = root_vars(css);
    let used: HashSet<&str> = VAR.get().map(|r| r.findall(page)).unwrap_or_default().into_iter().collect();
    let mut unread: Vec<String> = Vec::new();
    for (front, back, minimum, place, shows) in PAIRS {
        let value = |name: &'static str| value_of(&vars, name).filter(|_| used.contains(name)).map(|v| (name, v));
        let (Some(a), Some(b)) = (value(front), value(back)) else { continue };
        let (Some(x), Some(y)) = (rgb(a.1), rgb(b.1)) else {
            for (name, v) in [a, b].into_iter().filter(|c| rgb(c.1).is_none()) {
                let shown = format!("{name}: {}", text::slice(v, 0, Some(40)));
                if !unread.contains(&shown) {
                    unread.push(shown);
                }
            }
            continue;
        };
        let ratio = contrast_gate::ratio(x, y);
        if ratio >= *minimum {
            continue;
        }
        let shown = scan.slides.iter().position(shows);
        let on = match shown {
            Some(i) => format!("slide {}", i + 1),
            None => "no slide yet".to_owned(),
        };
        // 4.499 must not read as 4.5
        let shown_ratio = num::round_n(ratio, 2).min(minimum - 0.01);
        let m = format!(
            "{front} ({}) on {back} ({}) has contrast {shown_ratio:.2}:1, below {minimum}:1 ({place}; {on})",
            a.1,
            b.1
        );
        let fix = "change one of the two colours in :root, darker or lighter, until the pair passes";
        found.push(Finding::new(shown.is_some(), "D23", name, m, fix));
    }
    if !unread.is_empty() {
        let m = format!("contrast not checked for {}", unread.join(", "));
        let fix = "write the colour as #rrggbb, or check the pair with contrast-gate";
        found.push(Finding::new(false, "D23", name, m, fix));
    }
}

fn check_slide(place: &str, s: &Slide, require_notes: bool, same_layout: bool, found: &mut Vec<Finding>) {
    let mut add = |fail, rule, message: String, fix| found.push(Finding::new(fail, rule, place, message, fix));
    let joined = s.text.join(" ");
    let body = text::split_ws(&joined).join(" ");
    let title = s.title.as_deref().unwrap_or("");
    let ends = |list: &[&str]| list.iter().any(|e| title.ends_with(e));
    if title.is_empty() {
        add(true, "D06", "no <h1> / <h2> title".into(), "give every slide a title that states its message");
    } else if ends(&[".", "。"]) && !ends(&["...", "…"]) {
        add(false, "D06", "title ends with a period".into(), "drop the final period");
    }
    if !FRAME_KINDS.contains(&s.kind.as_str()) && !s.visual {
        let m = "text only: no chart, table, figure, image or layout block";
        let fix = "use a layout of the template (points, stats, compare, steps) or add a figure";
        add(false, "D07", m.into(), fix);
    }
    let (latin, cjk) = words(&body);
    if latin > MAX_WORDS || cjk > MAX_CJK_CHARS {
        let m = format!("{latin} words / {cjk} CJK characters on the slide (limit {MAX_WORDS} / {MAX_CJK_CHARS})");
        add(false, "D08", m, "move detail to the speaker notes or split the slide");
    }
    if s.bullets > MAX_BULLETS {
        add(false, "D08", format!("{} bullets (limit {MAX_BULLETS})", s.bullets), "group or split the list");
    }
    let all = format!("{body} {title} {}", s.hidden.join(" "));
    if let Some(m) = PLACEHOLDERS.get().and_then(|r| r.search(&all)) {
        let fix = "replace every sample text of the template with the real content";
        add(true, "D09", format!("placeholder or template text left: \"{}\"", m.as_str()), fix);
    }
    if s.img_no_alt > 0 {
        let fix = "add alt=\"...\" (alt=\"\" for decoration)";
        add(true, "D11", format!("{} image(s) without alt text", s.img_no_alt), fix);
    }
    if s.svg_no_title > 0 {
        let m = format!("{} inline SVG(s) without <title> or aria-label", s.svg_no_title);
        add(false, "D11", m, "add <title> inside the SVG");
    }
    if require_notes && !s.notes {
        let fix = "add <aside class=\"notes\"> right after the slide";
        add(false, "D13", "no speaker notes".into(), fix);
    }
    if same_layout {
        add(false, "D12", format!("layout '{}' on 3 slides in a row", s.layout), "vary the layout");
    }
}

// ---------------------------------------------------------------------------------------------- PDF
/// `(width, height)` of each page, from /MediaBox (inherited from the page tree when absent).
fn pdf_pages(data: &[u8]) -> Vec<Option<(f64, f64)>> {
    let objs = pdf::objects(data);
    let size = |b: &[u8]| pdf::media_box(b).map(|[x0, y0, x1, y1]| ((x1 - x0).abs(), (y1 - y0).abs()));
    let boxes: HashMap<u64, (f64, f64)> = objs.iter().filter_map(|(n, b)| Some((n, size(b)?))).collect();
    let page = |(n, body)| {
        let (mut at, mut body, mut seen) = (n, body, HashSet::new());
        loop {
            if let Some(s) = boxes.get(&at) {
                return Some(*s);
            }
            at = pdf::key_ref(body, b"/Parent").filter(|p| seen.insert(*p))?;
            body = objs.get(at).unwrap_or(&[]);
        }
    };
    objs.iter().filter(|(_, b)| pdf::is_page(b)).map(page).collect()
}

/// PDF rules; `slides` = expected page count, 0 = unknown.
pub(crate) fn check_pdf(path: &str, slides: i64, found: &mut Vec<Finding>) -> Result<(), QErr> {
    let data = std::fs::read(path)?;
    let name = basename(path);
    if !data.starts_with(b"%PDF-") {
        found.push(Finding::new(true, "P01", name, "not a PDF file".into(), "print again with q design deck-pdf"));
        return Ok(());
    }
    for (fail, rule, message) in pdf::check(&data, 0, MIN_PPI).0 {
        let fix = match rule {
            "P05" => "use fonts installed on the machine (Segoe UI, Yu Gothic UI) and print again",
            "P07" => "use a font that has these characters and print again",
            "P09" => "install a Japanese font, put it first in --font-ja and print again",
            "P10" => "use the original picture or a screenshot at 2x scale",
            "P11" => "take the font stack and the .num rule of the current deck template and print again",
            _ => "see the print skill's quality gates",
        };
        found.push(Finding::new(fail, rule, name, message, fix));
    }
    let pages = pdf_pages(&data);
    if slides != 0 && i64::try_from(pages.len()) != Ok(slides) {
        let m = format!("{} page(s) for {slides} slide(s)", pages.len());
        let fix =
            "a slide overflowed onto another page, or a page break is missing; run q design deck-pdf and fix the D20 lines";
        found.push(Finding::new(true, "D21", name, m, fix));
    }
    let odd = pages.iter().enumerate().filter(|(_, s)| s.is_none_or(|(w, h)| not_wide(w, h)));
    let odd: Vec<String> = odd.take(10).map(|(i, _)| (i + 1).to_string()).collect();
    if !odd.is_empty() {
        let fix = "keep '@page { size: 1280px 720px; margin: 0; }' and print with q design deck-pdf";
        found.push(Finding::new(true, "D22", name, format!("page(s) {} not 16:9", odd.join(", ")), fix));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------- report
struct Run<'a> {
    findings: Vec<Finding>,
    slides: i64,
    files: String,
    out: Option<&'a str>,
}

impl Run<'_> {
    fn headline(&self) -> String {
        let (f, n) = (fails(&self.findings), self.findings.len());
        let word = if f > 0 { "FAIL" } else { "OK" };
        format!("deck_check: {word} ({f} FAIL, {} CHECK) - {} slide(s)", n - f, self.slides)
    }

    fn json(&self, limit: usize) -> Value {
        let (f, total) = (fails(&self.findings), self.findings.len());
        let shown: Vec<Value> = self.findings.iter().take(limit).map(Finding::json).collect();
        let truncated = shown.len() < total;
        let mut v = obj! {
            "result" => if f > 0 { "FAIL" } else { "OK" }, "slides" => self.slides, "fail" => f, "total" => total,
            "findings" => shown, "truncated" => truncated,
        };
        if let Some(m) = v.as_object_mut() {
            if truncated {
                m.insert("next".into(), format!("q design deck-check {} --out <file>", self.files).into());
            }
            if let Some(path) = self.out {
                m.insert("full_report".into(), path.into());
            }
        }
        v
    }

    fn text(&self, limit: usize) -> String {
        let total = self.findings.len();
        let list = ordered(&self.findings);
        let mut count = limit.min(SUMMARY_LINES - 2 - usize::from(self.out.is_some()));
        loop {
            let mut lines = vec![self.headline()];
            lines.extend(list.iter().take(count).map(|f| f.line()));
            if total > count {
                let more = total - count;
                lines.push(format!("{more} more finding(s); next: q design deck-check {} --out <file>", self.files));
            }
            lines.extend(self.out.map(|p| format!("full report: {p}")));
            let all = lines.join("\n");
            if text::len(&all) <= MAX_CHARS || count == 0 {
                return all;
            }
            count /= 2;
        }
    }

    fn write_full(&self, json: bool) -> Result<(), QErr> {
        let Some(path) = self.out else { return Ok(()) };
        let body = if json {
            pyjson::dumps(&self.json(usize::MAX), pyjson::Opts::utf8().indent(1))
        } else {
            let lines = std::iter::once(self.headline()).chain(self.findings.iter().map(Finding::line));
            lines.collect::<Vec<_>>().join("\n")
        };
        fs::write_text_lf(Path::new(path), &(body + "\n"))
    }
}

const FILES: &str = "DECK.html|DECK.pdf";
const USAGE: &str = "q design deck-check [-h] [--slides SLIDES] [--minutes MINUTES] [--require-notes] [--json] [--out OUT] \
                     [--limit LIMIT] DECK.html|DECK.pdf [DECK.html|DECK.pdf ...]";
const SPEC: Spec = Spec::new(
    "q design deck-check",
    &[
        Opt::value("slides").int().help("expected page count of a PDF given alone"),
        Opt::value("minutes").help("talk length; checks the slide count against it"),
        Opt::flag("require-notes").help("every slide needs speaker notes"),
        Opt::flag("json").help("machine-readable result, same exit code"),
        Opt::value("out").help("full report as a file"),
        Opt::value("limit").int().help("findings printed (default 20)"),
    ],
    &[Pos::one_or_more(FILES).help("DECK.html and / or DECK.pdf")],
)
.on_error(|m| arg_error(USAGE, m));

fn run_checks(html: Option<&String>, pdf: Option<&String>, minutes: f64, a: &Args) -> Result<(Vec<Finding>, i64), QErr> {
    let (mut found, mut slides) = (Vec::new(), a.int("slides").unwrap_or(0));
    if let Some(path) = html {
        let page = read_html(Path::new(path))?;
        let page = page.ok_or_else(|| QErr::failed(format!("{path} is not UTF-8 text; save it as UTF-8")))?;
        let n = check_html(basename(path), &page, minutes, a.flag("require-notes"), &mut found)?;
        slides = i64::try_from(n).unwrap_or(0);
    }
    if let Some(path) = pdf {
        check_pdf(path, slides, &mut found)?;
    }
    Ok((found, slides))
}

/// `q design deck-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let minutes = match a.value("minutes") {
        Some(v) => text::py_float(v).ok_or_else(|| {
            arg_error(USAGE, &format!("argument --minutes: invalid float value: {}", text::repr(v)))
        })?,
        None => 0.0,
    };
    let files = a.pos_all(FILES);
    let of = |exts: &[&str]| -> Vec<&String> {
        files.iter().filter(|f| exts.iter().any(|e| f.to_lowercase().ends_with(e))).collect()
    };
    let (html, pdf) = (of(&[".html", ".htm"]), of(&[".pdf"]));
    let error = |m: &str| {
        out::line(&format!("ERROR {m}"));
        Ok(2)
    };
    if html.len() > 1 || pdf.len() > 1 || html.len() + pdf.len() != files.len() {
        return error("give one .html deck and / or one .pdf file");
    }
    if let Some(path) = html.iter().chain(&pdf).find(|p| !Path::new(p).is_file()) {
        return error(&format!("{path}: no such file"));
    }
    let checked = run_checks(html.first().copied(), pdf.first().copied(), minutes, &a);
    let out_file = a.value("out").filter(|o| !o.is_empty());
    let run = checked.map(|(findings, slides)| Run { findings, slides, files: files.join(" "), out: out_file });
    let run = match run.and_then(|r| r.write_full(a.flag("json")).map(|()| r)) {
        Ok(run) => run,
        Err(e) => return error(&e.msg),
    };
    let limit = usize::try_from(a.int("limit").unwrap_or(20)).unwrap_or(0);
    out::line(&if a.flag("json") {
        pyjson::dumps(&run.json(limit), pyjson::Opts::utf8())
    } else {
        run.text(limit)
    });
    Ok(i32::from(fails(&run.findings) > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn slide_rules() -> Result<(), QErr> {
        let slide = "<section class=\"slide\" data-layout=\"x\"><h2>A.</h2><svg></svg><img src=\"a\">";
        let page = format!(
            "<html lang=\"en\"><title>t</title><style>@page{{size:10in 5.625in}}</style>{slide}<li>Lorem</section>\
             {slide}</section>{slide}<p style=\"font-size:9pt\">x</p></section>"
        );
        let mut found = Vec::new();
        assert_eq!(check_html("d.html", &page, 1.0, true, &mut found)?, 3);
        let rules: Vec<_> = found.iter().map(|f| f.rule).collect();
        let each = ["D06", "D11", "D11", "D13"];
        assert_eq!(rules[..6], ["D10", "D06", "D09", "D11", "D11", "D13"]);
        assert_eq!(rules[6..10], each);
        assert_eq!(rules[10..], ["D06", "D11", "D11", "D13", "D12", "D14"]);
        assert_eq!(words("Xin chào 12,5 kg 日本"), (4, 2));
        Ok(())
    }

    #[test]
    fn words_nobody_sees_are_not_counted() -> Result<(), QErr> {
        let run = |visible: &str, desc: &str| -> Result<Vec<&'static str>, QErr> {
            let page = format!(
                "<html lang=vi><title>t</title><style>@page{{size:16in 9in}}</style><section class=slide><h2>Lỗi giảm</h2>\
                 <svg><title>Lỗi</title><desc>{desc}</desc><metadata>{desc}</metadata><text>{visible}</text></svg></section>"
            );
            let mut found = Vec::new();
            check_html("d.html", &page, 0.0, false, &mut found)?;
            Ok(found.into_iter().map(|f| f.rule).collect())
        };
        let (many, cjk) = ("tháng 42 ".repeat(60), "件数".repeat(120));
        assert_eq!(run("42", &many)?, Vec::<&str>::new());
        assert_eq!(run("42", &cjk)?, Vec::<&str>::new());
        assert_eq!((run(&many, "x")?, run(&cjk, "x")?), (vec!["D08"], vec!["D08"]));
        // sample text is found there all the same
        assert_eq!(run("42", "TODO")?, vec!["D09"]);
        Ok(())
    }

    fn d23(style: &str, slides: &str) -> Result<Vec<(bool, String)>, QErr> {
        let page = format!("<html lang=en><title>t</title><style>@page{{size:16in 9in}}{style}</style>{slides}");
        let mut found = Vec::new();
        check_html("d.html", &page, 0.0, false, &mut found)?;
        Ok(found.into_iter().filter(|f| f.rule == "D23").map(|f| (f.fail, f.message)).collect())
    }

    /// The palette and the rules of templates/deck.html that use it, with the accent given.
    fn palette(accent: &str) -> String {
        format!(
            ":root {{ --c-dominant: #1f3a4d; --c-support: #e6eef2; --c-accent: {accent};\n --c-paper: #ffffff; --c-text: #17232c; \
             --c-muted: #50606b; --c-on-dark: #ffffff; --c-on-dark-muted: #c9d6de; }}\
             .slide {{ background: var(--c-paper); color: var( --c-text ) }} .lead {{ color: var(--c-muted) }}\
             .dark {{ background: var(--c-dominant); color: var(--c-on-dark) }} .dark .lead {{ color: var(--c-on-dark-muted) }}\
             .dark .mark {{ background: var(--c-accent) }} .stat {{ background: var(--c-support) }}"
        )
    }

    const DARK: &str = "<section class=\"slide dark\"><h2>A</h2></section>";
    const DARK_MARK: &str = "<section class=\"slide dark\"><h2>A</h2><span class=mark>1</span></section>";

    #[test]
    fn template_contrast() -> Result<(), QErr> {
        for accent in ["#d98a2b", "#d9822b", "#d98", "rgb(217, 138, 43)", "rgb(217 138 43 / 1)"] {
            let style = palette(accent);
            let found = d23(&style, DARK)?;
            assert_eq!(found.len(), 1, "{accent}");
            assert!(found.iter().all(|f| !f.0 && f.1.contains("no slide yet")), "{found:?}");
            assert!(d23(&style, DARK_MARK)?.iter().all(|f| f.0), "{accent}");
        }
        let found = d23(&palette("#d9822b"), DARK_MARK)?;
        let want = "--c-on-dark (#ffffff) on --c-accent (#d9822b) has contrast 2.93:1, below 3:1 (the number in a mark on a dark \
                    slide; slide 1)";
        assert_eq!(found, [(true, want.to_owned())]);
        assert_eq!(d23(&palette("#c56f1a"), DARK_MARK)?, []);
        Ok(())
    }

    #[test]
    fn contrast_reads_what_the_page_uses() -> Result<(), QErr> {
        let light = "<section class=slide><h2>A</h2></section>";
        let css = |root: &str, rest: &str| format!(":root{{{root}}} p{{color:var(--c-text);background:var(--c-paper)}}{rest}");
        let bad = "--c-text:#999;--c-paper:white0;--c-paper:#fff";
        assert_eq!(d23(&css(bad, ""), light)?.len(), 1);
        // print wins over the screen and over an earlier :root
        assert_eq!(d23(&css(bad, "@media print{:root{--c-text:#111}}"), light)?, []);
        assert_eq!(d23(&css("--c-text:#111;--c-paper:#fff", "@media screen{:root{--c-text:#999}}"), light)?, []);
        assert_eq!(d23(&css("--c-text:black;--c-paper: White", ""), light)?, []);
        // one variable missing, or never used
        assert_eq!(d23(&css("--c-text:#999", ""), light)?, []);
        assert_eq!(d23(":root{--c-text:#999;--c-paper:#fff}", light)?, []);
        assert_eq!(d23(&css("--ink:#999;--c-text:var(--ink);--c-paper:#fff", ""), light)?.len(), 1);
        // a colour that cannot be read is never a FAIL
        for paper in ["oklch(95% 0.02 250)", "rgba(0,0,0,.5)", "#ffffff80", "ivory", "var(--none)"] {
            let found = d23(&css(&format!("--c-text:#999;--c-paper:{paper}"), ""), light)?;
            assert_eq!(found, [(false, format!("contrast not checked for --c-paper: {paper}"))]);
        }
        Ok(())
    }

    #[test]
    fn duplicate_ids_in_a_deck() -> Result<(), QErr> {
        let slide = |id: &str| format!("<section class=slide><h2>A</h2><svg><title id={id}>x</title></svg></section>\n");
        let run = |b: &str| -> Result<Vec<String>, QErr> {
            let page = format!("<html lang=en><title>t</title><style>@page{{size:16in 9in}}</style>\n{}{}", slide("a"), slide(b));
            let mut found = Vec::new();
            check_html("d.html", &page, 0.0, false, &mut found)?;
            Ok(found.into_iter().filter(|f| f.rule == "D16" && f.fail).map(|f| f.message).collect())
        };
        assert!(run("a")?.iter().all(|m| m.starts_with("id 'a' is used 2 times (lines 2, 3)")));
        assert_eq!((run("a")?.len(), run("b")?.len()), (1, 0));
        Ok(())
    }
}
