//! Port of plugins/q-design/skills/diagram/scripts/diagram.py @71763a35b18d.
//!
//! One diagram from a small JSON spec: SVG, draw.io or Mermaid. Types: flow, block, sequence, state, er; limits per
//! diagram: `limits`. Exit 0 = written / check passed, 1 = the spec or the layout has a problem (nothing
//! written), 2 = usage (bad option, unreadable spec file, output exists without `--force`).
//!
//! Split: this file = constants, spec check (`validate`), sizes, `build`, summary / JSON and the
//! command line; `diagram/spine.rs` = a flow around its main path; `diagram/layout.rs` = layered layout, edge routing, labels, sequence layout, frame and layout
//! checks; `diagram/render.rs` = SVG, draw.io and Mermaid writers; `diagram/er.rs` = what only type `er` needs;
//! `diagram/alt.rs` = the diagram in words (title and description).

mod alt;
mod er;
mod layout;
mod render;
mod spine;

use crate::svg_chart::wrap::wrap_name;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::{fs as qfs, num, out, text};
use std::path::Path;

// ---------------------------------------------------------------------------------------------- constants

/// Other orders tried when the first layout has a problem.
const TRIES: u32 = 40;
const LABEL_MAX_CHARS: usize = 40;
const LABEL_MAX_LINES: usize = 2;
const WRAP_PX: f64 = 190.0;
const ITEMS_MAX: usize = 6;
const ITEM_MAX_CHARS: usize = 60;
const NOTE_MAX_CHARS: usize = 120;
const SUMMARY_MAX_LINES: usize = 40;
const PROBLEM_LINES: usize = 20;
const JSON_MAX_CHARS: usize = 30000;
const FONT: f64 = 14.0;
const FONT_ITEM: f64 = 13.0;
const FONT_EDGE: f64 = 12.0;
const FONT_TITLE: f64 = 18.0;
const LH: f64 = 1.4;
const PAD_X: f64 = 18.0;
const PAD_Y: f64 = 12.0;
const MIN_W: f64 = 128.0;
const MIN_H: f64 = 48.0;
const NODE_GAP: f64 = 56.0;
const DUMMY_GAP: f64 = 28.0;
const MARGIN: f64 = 32.0;
const GROUP_PAD: f64 = 20.0;
const GROUP_TITLE: f64 = 26.0;
const INK: &str = "#1F2933";
const LINE: &str = "#4A5568";
const MUTED: &str = "#718096";
#[cfg(test)]
const TONE_MIN_CONTRAST: f64 = 4.5;

const TOP_KEYS: [&str; 10] = ["type", "title", "direction", "lang", "order", "nodes", "edges", "groups", "note", "role_fill"];
const NODE_KEYS: [&str; 7] = ["id", "label", "shape", "items", "group", "tone", "role"];
const EDGE_KEYS: [&str; 5] = ["from", "to", "label", "style", "kind"];
const GROUP_KEYS: [&str; 2] = ["id", "label"];
const RESERVED: [&str; 18] = [
    "end", "subgraph", "graph", "flowchart", "state", "note", "participant", "class", "style", "click", "default",
    "direction", "loop", "alt", "opt", "par", "rect", "actor",
];
const RESERVED_LAST: &str = "as";
const POINT_SHAPES: [&str; 3] = ["initial", "final", "choice"];
const NO_TONE_SHAPES: [&str; 2] = ["initial", "final"];
const TYPE_NAMES: [&str; 5] = ["flow", "block", "state", "sequence", "er"];

/// `TONES`: tone -> fill, stroke, text (neutral colour names, text / fill contrast at least 4.5:1).
const TONES: [(&str, &str, &str, &str); 6] = [
    ("blue", "#E3EEFC", "#2A5DB0", "#17376B"),
    ("green", "#E4F4EA", "#2F855A", "#1B4D33"),
    ("purple", "#EEE8F9", "#6B46C1", "#3E2680"),
    ("amber", "#FDF0D5", "#B7791F", "#5C3D0A"),
    ("rose", "#FBE6EA", "#C53050", "#7A1530"),
    ("teal", "#DDF3F2", "#2C7A7B", "#134042"),
];

fn tone_names() -> Vec<&'static str> {
    TONES.iter().map(|t| t.0).collect()
}

/// The look of a step without a role beside steps that have a fill.
const PLAIN: &str = "plain";

fn tone_colors(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    if name == PLAIN {
        return Some(("#FFFFFF", "#3B4A5A", INK));
    }
    TONES.iter().find(|t| t.0 == name).map(|t| (t.1, t.2, t.3))
}

/// Same families as `data/report-tokens.json`. Without a Japanese name a Linux browser takes a Chinese font. The
/// draw.io writer uses the first name only.
fn fonts(lang: &str) -> &'static str {
    match lang {
        "ja" => {
            "Yu Gothic UI, Yu Gothic, Hiragino Sans, Noto Sans JP, Noto Sans CJK JP, IPAexGothic, IPAPGothic, IPAGothic, Segoe UI, Noto Sans, sans-serif"
        }
        _ => {
            "Segoe UI, Noto Sans, Helvetica Neue, Arial, Yu Gothic UI, Yu Gothic, Hiragino Sans, Noto Sans JP, Noto Sans CJK JP, IPAexGothic, IPAPGothic, IPAGothic, sans-serif"
        }
    }
}

/// `STYLE`: fill, stroke of a shape.
fn style(shape: &str) -> (&'static str, &'static str) {
    match shape {
        "start" | "end" => ("#E8F4EC", "#2F855A"),
        "decision" | "choice" => ("#FFF7E6", "#B7791F"),
        "io" | "store" => ("#EEF4FF", "#2A5DB0"),
        "external" => ("#FFFFFF", "#718096"),
        "initial" => (INK, INK),
        "final" => ("#FFFFFF", INK),
        "note" => ("#FFFBEA", "#B7791F"),
        "entity" => ("#E8EEF6", "#3B4A5A"),
        _ => ("#F4F7FB", "#3B4A5A"),
    }
}

struct TypeDef {
    shapes: &'static [&'static str],
    default: &'static str,
    dir: &'static str,
}

fn type_def(kind: &str) -> Option<TypeDef> {
    Some(match kind {
        "flow" => TypeDef { shapes: &["process", "start", "end", "decision", "io", "store"], default: "process", dir: "TB" },
        "block" => TypeDef { shapes: &["box", "store", "external"], default: "box", dir: "LR" },
        "state" => TypeDef { shapes: &["state", "initial", "final", "choice"], default: "state", dir: "TB" },
        "sequence" => TypeDef { shapes: &["participant", "store", "external"], default: "participant", dir: "LR" },
        "er" => TypeDef { shapes: &["entity"], default: "entity", dir: "LR" },
        _ => return None,
    })
}

/// Most nodes and edges of a diagram. A flow around its main path is clean up to 24 nodes (239 of 240 random ones with
/// 6 to 24 nodes pass, 2026-12-31), tables up to 16 (30 of 30 with 24 edges); blocks in groups pass in 13 of 30 with 9 nodes and 12 edges already.
fn limits(kind: &str) -> (usize, usize) {
    match kind {
        "flow" => (24, 36),
        "er" => (16, 24),
        _ => (9, 12),
    }
}

fn rank_gap(direction: &str) -> f64 {
    if direction == "TB" { 80.0 } else { 96.0 }
}

// ---------------------------------------------------------------------------------------------- small helpers

/// `seq[i]` without a panic: the default value outside the range (workspace lint: no indexing).
pub(crate) trait At<T> {
    fn at(&self, i: usize) -> T;
}

impl<T: Copy + Default> At<T> for [T] {
    fn at(&self, i: usize) -> T {
        self.get(i).copied().unwrap_or_default()
    }
}

/// `seq[i] = x` without a panic (nothing happens outside the range).
pub(crate) fn put<T>(v: &mut [T], i: usize, x: T) {
    if let Some(s) = v.get_mut(i) {
        *s = x;
    }
}

pub(crate) type P = (f64, f64);
/// A box `(x, y, w, h)`; node geometry is `(cx, cy, w, h)`.
pub(crate) type B = (f64, f64, f64, f64);

/// Python `xml.sax.saxutils.escape(s, {'"': '&quot;'})`.
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `str(value)` of a JSON value as Python prints it.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => pyjson::repr(other),
    }
}

fn repr_opt(v: Option<&Value>) -> String {
    v.map_or_else(|| "None".to_owned(), pyjson::repr)
}

fn is_text(v: Option<&Value>) -> bool {
    v.is_some_and(Value::is_string)
}

fn chars(s: &str) -> usize {
    text::nfc(s).chars().count()
}

/// `ID_RE.match(s)`: `^[A-Za-z][A-Za-z0-9_]{0,31}$` (the `$` also accepts one final newline).
fn id_ok(s: &str) -> bool {
    let s = s.strip_suffix('\n').unwrap_or(s);
    let mut it = s.chars();
    let first_ok = it.next().is_some_and(|c| c.is_ascii_alphabetic());
    first_ok && s.chars().count() <= 32 && it.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn reserved(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    RESERVED.contains(&l.as_str()) || l == RESERVED_LAST
}

// ---------------------------------------------------------------------------------------------- problems

pub(crate) struct Problem {
    pub code: &'static str,
    pub whr: String,
    pub message: String,
    pub fix: String,
}

impl Problem {
    fn new(code: &'static str, whr: impl Into<String>, message: impl Into<String>, fix: impl Into<String>) -> Problem {
        Problem { code, whr: whr.into(), message: message.into(), fix: fix.into() }
    }

    fn line(&self) -> String {
        format!("{} {}: {} Fix: {}", self.code, self.whr, self.message, self.fix)
    }

    fn as_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("code".into(), Value::from(self.code));
        m.insert("where".into(), Value::from(self.whr.as_str()));
        m.insert("message".into(), Value::from(self.message.as_str()));
        m.insert("fix".into(), Value::from(self.fix.as_str()));
        Value::Object(m)
    }
}

// ---------------------------------------------------------------------------------------------- text

fn char_em(ch: char) -> f64 {
    if text::east_asian_wide(ch) {
        return 1.0;
    }
    let base = text::nfd(&ch.to_string()).chars().next().unwrap_or(ch);
    if base == ' ' {
        return 0.28;
    }
    if "iljtfrI.,:;|!'`()[]{}/\\-".contains(base) {
        return 0.34;
    }
    if "mwMW@%".contains(base) {
        return 0.86;
    }
    if base.is_uppercase() {
        return 0.64;
    }
    if base.is_ascii_digit() || matches!(base, '\u{b2}' | '\u{b3}' | '\u{b9}') {
        return 0.56;
    }
    0.53
}

pub(crate) fn text_w(s: &str, size: f64) -> f64 {
    let mut sum = 0.0;
    for c in s.chars() {
        if text::combining(c) == 0 {
            sum += char_em(c);
        }
    }
    sum * size * 1.06
}

/// `re.findall(r'\S+\s*', text)`.
fn tokens_ws(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs.at_char(i).is_some_and(text::is_space) {
            i += 1;
            continue;
        }
        let mut tok = String::new();
        while let Some(c) = cs.at_char(i).filter(|c| !text::is_space(*c)) {
            tok.push(c);
            i += 1;
        }
        while let Some(c) = cs.at_char(i).filter(|c| text::is_space(*c)) {
            tok.push(c);
            i += 1;
        }
        out.push(tok);
    }
    out
}

trait AtChar {
    fn at_char(&self, i: usize) -> Option<char>;
}

impl AtChar for Vec<char> {
    fn at_char(&self, i: usize) -> Option<char> {
        self.get(i).copied()
    }
}

/// Greedy wrap at spaces; Japanese text breaks between words where that takes no line more.
pub(crate) fn wrap(s: &str, size: f64, width: f64) -> Vec<String> {
    let lines = wrap_greedy(s, size, width);
    if lines.len() < 2 || !s.chars().any(text::east_asian_wide) {
        return lines;
    }
    Some(wrap_name(s, size, width)).filter(|l| l.len() <= lines.len()).unwrap_or(lines)
}

/// Text without spaces breaks between characters.
fn wrap_greedy(s: &str, size: f64, width: f64) -> Vec<String> {
    let tokens: Vec<String> = if text::strip(s).contains(' ') { tokens_ws(s) } else { s.chars().map(String::from).collect() };
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for tok in tokens {
        let cand = format!("{cur}{tok}");
        if !cur.is_empty() && text_w(text::rstrip(&cand), size) > width {
            lines.push(text::rstrip(&cur).to_owned());
            cur = tok;
        } else {
            cur = cand;
        }
    }
    if !text::strip(&cur).is_empty() {
        lines.push(text::rstrip(&cur).to_owned());
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
fn luminance(hex: &str) -> f64 {
    let chan = |i: usize| -> f64 {
        let c = hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(0.0, |v| f64::from(v) / 255.0);
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * chan(1) + 0.7152 * chan(3) + 0.0722 * chan(5)
}

#[cfg(test)]
fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

// ---------------------------------------------------------------------------------------------- difflib

/// `SequenceMatcher.find_longest_match` without junk: `(besti, bestj, size)`.
fn longest_match(a: &[char], alo: usize, ahi: usize, b: &[char], blo: usize, bhi: usize) -> (usize, usize, usize) {
    let (mut besti, mut bestj, mut best) = (alo, blo, 0usize);
    let mut j2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in alo..ahi {
        let mut new: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for j in blo..bhi {
            if a.get(i) != b.get(j) {
                continue;
            }
            let prev = j.checked_sub(1).and_then(|p| j2len.get(&p)).copied().unwrap_or(0);
            let k = prev + 1;
            new.insert(j, k);
            if k > best {
                besti = i + 1 - k;
                bestj = j + 1 - k;
                best = k;
            }
        }
        j2len = new;
    }
    (besti, bestj, best)
}

/// Sum of the sizes of the matching blocks.
fn matched(a: &[char], alo: usize, ahi: usize, b: &[char], blo: usize, bhi: usize) -> usize {
    let (i, j, k) = longest_match(a, alo, ahi, b, blo, bhi);
    if k == 0 {
        return 0;
    }
    let mut total = k;
    if alo < i && blo < j {
        total += matched(a, alo, i, b, blo, j);
    }
    if i + k < ahi && j + k < bhi {
        total += matched(a, i + k, ahi, b, j + k, bhi);
    }
    total
}

/// `SequenceMatcher(None, a, b).ratio()`.
fn ratio(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let t = a.len() + b.len();
    if t == 0 {
        return 1.0;
    }
    2.0 * matched(&a, 0, a.len(), &b, 0, b.len()) as f64 / t as f64
}

/// `difflib.get_close_matches(word, possibilities, n=1)` (cutoff 0.6; the best `(score, text)` wins).
fn close_match<'a>(word: &str, possibilities: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<(f64, &'a str)> = None;
    for x in possibilities {
        let r = ratio(x, word);
        if r < 0.6 {
            continue;
        }
        let better = match best {
            None => true,
            Some((br, bx)) => r > br || (r == br && *x > bx),
        };
        if better {
            best = Some((r, x));
        }
    }
    best.map(|b| b.1)
}

fn suggest(key: &str, allowed: &[&str]) -> String {
    close_match(key, allowed).map_or_else(String::new, |n| format!("did you mean \"{n}\"? "))
}

// ---------------------------------------------------------------------------------------------- model

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Route {
    #[default]
    Down,
    Back,
    SelfLoop,
    Same,
}

#[derive(Clone)]
pub(crate) struct Node {
    pub id: String,
    pub label: String,
    pub lines: Vec<String>,
    pub items: Vec<String>,
    /// `flow` only: who does the step.
    pub role: Option<String>,
    pub shape: String,
    pub group: Option<String>,
    pub tone: Option<String>,
    /// `er` only.
    pub fields: Vec<er::Field>,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub lines: Vec<String>,
    pub style: String,
    pub kind: String,
    /// `er` only: cardinality at `from` and at `to`.
    pub card: Option<(er::Card, er::Card)>,
    pub route: Route,
    pub side: i32,
    pub points: Vec<P>,
    pub label_box: Option<B>,
    pub note_box: Option<B>,
}

#[derive(Clone)]
pub(crate) struct Group {
    pub id: String,
    pub label: String,
}

#[derive(Clone)]
pub(crate) struct Model {
    pub ty: String,
    pub title: String,
    pub note: String,
    pub direction: String,
    pub lang: String,
    pub order: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub crossings: usize,
    pub layers: Vec<Vec<usize>>,
    pub rank: Vec<usize>,
    /// `(cx, cy, w, h)` of every item; items from `nodes.len()` on are dummies of long edges.
    pub geo: Vec<B>,
    pub main_c: Vec<f64>,
    pub lay_size: Vec<f64>,
    pub gap_after: Vec<f64>,
    pub w: i64,
    pub h: i64,
    pub seq_bottom: f64,
    /// Drawn by `spine`: less air, larger small print.
    pub compact: bool,
    /// Size in print with the other `direction`, when that is clearly larger.
    pub turned: Option<f64>,
}

impl Model {
    fn line_h(&self) -> f64 {
        if self.compact { spine::LINE_H } else { LH }
    }

    fn edge_font(&self) -> f64 {
        if self.compact { spine::FONT_ROLE } else { FONT_EDGE }
    }

    fn margin(&self) -> f64 {
        if self.compact { 14.0 } else { MARGIN }
    }

    pub fn id(&self, i: usize) -> &str {
        self.nodes.get(i).map_or("", |n| n.id.as_str())
    }
}

// ---------------------------------------------------------------------------------------------- spec

fn check_keys(obj: &Map<String, Value>, allowed: &[&str], whr: &str, p: &mut Vec<Problem>) {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            p.push(Problem::new(
                "S02",
                whr,
                format!("unknown key \"{key}\"."),
                format!("{}allowed keys: {}.", suggest(key, allowed), allowed.join(", ")),
            ));
        }
    }
}

fn read_spec(path: &str) -> Result<(Option<Value>, Vec<Problem>), std::io::Error> {
    let raw = std::fs::read(path)?;
    let body = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    let Ok(txt) = std::str::from_utf8(body) else {
        return Ok((None, vec![Problem::new("S01", path, "the spec is not UTF-8 text.", "save the file as UTF-8.")]));
    };
    match pyjson::loads(txt) {
        Ok(v) => Ok((Some(v), Vec::new())),
        Err(e) => {
            let raw_msg = e.msg.strip_prefix("JSONDecodeError: ").unwrap_or(&e.msg).to_owned();
            let (msg, pos) = match raw_msg.split_once(" at line ") {
                Some((m, rest)) => (m.to_owned(), Some(rest.to_owned())),
                None => (raw_msg, None),
            };
            let pos = pos.or_else(|| msg.starts_with("Unexpected UTF-8 BOM").then(|| "1 column 1".to_owned()));
            let whr = match pos.as_deref().and_then(|r| r.split_once(" column ")) {
                Some((l, c)) => format!("line {l} column {}", c.split(|ch: char| !ch.is_ascii_digit()).next().unwrap_or("")),
                None => path.to_owned(),
            };
            Ok((
                None,
                vec![Problem::new(
                    "S01",
                    whr,
                    format!("the spec is not valid JSON ({}).", python_json_message(&msg)),
                    "fix the JSON at that place (commas, quotes, brackets).",
                )],
            ))
        }
    }
}

/// serde_json wording -> the `json.JSONDecodeError` wording the script printed.
fn python_json_message(m: &str) -> String {
    let t = m.trim_end();
    if t.starts_with("expected value") || t.starts_with("expected ident") || t.starts_with("EOF while parsing a value") {
        "Expecting value".into()
    } else if t.starts_with("expected `,` or") {
        "Expecting ',' delimiter".into()
    } else if t.starts_with("expected `:`") {
        "Expecting ':' delimiter".into()
    } else if t.starts_with("key must be a string") || t.starts_with("expected string") {
        "Expecting property name enclosed in double quotes".into()
    } else if t.starts_with("trailing characters") {
        "Extra data".into()
    } else if t.starts_with("control character") {
        "Invalid control character at".into()
    } else if t.starts_with("invalid escape") {
        "Invalid \\escape".into()
    } else if t.starts_with("EOF while parsing a string") {
        "Unterminated string starting at".into()
    } else if t.starts_with("EOF while parsing") {
        "Expecting ',' delimiter".into()
    } else {
        t.to_owned()
    }
}

/// Problems of the spec itself (before any layout). Returns `(model or None, problems)`.
fn validate(spec: &Value) -> (Option<Model>, Vec<Problem>) {
    let mut p: Vec<Problem> = Vec::new();
    let Some(obj) = spec.as_object() else {
        return (None, vec![Problem::new("S01", "spec", "the spec must be a JSON object.", "start from --example flow.")]);
    };
    check_keys(obj, &TOP_KEYS, "spec", &mut p);
    let kind_v = obj.get("type");
    let Some((kind, t)) = kind_v.and_then(Value::as_str).and_then(|k| type_def(k).map(|t| (k, t))) else {
        p.push(Problem::new(
            "S03",
            "type",
            format!("type is {}.", repr_opt(kind_v)),
            format!("use one of: {}.", TYPE_NAMES.join(", ")),
        ));
        return (None, p);
    };
    let mut direction = t.dir.to_owned();
    if let Some(v) = obj.get("direction") {
        match v.as_str() {
            Some(s) if s == "TB" || s == "LR" => direction = s.to_owned(),
            _ => p.push(Problem::new(
                "S03",
                "direction",
                format!("direction is {}.", pyjson::repr(v)),
                "use \"TB\" (top to bottom) or \"LR\".",
            )),
        }
    }
    let mut lang = "en".to_owned();
    if let Some(v) = obj.get("lang") {
        match v.as_str() {
            Some(s) if matches!(s, "ja" | "vi" | "en") => lang = s.to_owned(),
            _ => p.push(Problem::new("S03", "lang", format!("lang is {}.", pyjson::repr(v)), "use \"vi\", \"en\" or \"ja\".")),
        }
    }
    let mut order = "auto".to_owned();
    if let Some(v) = obj.get("order") {
        match v.as_str() {
            Some(s) if s == "auto" || s == "input" => order = s.to_owned(),
            _ => p.push(Problem::new(
                "S03",
                "order",
                format!("order is {}.", pyjson::repr(v)),
                "use \"auto\" (fewer crossings) or \"input\" (keep the order of \"nodes\" in each layer).",
            )),
        }
    }
    for key in ["title", "note"] {
        if obj.contains_key(key) && !is_text(obj.get(key)) {
            p.push(Problem::new("S03", key, format!("{key} must be text."), "write it as a JSON string."));
        }
    }
    let title_s = obj.get("title").and_then(Value::as_str);
    let note_s = obj.get("note").and_then(Value::as_str);
    if let Some(s) = title_s.filter(|s| chars(s) > 80) {
        p.push(Problem::new(
            "S06",
            "title",
            format!("title is {} characters (max 80).", chars(s)),
            "keep the message of the diagram in one short line.",
        ));
    }
    if let Some(s) = note_s.filter(|s| chars(s) > NOTE_MAX_CHARS) {
        p.push(Problem::new(
            "S06",
            "note",
            format!("note is {} characters (max {NOTE_MAX_CHARS}).", chars(s)),
            "shorten it; detail belongs in the text around the diagram.",
        ));
    }
    let groups_v = obj.get("groups");
    let mut groups_ok = true;
    let mut groups: Vec<Value> = Vec::new();
    match groups_v {
        None => {}
        Some(v) if pyjson::truthy(v) && kind != "block" => {
            p.push(Problem::new("S03", "groups", "groups are only for type \"block\".", "remove \"groups\" or use type \"block\"."));
        }
        Some(Value::Array(a)) => groups = a.clone(),
        Some(_) => groups_ok = false,
    }
    let nodes_v = obj.get("nodes").and_then(Value::as_array).filter(|a| !a.is_empty());
    let Some(nodes) = nodes_v else {
        p.push(Problem::new("S03", "nodes", "\"nodes\" must be a non-empty list.", format!("start from --example {kind}.")));
        return (None, p);
    };
    let edges_v: Option<&Vec<Value>> = match obj.get("edges") {
        None => Some(&EMPTY),
        Some(v) => v.as_array(),
    };
    let (true, Some(edges)) = (groups_ok, edges_v) else {
        p.push(Problem::new("S03", "edges", "\"edges\" and \"groups\" must be lists.", format!("start from --example {kind}.")));
        return (None, p);
    };
    let (max_nodes, max_edges) = limits(kind);
    if nodes.len() > max_nodes {
        p.push(Problem::new(
            "S04",
            "nodes",
            format!("{} nodes (max {max_nodes}).", nodes.len()),
            "split into two diagrams (overview + detail), or merge steps into one node with \"items\" and tell the user.",
        ));
    }
    if edges.len() > max_edges {
        p.push(Problem::new(
            "S04",
            "edges",
            format!("{} edges (max {max_edges}).", edges.len()),
            "split the diagram, or drop edges the reader does not need.",
        ));
    }
    // groups
    let mut gids: Vec<Value> = Vec::new();
    let mut model_groups: Vec<Group> = Vec::new();
    for (k, g) in groups.iter().enumerate() {
        let whr = format!("groups[{k}]");
        let Some(g) = g.as_object() else {
            p.push(Problem::new("S03", whr, "a group must be an object.", "write {\"id\": \"...\", \"label\": \"...\"}."));
            continue;
        };
        check_keys(g, &GROUP_KEYS, &whr, &mut p);
        let gid = g.get("id");
        let gid_s = gid.and_then(Value::as_str);
        if !gid_s.is_some_and(|s| id_ok(s) && !reserved(s)) {
            p.push(Problem::new(
                "S05",
                &whr,
                format!("group id {} is not usable.", repr_opt(gid)),
                "use letters, digits and _ (start with a letter, max 32), not a Mermaid word like \"end\".",
            ));
        } else if gid.is_some_and(|v| gids.contains(v)) {
            p.push(Problem::new(
                "S05",
                &whr,
                format!("group id \"{}\" is used twice.", gid_s.unwrap_or("")),
                "give every group its own id.",
            ));
        }
        gids.push(gid.cloned().unwrap_or(Value::Null));
        let label = g.get("label");
        let label_s = label.and_then(Value::as_str);
        let label_bad = match (label, label_s) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(_), Some(s)) => chars(s) > LABEL_MAX_CHARS,
        };
        if label_bad {
            p.push(Problem::new(
                "S06",
                &whr,
                format!("group label must be text of at most {LABEL_MAX_CHARS} characters."),
                "shorten the group label.",
            ));
        }
        model_groups.push(Group {
            id: gid_s.unwrap_or("").to_owned(),
            label: label_s.map_or_else(|| gid_s.unwrap_or("").to_owned(), str::to_owned),
        });
    }
    // nodes
    let is_er = kind == "er";
    let mut model_nodes: Vec<Node> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for (k, n) in nodes.iter().enumerate() {
        let whr = format!("nodes[{k}]");
        let Some(n) = n.as_object() else {
            p.push(Problem::new("S03", whr, "a node must be an object.", "write {\"id\": \"...\", \"label\": \"...\"}."));
            continue;
        };
        if is_er {
            er::check_keys_er(n, &er::NODE_KEYS_ER, &whr, &mut p);
        } else {
            check_keys(n, &NODE_KEYS, &whr, &mut p);
        }
        let nid_v = n.get("id");
        // a table may be called "class" or "note": the ER writer renames the few words Mermaid cannot read
        let Some(nid) = nid_v.and_then(Value::as_str).filter(|s| id_ok(s) && (is_er || !reserved(s))) else {
            p.push(Problem::new(
                "S05",
                &whr,
                format!("node id {} is not usable.", repr_opt(nid_v)),
                if is_er {
                    "use letters, digits and _ (start with a letter, max 32); put any other table name into \"label\"."
                } else {
                    "use letters, digits and _ (start with a letter, max 32), not a Mermaid word like \"end\" (write \"done\")."
                },
            ));
            continue;
        };
        if ids.iter().any(|i| i == nid) {
            p.push(Problem::new("S05", &whr, format!("node id \"{nid}\" is used twice."), "give every node its own id."));
            continue;
        }
        ids.push(nid.to_owned());
        let whr = format!("node \"{nid}\"");
        let mut shape = t.default.to_owned();
        if let Some(v) = n.get("shape") {
            match v.as_str().filter(|s| t.shapes.contains(s)) {
                Some(s) => shape = s.to_owned(),
                None => p.push(Problem::new(
                    "S07",
                    &whr,
                    format!("shape \"{}\" is not a {kind} shape.", py_str(v)),
                    format!("{}use one of: {}.", suggest(&py_str(v), t.shapes), t.shapes.join(", ")),
                )),
            }
        }
        let mut tone: Option<String> = None;
        if let Some(v) = n.get("tone") {
            match v.as_str().filter(|s| tone_names().contains(s)) {
                None => p.push(Problem::new(
                    "S03",
                    &whr,
                    format!("tone is {}.", pyjson::repr(v)),
                    format!("{}use one of: {}.", suggest(&py_str(v), &tone_names()), tone_names().join(", ")),
                )),
                Some(s) if NO_TONE_SHAPES.contains(&shape.as_str()) => {
                    let _ = s;
                    p.push(Problem::new(
                        "S07",
                        &whr,
                        format!("a \"{shape}\" node has no text, so no tone."),
                        "remove \"tone\".",
                    ));
                }
                Some(s) => tone = Some(s.to_owned()),
            }
        }
        let mut label = String::new();
        match n.get("label") {
            None => {}
            Some(Value::String(s)) => label = s.clone(),
            Some(_) => p.push(Problem::new("S03", &whr, "label must be text.", "write it as a JSON string.")),
        }
        let mut items: Vec<String> = Vec::new();
        match n.get("items") {
            None => {}
            Some(_) if is_er => {}
            Some(Value::Array(a)) if a.iter().all(Value::is_string) => {
                items = a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect();
            }
            Some(_) => p.push(Problem::new(
                "S03",
                &whr,
                "\"items\" must be a list of texts.",
                "write [\"first point\", \"second point\"].",
            )),
        }
        if POINT_SHAPES.contains(&shape.as_str()) {
            if !items.is_empty() || (!label.is_empty() && shape != "choice") {
                p.push(Problem::new(
                    "S07",
                    &whr,
                    format!("a \"{shape}\" node has no text."),
                    format!("remove label and items, or use shape \"{}\".", t.default),
                ));
            }
            label.clear();
            items.clear();
        } else if is_er && !n.contains_key("label") {
            label = nid.to_owned();
        } else if text::strip(&label).is_empty() {
            p.push(Problem::new("S06", &whr, "label is empty.", "give every node a short label (2-5 words)."));
        }
        if shape == "decision" && !items.is_empty() {
            p.push(Problem::new(
                "S07",
                &whr,
                "a decision holds one short question, no items.",
                "put the detail in the step before it, or in the edge labels.",
            ));
            items.clear();
        }
        let mut role = None;
        match n.get("role") {
            None => {}
            Some(_) if kind != "flow" => {
                p.push(Problem::new("S03", &whr, "\"role\" is only for type \"flow\".", "put it into the label or into \"items\"."));
            }
            Some(Value::String(s)) if chars(s) <= LABEL_MAX_CHARS => role = Some(alt::one_line(s)).filter(|s| !s.is_empty()),
            Some(_) => p.push(Problem::new(
                "S06",
                &whr,
                format!("role must be text of at most {LABEL_MAX_CHARS} characters."),
                "write who does the step, 1-3 words.",
            )),
        }
        let fields = if is_er { er::read_fields(n.get("fields"), &whr, &mut p) } else { Vec::new() };
        let lines = if label.is_empty() { Vec::new() } else { wrap(&label, FONT, if is_er { er::WRAP_ENTITY } else { WRAP_PX }) };
        if chars(&label) > LABEL_MAX_CHARS || lines.len() > LABEL_MAX_LINES {
            p.push(Problem::new(
                "S06",
                &whr,
                format!(
                    "label is {} characters / {} lines (max {LABEL_MAX_CHARS} / {LABEL_MAX_LINES}).",
                    chars(&label),
                    lines.len()
                ),
                if is_er {
                    "keep the table name in the label; the rest goes into the \"note\" of the diagram or of a field."
                } else {
                    "keep a short label and move the rest into \"items\": [\"...\", \"...\"] (a list in the node)."
                },
            ));
        }
        if items.len() > ITEMS_MAX {
            p.push(Problem::new(
                "S06",
                &whr,
                format!("{} items (max {ITEMS_MAX}).", items.len()),
                "keep the main points; split the node into two steps if needed.",
            ));
        }
        for i in &items {
            if chars(i) > ITEM_MAX_CHARS {
                p.push(Problem::new(
                    "S06",
                    &whr,
                    format!("an item is {} characters (max {ITEM_MAX_CHARS}).", chars(i)),
                    "shorten it to one line, or split it into two items.",
                ));
            }
        }
        let group_v = n.get("group");
        let group_ok = group_v.is_some_and(|g| gids.contains(g));
        if kind == "block" && !gids.is_empty() && !group_ok {
            p.push(Problem::new(
                "S05",
                &whr,
                format!("group {} is not in \"groups\".", repr_opt(group_v)),
                format!(
                    "set \"group\" to one of: {} (with groups, every node needs one).",
                    gids.iter().map(py_str).collect::<Vec<_>>().join(", ")
                ),
            ));
        } else if group_v.is_some_and(|g| !g.is_null()) && kind != "block" {
            p.push(Problem::new("S03", &whr, "\"group\" is only for type \"block\".", "remove it."));
        }
        model_nodes.push(Node {
            id: nid.to_owned(),
            label,
            lines,
            items,
            role,
            shape,
            group: if gids.is_empty() { None } else { group_v.and_then(Value::as_str).map(str::to_owned) },
            tone,
            fields,
            w: 0.0,
            h: 0.0,
        });
    }
    // edges
    let mut model_edges: Vec<Edge> = Vec::new();
    let mut outs: Vec<(String, Vec<String>)> = Vec::new();
    for (k, e) in edges.iter().enumerate() {
        let whr = format!("edges[{k}]");
        let Some(e) = e.as_object() else {
            p.push(Problem::new("S03", whr, "an edge must be an object.", "write {\"from\": \"a\", \"to\": \"b\"}."));
            continue;
        };
        let mut card = None;
        if is_er {
            er::check_keys_er(e, &er::EDGE_KEYS_ER, &whr, &mut p);
            card = er::read_card(e.get("card"), &whr, &mut p);
        } else {
            check_keys(e, &EDGE_KEYS, &whr, &mut p);
        }
        let src = e.get("from");
        let dst = e.get("to").or(src);
        let ekind_default = Value::from(if kind == "sequence" { "call" } else { "edge" });
        let ekind = e.get("kind").unwrap_or(&ekind_default);
        let ekind_is = |s: &str| ekind.as_str() == Some(s);
        if kind == "sequence" && !(ekind_is("call") || ekind_is("reply") || ekind_is("note")) {
            p.push(Problem::new(
                "S07",
                &whr,
                format!("kind \"{}\" is not a sequence kind.", py_str(ekind)),
                "use \"call\", \"reply\" or \"note\".",
            ));
        }
        if kind != "sequence" && !is_er && e.contains_key("kind") {
            p.push(Problem::new("S03", &whr, "\"kind\" is only for type \"sequence\".", "remove it; use \"style\": \"dashed\"."));
        }
        let known = |v: Option<&Value>| v.and_then(Value::as_str).filter(|s| ids.iter().any(|i| i == s)).map(str::to_owned);
        let (Some(src_id), Some(dst_id)) = (known(src), known(dst)) else {
            let bad = [src, dst].into_iter().find(|x| known(*x).is_none()).flatten();
            let bad_s = bad.map_or_else(|| "None".to_owned(), py_str);
            p.push(Problem::new(
                "S05",
                &whr,
                format!("unknown node {}.", repr_opt(bad)),
                format!("{}edges use node ids: {}.", suggest(&bad_s, &ids.iter().map(String::as_str).collect::<Vec<_>>()), ids.join(", ")),
            ));
            continue;
        };
        let mut label = String::new();
        match e.get("label") {
            None => {}
            Some(Value::String(s)) => label = s.clone(),
            Some(_) => p.push(Problem::new("S03", &whr, "label must be text.", "write it as a JSON string.")),
        }
        let limit = if ekind_is("note") { NOTE_MAX_CHARS } else { LABEL_MAX_CHARS };
        if chars(&label) > limit {
            p.push(Problem::new(
                "S06",
                &whr,
                format!("edge label is {} characters (max {limit}).", chars(&label)),
                if is_er { "keep one verb (1-4 words) on the relation." } else { "keep 1-4 words on the edge; put detail into the target node's \"items\"." },
            ));
        }
        if ekind_is("note") && text::strip(&label).is_empty() {
            p.push(Problem::new("S06", &whr, "a note needs a label.", "write the note text in \"label\"."));
        }
        let mut estyle = if ekind_is("reply") { "dashed" } else { "solid" }.to_owned();
        if let Some(v) = e.get("style") {
            match v.as_str().filter(|s| *s == "solid" || *s == "dashed") {
                Some(s) => estyle = s.to_owned(),
                None => {
                    p.push(Problem::new("S07", &whr, format!("style \"{}\".", py_str(v)), "use \"solid\" or \"dashed\"."));
                    estyle = "solid".to_owned();
                }
            }
        }
        if src_id == dst_id && !matches!(kind, "sequence" | "state" | "er") {
            p.push(Problem::new(
                "S07",
                &whr,
                format!("edge from \"{src_id}\" to itself."),
                "a loop on one node is for state diagrams; in a flow add the step that repeats.",
            ));
            continue;
        }
        let width = if ekind_is("note") { WRAP_PX + 30.0 } else { WRAP_PX };
        let lines = if label.is_empty() { Vec::new() } else { wrap(&label, FONT_EDGE, width) };
        if !ekind_is("note") && lines.len() > LABEL_MAX_LINES {
            p.push(Problem::new("S06", &whr, format!("edge label wraps to {} lines (max 2).", lines.len()), "keep 1-4 words on the edge."));
        }
        let idx = |id: &str| ids.iter().position(|i| i == id).unwrap_or(0);
        model_edges.push(Edge {
            from: idx(&src_id),
            to: idx(&dst_id),
            label,
            lines,
            style: estyle,
            kind: py_str(ekind),
            card,
            route: Route::Down,
            side: 0,
            points: Vec::new(),
            label_box: None,
            note_box: None,
        });
        match outs.iter_mut().find(|o| o.0 == src_id) {
            Some(o) => o.1.push(dst_id),
            None => outs.push((src_id, vec![dst_id])),
        }
    }
    let shape_of = |id: &str| model_nodes.iter().find(|n| n.id == id).map(|n| n.shape.as_str());
    for (nid, targets) in &outs {
        if shape_of(nid) == Some("decision") && targets.len() > 3 {
            p.push(Problem::new(
                "S07",
                format!("node \"{nid}\""),
                format!("a decision has {} outgoing edges (max 3).", targets.len()),
                "split the question into two decisions.",
            ));
        }
        if shape_of(nid) == Some("final") {
            p.push(Problem::new("S07", format!("node \"{nid}\""), "an edge leaves a final state.", "reverse the edge or remove it."));
        }
    }
    for e in &model_edges {
        if model_nodes.get(e.to).map(|n| n.shape.as_str()) == Some("initial") {
            p.push(Problem::new(
                "S07",
                format!("edge {}->{}", e.src_id(&model_nodes), e.dst_id(&model_nodes)),
                "an edge enters the initial state.",
                "point it to the first real state instead.",
            ));
        }
    }
    let fill = obj.get("role_fill");
    if let Some(v) = fill.filter(|v| !v.is_boolean() || kind != "flow") {
        p.push(Problem::new("S03", "role_fill", format!("role_fill is {}.", pyjson::repr(v)), "use true or false, for type \"flow\" only."));
    }
    if !p.is_empty() {
        return (None, p);
    }
    if fill.and_then(Value::as_bool).unwrap_or(true) {
        fill_roles(&mut model_nodes);
    }
    let m = Model {
        ty: kind.to_owned(),
        title: title_s.unwrap_or("").to_owned(),
        note: note_s.unwrap_or("").to_owned(),
        direction,
        lang,
        order,
        nodes: model_nodes,
        edges: model_edges,
        groups: model_groups,
        crossings: 0,
        layers: Vec::new(),
        rank: Vec::new(),
        geo: Vec::new(),
        main_c: Vec::new(),
        lay_size: Vec::new(),
        gap_after: Vec::new(),
        w: 0,
        h: 0,
        seq_bottom: 0.0,
        compact: false,
        turned: None,
    };
    (Some(m), p)
}

static EMPTY: Vec<Value> = Vec::new();

/// One quiet fill per role, in the order they appear. Not when the spec sets its own tones, when there is one role
/// only, or when there are more roles than colours: the role stands in the box anyway.
fn fill_roles(nodes: &mut [Node]) {
    let mut roles: Vec<String> = Vec::new();
    for r in nodes.iter().filter_map(|n| n.role.clone()) {
        if !roles.contains(&r) {
            roles.push(r);
        }
    }
    if roles.len() < 2 || roles.len() > TONES.len() || nodes.iter().any(|n| n.tone.is_some()) {
        return;
    }
    for n in nodes {
        let k = n.role.as_ref().and_then(|r| roles.iter().position(|x| x == r));
        n.tone = Some(k.and_then(|k| TONES.get(k)).map_or(PLAIN, |t| t.0).to_owned());
    }
}

impl Edge {
    fn src_id<'a>(&self, nodes: &'a [Node]) -> &'a str {
        nodes.get(self.from).map_or("", |n| n.id.as_str())
    }
    fn dst_id<'a>(&self, nodes: &'a [Node]) -> &'a str {
        nodes.get(self.to).map_or("", |n| n.id.as_str())
    }
}

// ---------------------------------------------------------------------------------------------- node size

/// Height of the text of a node.
fn body_height(n: &Node, lh: f64) -> f64 {
    n.lines.len() as f64 * FONT * lh
        + if n.role.is_some() { spine::FONT_ROLE * lh } else { 0.0 }
        + if n.items.is_empty() { 0.0 } else { 8.0 + n.items.len() as f64 * FONT_ITEM * lh }
}

fn size_node(n: &mut Node) {
    match n.shape.as_str() {
        "initial" => {
            n.w = 22.0;
            n.h = 22.0;
            return;
        }
        "final" => {
            n.w = 26.0;
            n.h = 26.0;
            return;
        }
        "choice" => {
            n.w = 32.0;
            n.h = 32.0;
            return;
        }
        "entity" => return er::size_entity(n),
        _ => {}
    }
    let label_w = n.lines.iter().map(|l| text_w(l, FONT)).fold(0.0, f64::max);
    let item_lines: Vec<String> = n.items.iter().map(|i| format!("\u{2022} {i}")).collect();
    let items_w = item_lines.iter().map(|l| text_w(l, FONT_ITEM)).fold(0.0, f64::max);
    let role_w = n.role.as_ref().map_or(0.0, |r| text_w(r, spine::FONT_ROLE));
    let cw = label_w.max(items_w).max(role_w);
    let ch = body_height(n, LH);
    let (mut w, mut h) = (MIN_W.max(cw + 2.0 * PAD_X), MIN_H.max(ch + 2.0 * PAD_Y));
    match n.shape.as_str() {
        "decision" => w += 2.0 * spine::TIP,
        "start" | "end" => w += h * 0.5,
        "io" => w += 28.0,
        "store" => h += 16.0,
        _ => {}
    }
    n.w = num::round0(w);
    n.h = num::round0(h);
}

// ---------------------------------------------------------------------------------------------- build

fn other_way(m: &Model) -> &'static str {
    if m.direction == "TB" { "LR" } else { "TB" }
}

/// Place and route the sized nodes of `m`: `(drawing, problems, warnings)`.
fn lay_out(mut m: Model) -> (Model, Vec<Problem>, Vec<Problem>) {
    let draw = |mut m: Model, turn: u32| {
        layout::layered(&mut m, turn);
        layout::place_labels(&mut m);
        layout::frame(&mut m);
        let (problems, warnings) = layout::check_layout(&m);
        (m, problems, warnings)
    };
    if m.ty == "sequence" {
        layout::sequence_layout(&mut m);
        m.groups.clear();
        layout::frame(&mut m);
        let (problems, warnings) = layout::check_layout(&m);
        (m, problems, warnings)
    } else {
        let first = draw(m.clone(), 0);
        let around = |mut m: Model| {
            if m.ty != "flow" || m.direction != "TB" || m.order != "auto" || !spine::spine(&mut m) {
                return None;
            }
            layout::place_labels(&mut m);
            layout::frame(&mut m);
            let (problems, warnings) = layout::check_layout(&m);
            Some((m, problems, warnings)).filter(|d| d.1.is_empty())
        };
        let main = around(m.clone());
        // another order inside the layers often solves it; the spec may ask for its own order
        let other = if first.1.is_empty() || m.order == "input" {
            None
        } else {
            (1..=TRIES).map(|turn| draw(m.clone(), turn)).filter(|d| d.1.is_empty()).min_by_key(|d| d.0.crossings)
        };
        let layered = other.unwrap_or(first);
        // a straight main line is worth one crossing more
        match main {
            Some(d) if !layered.1.is_empty() || d.0.crossings <= layered.0.crossings + 1 => d,
            _ => layered,
        }
    }
}

/// `(model or None, problems, warnings)`.
fn build(spec: &Value) -> (Option<Model>, Vec<Problem>, Vec<Problem>) {
    let (m, problems) = validate(spec);
    let Some(mut m) = m else { return (None, problems, Vec::new()) };
    for n in &mut m.nodes {
        size_node(n);
    }
    let sized = m.clone();
    let (mut m, problems, mut warnings) = lay_out(m);
    if print_pt(&m, PAGE.0, PAGE.1) < MIN_PT && m.ty != "sequence" {
        // advise the other direction only when it was tried and helps
        let (o, bad, _) = lay_out(Model { direction: other_way(&m).to_owned(), ..sized });
        let pt = print_pt(&o, PAGE.0, PAGE.1);
        m.turned = Some(pt).filter(|pt| bad.is_empty() && *pt >= print_pt(&m, PAGE.0, PAGE.1) + 0.5);
    }
    if m.w > 1800 || m.h > 2400 {
        let turn = if m.turned.is_some() { format!("set \"direction\": \"{}\", or ", other_way(&m)) } else { String::new() };
        warnings.push(Problem::new(
            "W02",
            "size",
            format!("the drawing is {} x {} px; it will be small on a page.", m.w, m.h),
            format!("{turn}split the diagram."),
        ));
    }
    if m.ty == "state" && m.edges.iter().any(|e| e.style == "dashed") {
        warnings.push(Problem::new(
            "W03",
            "mermaid",
            "Mermaid state diagrams have no dashed edge; .md / .mmd draw it solid.",
            "none needed for .svg / .drawio.",
        ));
    }
    if let Some((id, name, mm)) = (m.ty == "er").then(|| er::first_renamed(&m)).flatten() {
        warnings.push(Problem::new(
            "W04",
            "mermaid",
            format!(
                "Mermaid field names are plain letters, digits and _; .md / .mmd write field \"{name}\" of \"{id}\" as {mm}, with the real name in its comment."
            ),
            "none needed for .svg / .drawio.",
        ));
    }
    (Some(m), problems, warnings)
}

// ---------------------------------------------------------------------------------------------- command line

const USAGE: &str = "usage: q design diagram [-h] [--out OUT] [--dry-run] [--force] [--json]\n                        [--mermaid-shapes]\n                        [--example {block,er,flow,sequence,state}]\n                        [spec]";

fn arg_error(msg: &str) -> QErr {
    QErr::usage(format!("{USAGE}\nq design diagram: error: {msg}"))
}

const SPEC: Spec = Spec::new(
    "q design diagram",
    &[
        Opt::append("out"),
        Opt::flag("dry-run"),
        Opt::flag("force"),
        Opt::flag("json"),
        Opt::flag("mermaid-shapes"),
        Opt::value("example").choices(&["block", "er", "flow", "sequence", "state"]),
    ],
    &[Pos::optional("spec")],
)
.on_error(arg_error);

const EXAMPLE_FLOW: &str = r#"{"type": "flow", "title": "Order check", "direction": "TB", "lang": "en",
 "nodes": [
  {"id": "start", "label": "Order received", "shape": "start"},
  {"id": "check", "label": "Check the order", "items": ["customer exists", "items in stock"]},
  {"id": "ok", "label": "All valid?", "shape": "decision"},
  {"id": "fix", "label": "Ask for a correction"},
  {"id": "save", "label": "Save the order", "shape": "store"},
  {"id": "done", "label": "Done", "shape": "end"}],
 "edges": [
  {"from": "start", "to": "check"}, {"from": "check", "to": "ok"},
  {"from": "ok", "to": "save", "label": "yes"}, {"from": "ok", "to": "fix", "label": "no"},
  {"from": "fix", "to": "check", "label": "resend", "style": "dashed"}, {"from": "save", "to": "done"}]}"#;

const EXAMPLE_BLOCK: &str = r#"{"type": "block", "title": "SampleApp parts", "direction": "LR", "lang": "en",
 "groups": [{"id": "client", "label": "Client"}, {"id": "server", "label": "Server"}, {"id": "data", "label": "Data"}],
 "nodes": [
  {"id": "ui", "label": "Web UI", "group": "client"},
  {"id": "api", "label": "API", "group": "server", "items": ["login", "orders"]},
  {"id": "job", "label": "Nightly job", "group": "server"},
  {"id": "db", "label": "Database", "shape": "store", "group": "data"}],
 "edges": [
  {"from": "ui", "to": "api", "label": "HTTPS"}, {"from": "api", "to": "db"},
  {"from": "job", "to": "db", "style": "dashed"}]}"#;

const EXAMPLE_SEQUENCE: &str = r#"{"type": "sequence", "title": "Login", "lang": "en",
 "nodes": [{"id": "user", "label": "User"}, {"id": "app", "label": "SampleApp"},
           {"id": "auth", "label": "Auth service", "shape": "external"}],
 "edges": [
  {"from": "user", "to": "app", "label": "open login page"},
  {"from": "app", "to": "auth", "label": "check password"},
  {"from": "auth", "to": "app", "label": "token", "kind": "reply"},
  {"from": "app", "to": "app", "label": "store session"},
  {"from": "app", "to": "user", "label": "home page", "kind": "reply"},
  {"from": "user", "to": "app", "label": "session lasts 30 minutes", "kind": "note"}]}"#;

const EXAMPLE_STATE: &str = r#"{"type": "state", "title": "Ticket states", "direction": "TB", "lang": "en",
 "nodes": [
  {"id": "init", "shape": "initial"}, {"id": "open", "label": "Open"},
  {"id": "doing", "label": "In progress", "items": ["owner set"]},
  {"id": "review", "label": "Review"}, {"id": "closed", "label": "Closed"},
  {"id": "fin", "shape": "final"}],
 "edges": [
  {"from": "init", "to": "open"}, {"from": "open", "to": "doing", "label": "start"},
  {"from": "doing", "to": "review", "label": "submit"},
  {"from": "review", "to": "doing", "label": "changes asked"},
  {"from": "review", "to": "closed", "label": "approve"}, {"from": "closed", "to": "fin"}]}"#;

const EXAMPLE_ER: &str = r#"{"type": "er", "title": "Order tables", "direction": "LR", "lang": "en",
 "nodes": [
  {"id": "customer", "label": "customer", "fields": [
   {"name": "id", "type": "bigint", "key": "PK"}, {"name": "email", "type": "varchar(255)", "key": "UK"},
   {"name": "name", "type": "varchar(100)"}]},
  {"id": "orders", "label": "orders", "fields": [
   {"name": "id", "type": "bigint", "key": "PK"}, {"name": "customer_id", "type": "bigint", "key": "FK"},
   {"name": "ordered_at", "type": "timestamp"}, {"name": "status", "type": "varchar(20)", "note": "new, paid, sent"}]},
  {"id": "order_item", "label": "order_item", "fields": [
   {"name": "order_id", "type": "bigint", "key": "PK, FK"}, {"name": "product_id", "type": "bigint", "key": "PK, FK"},
   {"name": "quantity", "type": "int"}]},
  {"id": "product", "label": "product", "fields": [
   {"name": "id", "type": "bigint", "key": "PK"}, {"name": "price", "type": "decimal(10,2)"}]}],
 "edges": [
  {"from": "customer", "to": "orders", "card": "1:N", "label": "places", "style": "dashed"},
  {"from": "orders", "to": "order_item", "card": "1:1..N", "label": "contains"},
  {"from": "product", "to": "order_item", "card": "1:N", "label": "is ordered in"}]}"#;

fn example(kind: &str) -> Option<Value> {
    let src = match kind {
        "flow" => EXAMPLE_FLOW,
        "block" => EXAMPLE_BLOCK,
        "sequence" => EXAMPLE_SEQUENCE,
        "state" => EXAMPLE_STATE,
        "er" => EXAMPLE_ER,
        _ => return None,
    };
    pyjson::loads(src).ok()
}

/// `os.path.splitext(path)[1].lower()`.
fn ext_lower(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let lead = name.chars().take_while(|c| *c == '.').count();
    let rest: String = name.chars().skip(lead).collect();
    match rest.rfind('.') {
        Some(i) => rest.get(i..).unwrap_or("").to_lowercase(),
        None => String::new(),
    }
}

fn summary(m: Option<&Model>, spec_path: &str, problems: &[Problem], warnings: &[Problem], written: &[String], dry: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut head = match m {
        Some(m) => format!(
            "{} {}: {} nodes, {} edges, {} crossing(s), {} x {} px",
            if problems.is_empty() { "OK" } else { "FAIL" },
            m.ty,
            m.nodes.len(),
            m.edges.len(),
            m.crossings,
            m.w,
            m.h
        ),
        None => format!("FAIL spec {spec_path}"),
    };
    if !problems.is_empty() {
        head.push_str(&format!(" - {} problem(s), nothing written", problems.len()));
    }
    lines.push(head);
    for p in problems.iter().take(PROBLEM_LINES) {
        lines.push(p.line());
    }
    if problems.len() > PROBLEM_LINES {
        lines.push(format!(
            "... {} more problem(s): q design diagram \"{spec_path}\" --dry-run --json",
            problems.len() - PROBLEM_LINES
        ));
    }
    for w in warnings.iter().take(5) {
        lines.push(w.line());
    }
    lines.extend(m.filter(|_| problems.is_empty()).map(print_line));
    for path in written {
        lines.push(format!("{}{path}", if dry { "would write " } else { "wrote " }));
    }
    if problems.is_empty() && m.is_some() {
        if written.iter().any(|p| p.ends_with(".md") || p.ends_with(".mmd")) {
            lines.push("note: Mermaid is laid out by the Markdown viewer; the layout check covers .svg / .drawio only.".to_owned());
        }
        let state = match m.map_or(0, |m| layout::covered(m).len()) {
            0 => "layout has no overlap".to_owned(),
            n => format!("no box or label overlaps another one, but a line runs behind a label in {n} place(s), see W05"),
        };
        lines.push(format!("check: {state} (text width is estimated; look at it once before handing it over: q design shot)."));
    }
    lines.truncate(SUMMARY_MAX_LINES);
    lines.join("\n")
}

/// Text area of an A4 page in mm, and the smallest print a reader takes on paper.
const PAGE: (f64, f64) = (170.0, 247.0);
const MIN_PT: f64 = 7.0;

/// Size in pt of the smallest text of the SVG on a page of `w` x `h` mm; a small drawing is not blown up.
fn print_pt(m: &Model, w: f64, h: f64) -> f64 {
    let svg = render::render_svg(m);
    let least = svg.split("font-size=\"").skip(1).filter_map(|t| t.split('"').next()?.parse::<f64>().ok()).fold(f64::MAX, f64::min);
    let mm = (w / m.w.max(1) as f64).min(h / m.h.max(1) as f64).min(25.4 / 96.0);
    if least == f64::MAX { 0.0 } else { (least * mm * 72.0 / 25.4 * 10.0).floor() / 10.0 }
}

/// How large the text is in print.
fn print_line(m: &Model) -> String {
    let (up, across) = (print_pt(m, PAGE.0, PAGE.1), print_pt(m, PAGE.1, PAGE.0));
    let said = format!("on A4 portrait ({} x {} mm) the smallest label is {up:.1} pt", PAGE.0, PAGE.1);
    if up >= MIN_PT || up == 0.0 {
        return format!("print: {said}.");
    }
    let turn = m.turned.map(|pt| format!("\"direction\": \"{}\" ({pt:.1} pt)", other_way(m)));
    if across >= MIN_PT {
        let turn = turn.map_or_else(String::new, |t| format!(", or set {t}"));
        return format!("CHECK print: {said} (aim: {MIN_PT:.0} or more), on A4 landscape {across:.1} pt. Fix: print it on a landscape page{turn}.");
    }
    let (limit, less) = if m.w as f64 / PAGE.0 > m.h as f64 / PAGE.1 { ("width", narrower(m)) } else { ("height", lower(m)) };
    let ways: Vec<String> = turn.into_iter().chain(less.into_iter().map(str::to_owned)).collect();
    let first = if ways.is_empty() { String::new() } else { format!(": {}; if that is not enough", ways.join(", ")) };
    let part = if m.ty == "er" { "each part (about 4 tables)" } else { "each part" };
    format!("CHECK print: {said} (aim: {MIN_PT:.0} or more). Fix: the {limit} is the limit{first}, keep this file as the complete drawing and add a detail diagram for {part}.")
}

/// What makes this drawing narrower.
fn narrower(m: &Model) -> Vec<&'static str> {
    match m.ty.as_str() {
        "sequence" => vec!["shorter messages and names"],
        "er" => vec!["only the key columns in \"fields\", short types and notes"],
        _ => vec!["shorter labels"],
    }
}

/// What makes this drawing lower: only what it has.
fn lower(m: &Model) -> Vec<&'static str> {
    let has = |f: fn(&Node) -> bool| m.nodes.iter().any(f);
    let ways = [
        (has(|n| !n.fields.is_empty()), "only the key columns in \"fields\""),
        (has(|n| !n.items.is_empty()), "fewer \"items\""),
        (has(|n| n.lines.len() > 1), "labels of one line"),
        (has(|n| n.role.is_some()), "no \"role\" (say in the text who does what)"),
    ];
    ways.into_iter().filter(|w| w.0).map(|w| w.1).collect()
}

fn as_json(m: Option<&Model>, problems: &[Problem], warnings: &[Problem], written: &[String], dry: bool) -> String {
    let strs = |v: &[String]| Value::Array(v.iter().map(|s| Value::from(s.as_str())).collect());
    let none: Vec<String> = Vec::new();
    let mut probs: Vec<Value> = problems.iter().map(Problem::as_value).collect();
    let mut data = Map::new();
    data.insert("ok".into(), Value::Bool(problems.is_empty()));
    data.insert("dry_run".into(), Value::Bool(dry));
    data.insert("written".into(), strs(if dry || !problems.is_empty() { &none } else { written }));
    data.insert("would_write".into(), strs(if dry && problems.is_empty() { written } else { &none }));
    data.insert("problems".into(), Value::Array(probs.clone()));
    data.insert("warnings".into(), Value::Array(warnings.iter().map(Problem::as_value).collect()));
    if let Some(m) = m {
        data.insert("type".into(), Value::from(m.ty.as_str()));
        data.insert("nodes".into(), Value::from(m.nodes.len()));
        data.insert("edges".into(), Value::from(m.edges.len()));
        data.insert("crossings".into(), Value::from(m.crossings));
        data.insert("a4_portrait_pt".into(), Value::from(print_pt(m, PAGE.0, PAGE.1)));
        data.insert("size_px".into(), Value::Array(vec![Value::from(m.w), Value::from(m.h)]));
    }
    let dump = |d: &Map<String, Value>| pyjson::dumps(&Value::Object(d.clone()), Opts::utf8().indent(1));
    let mut txt = dump(&data);
    while text::len(&txt) > JSON_MAX_CHARS && !probs.is_empty() {
        probs.truncate(probs.len() / 2);
        data.insert("problems".into(), Value::Array(probs.clone()));
        data.insert("truncated".into(), Value::Bool(true));
        txt = dump(&data);
    }
    txt
}

fn io_message(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_owned(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        _ => e.to_string(),
    }
}

/// `q design diagram …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    if let Some(kind) = a.value("example") {
        if let Some(v) = example(kind) {
            out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
        }
        return Ok(0);
    }
    let Some(spec_path) = a.pos("spec") else {
        out::err_line(USAGE);
        out::err_line("q design diagram: give a spec file, or --example flow|block|sequence|state|er to start one");
        return Ok(2);
    };
    let outs = a.values("out");
    let (dry_run, force, json) = (a.flag("dry-run"), a.flag("force"), a.flag("json"));
    let typed = a.flag("mermaid-shapes");
    for path in outs {
        if !matches!(ext_lower(path).as_str(), ".svg" | ".drawio" | ".md" | ".mmd") {
            out::err_line(&format!("q design diagram: --out {path}: the name must end in .svg, .drawio, .md or .mmd"));
            return Ok(2);
        }
        if Path::new(path).exists() && !force && !dry_run {
            out::err_line(&format!("q design diagram: {path} exists; use another name, or --force to replace it"));
            return Ok(2);
        }
    }
    let (spec, mut problems) = match read_spec(spec_path) {
        Ok(r) => r,
        Err(e) => {
            out::err_line(&format!("q design diagram: cannot read {spec_path} ({})", io_message(&e)));
            return Ok(2);
        }
    };
    let (mut m, mut warnings) = (None, Vec::new());
    if let (Some(spec), true) = (&spec, problems.is_empty()) {
        let (mm, pr, wr) = build(spec);
        m = mm;
        problems = pr;
        warnings = wr;
    }
    let dry = dry_run || outs.is_empty();
    let written: Vec<String> = outs.to_vec();
    if problems.is_empty()
        && !dry
        && let Some(model) = &m
    {
        let spec_name = crate::svg_chart::basename(spec_path).to_owned();
        for path in &written {
            let body = match ext_lower(path).as_str() {
                ".svg" => render::render_svg(model),
                ".drawio" => render::render_drawio(model),
                ".mmd" => render::render_mermaid(model, typed),
                _ => render::render_md(model, &spec_name, typed),
            };
            let folder = qfs::abspath(Path::new(path));
            if !folder.parent().is_some_and(Path::is_dir) {
                let shown = folder.parent().map_or_else(String::new, |p| p.display().to_string());
                out::err_line(&format!("q design diagram: folder {shown} does not exist; create it first"));
                return Ok(2);
            }
            qfs::write_text_lf(Path::new(path), &body)?;
        }
    }
    let shown: &[String] = if dry || problems.is_empty() { &written } else { &[] };
    if json {
        out::line(&as_json(m.as_ref(), &problems, &warnings, &written, dry));
    } else {
        out::line(&summary(m.as_ref(), spec_path, &problems, &warnings, shown, dry));
    }
    Ok(i32::from(!problems.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_example(kind: &str) -> (Model, Vec<Problem>) {
        let v = example(kind).expect("example");
        let (m, problems, _) = build(&v);
        (m.expect("model"), problems)
    }

    #[test]
    fn tones_pass_contrast() {
        for (name, fill, _stroke, text) in TONES {
            assert!(contrast(text, fill) >= TONE_MIN_CONTRAST, "{name}");
        }
    }

    #[test]
    fn examples_have_no_layout_problem() {
        for (kind, size) in [("flow", (371, 378)), ("block", (760, 359)), ("sequence", (544, 528)), ("state", (328, 811)), ("er", (1025, 361))] {
            let (m, problems) = build_example(kind);
            assert!(problems.is_empty(), "{kind}: {:?}", problems.iter().map(Problem::line).collect::<Vec<_>>());
            assert_eq!((m.w, m.h), size, "{kind}");
        }
    }

    fn spec(kind: &str, nodes: &[(&str, &str)], edges: &[(&str, &str)]) -> Value {
        let nodes: Vec<String> = nodes.iter().map(|(id, more)| format!("{{\"id\":\"{id}\",\"label\":\"Bước {id}\"{more}}}")).collect();
        let more = if kind == "er" { ",\"card\":\"1:N\"" } else { "" };
        let edges: Vec<String> = edges.iter().map(|(a, b)| format!("{{\"from\":\"{a}\",\"to\":\"{b}\"{more}}}")).collect();
        let groups = if kind == "block" { "\"groups\":[{\"id\":\"g1\"},{\"id\":\"g2\"},{\"id\":\"g3\"}]," } else { "" };
        pyjson::loads(&format!("{{\"type\":\"{kind}\",{groups}\"nodes\":[{}],\"edges\":[{}]}}", nodes.join(","), edges.join(","))).expect("json")
    }

    #[test]
    fn long_flows_and_tables_fit() {
        let ids: Vec<String> = (0..25).map(|k| format!("s{k}")).collect();
        let nodes = |n: usize| ids.iter().take(n).map(|i| (i.as_str(), "")).collect::<Vec<_>>();
        for (kind, max) in [("flow", 24), ("er", 16)] {
            let mut edges: Vec<(&str, &str)> = ids.windows(2).take(max - 1).filter_map(|w| Some((w.first()?.as_str(), w.get(1)?.as_str()))).collect();
            edges.extend([("s1", "s3"), ("s4", "s2"), ("s5", "s8"), ("s9", "s11")]);
            let (m, problems, _) = build(&spec(kind, &nodes(max), &edges));
            assert!(problems.is_empty(), "{kind}: {:?}", problems.iter().map(Problem::line).collect::<Vec<_>>());
            assert_eq!(m.map(|m| m.nodes.len()), Some(max));
            let (_, problems, _) = build(&spec(kind, &nodes(max + 1), &edges));
            let want = format!("S04 nodes: {} nodes (max {max}). Fix: split into two diagrams (overview + detail), or merge steps into one node with \"items\" and tell the user.", max + 1);
            assert_eq!(problems.first().map(Problem::line), Some(want));
        }
        // a block diagram keeps its limit
        let (_, problems, _) = build(&spec("state", &nodes(10), &[]));
        assert!(problems.iter().any(|p| p.message == "10 nodes (max 9)."));
    }

    /// 14 steps, 6 decisions, 4 roles: the request that a drawing by hand solved better than the layers did.
    const PURCHASE: &str = r#"{"type":"flow","lang":"vi","title":"Quy trình mua hàng","nodes":[
            {"id":"s","label":"Bắt đầu","shape":"start"},{"id":"b1","label":"1. Lập phiếu yêu cầu mua","role":"Người yêu cầu"},
            {"id":"b2","label":"2. Xem phiếu: đồng ý?","role":"Trưởng bộ phận","shape":"decision"},
            {"id":"b3","label":"3. Kiểm tra tồn kho: còn hàng?","role":"Mua hàng","shape":"decision"},
            {"id":"xk","label":"Xuất kho","role":"Mua hàng"},{"id":"k1","label":"Kết thúc","shape":"end"},
            {"id":"b4","label":"4. Lấy báo giá (ít nhất 3 NCC)","role":"Mua hàng"},
            {"id":"b5","label":"5. Lập bảng so sánh báo giá","role":"Mua hàng"},
            {"id":"b6","label":"6. Kiểm tra ngân sách: đủ?","role":"Kế toán","shape":"decision"},
            {"id":"b7","label":"7. Đơn từ 50 triệu trở lên?","shape":"decision"},
            {"id":"b8","label":"8. Duyệt đơn?","role":"Giám đốc","shape":"decision"},
            {"id":"k2","label":"Kết thúc: phiếu bị hủy","shape":"end"},{"id":"b9","label":"9. Gửi đơn đặt hàng cho NCC","role":"Mua hàng"},
            {"id":"b10","label":"10. NCC giao hàng, nhận hàng","role":"Người yêu cầu"},
            {"id":"b11","label":"11. Kiểm tra số lượng, chất lượng: đạt?","role":"Người yêu cầu","shape":"decision"},
            {"id":"b12","label":"12. Yêu cầu NCC đổi hàng","role":"Mua hàng"},
            {"id":"b13","label":"13. Đối chiếu đơn, phiếu nhận, hóa đơn","role":"Kế toán"},
            {"id":"b14","label":"14. Thanh toán, lưu hồ sơ","role":"Kế toán"},{"id":"k3","label":"Kết thúc","shape":"end"}],
            "edges":[{"from":"s","to":"b1"},{"from":"b1","to":"b2"},{"from":"b2","to":"b3","label":"Đồng ý"},
            {"from":"b2","to":"b1","label":"Không: kèm lý do"},{"from":"b3","to":"xk","label":"Còn hàng"},{"from":"xk","to":"k1"},
            {"from":"b3","to":"b4","label":"Hết hàng"},{"from":"b4","to":"b5"},{"from":"b5","to":"b6"},{"from":"b6","to":"b7","label":"Đủ"},
            {"from":"b6","to":"b1","label":"Thiếu: giảm số lượng"},{"from":"b7","to":"b8","label":"Từ 50 triệu"},
            {"from":"b7","to":"b9","label":"Dưới 50 triệu"},{"from":"b8","to":"b9","label":"Duyệt"},
            {"from":"b8","to":"k2","label":"Không duyệt"},{"from":"b9","to":"b10"},{"from":"b10","to":"b11"},
            {"from":"b11","to":"b13","label":"Đạt"},{"from":"b11","to":"b12","label":"Không đạt"},{"from":"b12","to":"b10"},
            {"from":"b13","to":"b14"},{"from":"b14","to":"k3"}]}"#;

    fn purchase(change: &[(&str, &str)]) -> (Model, Vec<Problem>) {
        let src = change.iter().fold(PURCHASE.to_owned(), |s, (a, b)| s.replace(a, b));
        let (m, problems, _) = build(&pyjson::loads(&src).expect("json"));
        (m.expect("model"), problems)
    }

    fn place(m: &Model, id: &str) -> (f64, f64, f64, f64) {
        m.nodes.iter().position(|n| n.id == id).and_then(|i| m.geo.get(i)).copied().expect("node")
    }

    #[test]
    fn a_purchase_flow_fits_one_page() {
        let (m, problems) = purchase(&[]);
        assert!(problems.is_empty(), "{:?}", problems.iter().map(Problem::line).collect::<Vec<_>>());
        assert_eq!(m.crossings, 0);
        assert!(print_pt(&m, PAGE.0, PAGE.1) >= MIN_PT, "{}", print_line(&m));
        assert!(print_line(&m).starts_with("print: on A4 portrait"), "{}", print_line(&m));
        // the main path is one straight column, from top to bottom
        let main = ["s", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10", "b11", "b13", "b14", "k3"].map(|id| place(&m, id));
        assert!(main.windows(2).all(|w| matches!(w, [a, b] if (a.0 - b.0).abs() < 0.5 && a.1 < b.1)), "{main:?}");
        // a short exit stands beside its decision
        for (from, to) in [("b3", "xk"), ("b8", "k2"), ("b11", "b12")] {
            assert!((place(&m, from).1 - place(&m, to).1).abs() < 0.5, "{from} {to}");
        }
        // decisions are flat, so their text needs two lines at most
        assert!(m.nodes.iter().zip(&m.geo).filter(|(n, _)| n.shape == "decision").all(|(n, g)| n.lines.len() < 3 && g.2 > g.3 * 2.5));
    }

    #[test]
    fn returns_to_one_step_meet() {
        let (m, _) = purchase(&[]);
        assert!(!spine::joints(&m).is_empty(), "two ways lead back to step 1");
        // lines that only cross get no dot
        assert!(spine::joints(&build_example("block").0).is_empty());
    }

    #[test]
    fn roles_stand_in_the_box() {
        let (m, _) = purchase(&[]);
        let svg = render::render_svg(&m);
        assert_eq!(svg.matches(">Mua hàng</text>").count(), 6);
        let fills = |svg: &str| TONES.iter().filter(|t| svg.contains(&format!("fill=\"{}\"", t.1))).count();
        assert!(fills(&svg) >= 4);
        for other in [render::render_drawio(&m), render::render_mermaid(&m, false)] {
            assert!(other.contains("Mua hàng"), "{other}");
        }
        assert!(alt::describe(&m, true).contains("Xuất kho = Mua hàng"));
        // no fill per role on request, and never beside the tones of the spec
        let (plain, _) = purchase(&[("\"type\":\"flow\"", "\"type\":\"flow\",\"role_fill\":false")]);
        assert!(plain.nodes.iter().all(|n| n.tone.is_none()));
        let (own, _) = purchase(&[("\"label\":\"Xuất kho\"", "\"label\":\"Xuất kho\",\"tone\":\"teal\"")]);
        assert_eq!(own.nodes.iter().filter(|n| n.tone.is_some()).count(), 1);
        // a role belongs to the steps of a flow
        let v = pyjson::loads(r#"{"type":"block","nodes":[{"id":"a","label":"A","role":"x"}]}"#).expect("json");
        assert!(build(&v).1.iter().any(|p| p.line().starts_with("S03 node \"a\": \"role\" is only for")));
    }

    #[test]
    fn small_print_is_said() {
        // tall: ten steps with many items; wide: a flow to the right
        let items = ",\"items\":[\"một\",\"hai\",\"ba\",\"bốn\",\"năm\"]";
        let ids: Vec<String> = (0..10).map(|k| format!("s{k}")).collect();
        let nodes: Vec<(&str, &str)> = ids.iter().map(|i| (i.as_str(), items)).collect();
        let edges: Vec<(&str, &str)> = ids.windows(2).filter_map(|w| Some((w.first()?.as_str(), w.get(1)?.as_str()))).collect();
        let mut v = spec("flow", &nodes, &edges);
        let tall = print_line(&build(&v).0.expect("model"));
        assert!(tall.starts_with("CHECK print:") && tall.contains("the height is the limit"), "{tall}");
        if let Some(o) = v.as_object_mut() {
            o.insert("direction".into(), "LR".into());
        }
        let (m, _, _) = build(&v);
        let wide = print_line(&m.expect("model"));
        assert!(wide.starts_with("CHECK print:") && !wide.contains("the height is the limit"), "{wide}");
        assert!(print_line(&build_example("flow").0).starts_with("print:"));
    }

    #[test]
    fn the_order_of_the_spec_keeps_the_layers() {
        assert!(purchase(&[]).0.compact);
        assert!(!purchase(&[("\"type\":\"flow\"", "\"type\":\"flow\",\"order\":\"input\"")]).0.compact);
        assert!(!purchase(&[("\"type\":\"flow\"", "\"type\":\"flow\",\"direction\":\"LR\"")]).0.compact);
    }

    #[test]
    fn blocks_find_another_order() {
        let g = |n: u8| format!(",\"group\":\"g{n}\"");
        let (g1, g2, g3) = (g(1), g(2), g(3));
        let nodes = [("a", g1.as_str()), ("b", &g1), ("c", &g1), ("d", &g2), ("e", &g2), ("f", &g2), ("g", &g3), ("h", &g3)];
        // the order of the list sends a line over a box; the list itself stays as it was
        let edges = [("a", "f"), ("c", "d"), ("a", "h"), ("b", "g"), ("d", "g"), ("f", "h")];
        let mut v = spec("block", &nodes, &edges);
        let (m, problems, _) = build(&v);
        assert!(problems.is_empty(), "{:?}", problems.iter().map(Problem::line).collect::<Vec<_>>());
        let ids: Vec<String> = m.map(|m| m.nodes.iter().map(|n| n.id.clone()).collect()).unwrap_or_default();
        assert_eq!(ids.concat(), "abcdefgh");
        if let Some(o) = v.as_object_mut() {
            o.insert("order".into(), "input".into());
        }
        assert!(!build(&v).1.is_empty(), "\"input\" keeps the order of the spec");
    }

    #[test]
    fn crossings_are_those_of_the_drawn_lines() {
        // the ticket of the evidence: two ways to "cancelled" and one way back cross in the drawing
        let v = pyjson::loads(
            r#"{"type":"state","lang":"vi","nodes":[{"id":"i","shape":"initial"},{"id":"n","label":"Nháp"},{"id":"c","label":"Chờ duyệt"},
            {"id":"d","label":"Đã duyệt"},{"id":"h","label":"Đã hủy"},{"id":"k","label":"Đã nhập kho"},{"id":"f","shape":"final"}],
            "edges":[{"from":"i","to":"n"},{"from":"n","to":"c","label":"gửi duyệt"},{"from":"n","to":"h","label":"hủy"},{"from":"c","to":"n","label":"trả lại"},
            {"from":"c","to":"d","label":"duyệt"},{"from":"c","to":"h","label":"hủy"},{"from":"d","to":"k","label":"nhận đủ hàng"},{"from":"k","to":"f"},{"from":"h","to":"f"}]}"#,
        )
        .expect("json");
        let (m, problems, _) = build(&v);
        assert!(problems.is_empty() && m.is_some_and(|m| m.crossings >= 2));
        // none where no lines cross
        for kind in ["flow", "block", "sequence", "er"] {
            assert_eq!(build_example(kind).0.crossings, 0, "{kind}");
        }
    }

    /// The drawing of a flow (a step that ends in "。" is an `end`), each edge `from to label`, and what the command says about it.
    fn drawn(nodes: &[&str], edges: &[&str]) -> (Model, String) {
        let shape = |l: &str| if l.ends_with('。') { "end" } else { "process" };
        let node = |(k, l): (usize, &&str)| format!("{{\"id\":\"n{k}\",\"label\":\"{l}\",\"shape\":\"{}\"}}", shape(l));
        let nodes: Vec<String> = nodes.iter().enumerate().map(node).collect();
        let edge = |e: &&str| {
            let mut w = e.splitn(3, ' ');
            let mut next = || w.next().unwrap_or_default().to_owned();
            format!("{{\"from\":\"n{}\",\"to\":\"n{}\",\"label\":\"{}\"}}", next(), next(), next())
        };
        let edges: Vec<String> = edges.iter().map(edge).collect();
        let v = pyjson::loads(&format!("{{\"type\":\"flow\",\"nodes\":[{}],\"edges\":[{}]}}", nodes.join(","), edges.join(","))).expect("json");
        let (m, problems, warnings) = build(&v);
        assert!(problems.is_empty(), "{:?}", problems.iter().map(Problem::line).collect::<Vec<_>>());
        let said = summary(m.as_ref(), "x.json", &problems, &warnings, &[], true);
        (m.expect("model"), said)
    }

    #[test]
    fn a_label_moves_aside_or_the_line_behind_it_is_said() {
        // the line back from "Khách đồng ý trả phí?" crosses the way out that has a label: there is room beside it
        let steps = ["Còn hạn bảo hành?", "Hẹn lịch kỹ thuật viên", "Lỗi thuộc phạm vi bảo hành?", "Máy chạy ổn định?", "Báo giá sửa chữa có phí", "Khách đồng ý trả phí?", "Sửa tại xưởng"];
        let (m, said) = drawn(&steps, &["0 1", "0 4", "2 4 ngoài phạm vi", "4 5", "5 1", "1 2", "3 6", "2 3"]);
        assert!(m.crossings > 0 && layout::covered(&m).is_empty());
        assert!(said.contains("check: layout has no overlap") && !said.contains("W05"), "{said}");
        // here the gap is too narrow for the label and the line
        let steps = ["Within budget?", "Create the request", "Approve payment", "Approved?", "In stock?", "Book the delivery", "Approve payment", "Approve payment", "Book the delivery"];
        let (_, said) = drawn(&steps, &["1 2", "0 3", "4 5 resend", "5 6", "7 8", "3 6 yes", "0 1", "3 4", "4 7"]);
        assert!(said.contains("W05 layout: a line runs behind the label of another one: n3->n6 behind the label of n4->n5. Fix: "), "{said}");
        assert!(said.contains("a line runs behind a label in 1 place(s), see W05") && !said.contains("has no overlap"), "{said}");
    }

    #[test]
    fn one_tight_label_does_not_cost_the_straight_column() {
        let steps = ["担当者へ通知する", "内容を確認する", "ベンダーに調査を依頼する", "期限内か？", "結果を報告する", "部長が承認する", "承認されたか？", "部長が承認する", "在庫はあるか？", "見積書を取得する", "結果を報告する。"];
        let edges = ["0 1", "1 2", "0 3", "5 6", "6 7", "4 8", "8 9", "9 10", "3 10 対象外", "8 0", "2 5", "3 4"];
        let (m, said) = drawn(&steps, &edges);
        assert!(m.compact && m.h < 500, "{said}");
    }

    #[test]
    fn the_advice_fits_the_drawing() {
        let columns = r#","fields":[{"name":"customer_identifier","type":"varchar(100)","note":"new, paid, sent"},{"name":"b","type":"int"}]"#;
        let ids: Vec<String> = (0..8).map(|k| format!("t{k}")).collect();
        let nodes: Vec<(&str, &str)> = ids.iter().map(|i| (i.as_str(), columns)).collect();
        let edges: Vec<(&str, &str)> = ids.windows(2).filter_map(|w| Some((w.first()?.as_str(), w.get(1)?.as_str()))).collect();
        let said = |v: &Value| {
            let (m, problems, warnings) = build(v);
            assert!(problems.is_empty());
            summary(m.as_ref(), "x.json", &problems, &warnings, &[], true)
        };
        // eight tables in a row: the other direction was tried and named with its size, never the one in use
        let mut er = spec("er", &nodes, &edges);
        let row = said(&er);
        assert!(row.contains("W02 ") && row.contains("CHECK print") && row.contains("\"direction\": \"TB\" ("), "{row}");
        if let Some(o) = er.as_object_mut() {
            o.insert("direction".into(), "TB".into());
        }
        assert!(!said(&er).contains("\"direction\""), "{}", said(&er));
        // a sequence has no direction
        let ids: Vec<String> = (0..8).map(|k| format!("p{k}")).collect();
        let nodes: Vec<(&str, &str)> = ids.iter().map(|i| (i.as_str(), "")).collect();
        let edges: Vec<(&str, &str)> = ids.windows(2).filter_map(|w| Some((w.first()?.as_str(), w.get(1)?.as_str()))).collect();
        let seq = said(&spec("sequence", &nodes, &edges));
        assert!(seq.contains("CHECK print") && !seq.contains("direction"), "{seq}");
        // a long flow: the role line is named only where there is one
        let ids: Vec<String> = (0..24).map(|k| format!("s{k}")).collect();
        let edges: Vec<(&str, &str)> = ids.windows(2).filter_map(|w| Some((w.first()?.as_str(), w.get(1)?.as_str()))).collect();
        for (more, role) in [(",\"role\":\"Kho\"", true), (",\"items\":[\"một\"]", false)] {
            let nodes: Vec<(&str, &str)> = ids.iter().map(|i| (i.as_str(), more)).collect();
            let flow = said(&spec("flow", &nodes, &edges));
            assert!(flow.contains("CHECK print") && flow.contains("the height is the limit"), "{flow}");
            assert_eq!((flow.contains("no \"role\""), flow.contains("fewer \"items\"")), (role, !role), "{flow}");
        }
    }

    #[test]
    fn japanese_labels_break_between_words() {
        assert_eq!(wrap("ベンダーに調査を依頼する", FONT, 170.0), ["ベンダーに", "調査を依頼する"]);
        assert_eq!(wrap("見積書を取得する", FONT, WRAP_PX), ["見積書を取得する"]);
        // never a line more than before, so no label of an older spec becomes too long
        for s in ["受付担当者による申請書類の内容確認と不備の連絡", "1. カスタマーサポートセンターへ転送する", "データベースバックアップスケジュール"] {
            for width in [170.0, WRAP_PX, 300.0] {
                assert!(wrap(s, FONT, width).len() <= wrap_greedy(s, FONT, width).len(), "{s} {width}");
            }
        }
        // the other languages as before
        assert_eq!(wrap("Kiểm tra số lượng, chất lượng: đạt?", FONT, WRAP_PX), wrap_greedy("Kiểm tra số lượng, chất lượng: đạt?", FONT, WRAP_PX));
    }

    #[test]
    fn typo_key_gets_a_hint() {
        let v = pyjson::loads(r#"{"type":"flow","nodes":[{"id":"a","label":"A","shap":"start"}]}"#).expect("json");
        let (m, p, _) = build(&v);
        assert!(m.is_none());
        assert_eq!(p.first().map(Problem::line).as_deref(), Some("S02 nodes[0]: unknown key \"shap\". Fix: did you mean \"shape\"? allowed keys: id, label, shape, items, group, tone, role."));
    }

    #[test]
    fn wrap_and_widths() {
        assert_eq!(wrap("a b", FONT, WRAP_PX), vec!["a b".to_owned()]);
        assert_eq!(wrap("", FONT, WRAP_PX), vec![String::new()]);
        assert!((text_w("Ab", 10.0) - (0.64 + 0.53) * 10.0 * 1.06).abs() < 1e-9);
        assert!(text_w("日本", 10.0) > text_w("ab", 10.0));
    }

    #[test]
    fn difflib_like_python() {
        // get_close_matches('shap', ['id','label','shape','items','group','tone'], n=1) -> ['shape']
        assert_eq!(close_match("shap", &["id", "label", "shape", "items", "group", "tone"]), Some("shape"));
        assert_eq!(close_match("zzzz", &["id", "label"]), None);
        assert!((ratio("abcd", "bcde") - 0.75).abs() < 1e-9);
    }

    #[test]
    fn id_rules() {
        assert!(id_ok("a_1"));
        assert!(!id_ok("1a"));
        assert!(!id_ok(&"a".repeat(33)));
        assert!(reserved("End"));
    }
}
