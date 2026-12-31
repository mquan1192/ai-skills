//! Type `er` of `diagram.rs`: entities with fields, relations with a cardinality at both ends. Spec check of
//! the ER keys, box size, crow's foot ends, and the parts of the SVG, draw.io and Mermaid writers only ER needs.

use super::render::{geom, mm_text, node_box, node_colors, svg_text};
use super::*;

pub(super) const FIELDS_MAX: usize = 12;
const NAME_MAX_CHARS: usize = 40;
const TYPE_MAX_CHARS: usize = 30;
pub(super) const NODE_KEYS_ER: [&str; 5] = ["id", "label", "fields", "tone", "shape"];
pub(super) const EDGE_KEYS_ER: [&str; 5] = ["from", "to", "card", "label", "style"];
const FIELD_KEYS: [&str; 4] = ["name", "type", "key", "note"];
const FIELD_FORM: &str = "write [{\"name\": \"id\", \"type\": \"bigint\", \"key\": \"PK\"}, ...].";
const CARD_FORM: &str = "write \"<from end>:<to end>\"; each end is \"1\" (exactly one), \"0..1\", \"N\" (zero or more) or \"1..N\", for example \"1:N\".";
/// Words other tools use for the same key.
const OTHER_NAMES: [(&str, &str); 12] = [
    ("items", "fields"),
    ("columns", "fields"),
    ("attributes", "fields"),
    ("name", "label"),
    ("kind", "card"),
    ("cardinality", "card"),
    ("pk", "key"),
    ("fk", "key"),
    ("uk", "key"),
    ("comment", "note"),
    ("description", "note"),
    ("datatype", "type"),
];

/// Label of an entity: a table name has no space to wrap at, so it stays on one line.
pub(super) const WRAP_ENTITY: f64 = 340.0;
/// Room between two layers, and between two relations on one side of a box: the ends and the labels fit there.
const RANK_GAP: f64 = 110.0;
const PORT_GAP: f64 = 40.0;
/// An edge label fits between two lines this far apart.
const PORT_MIN: f64 = 28.0;
/// An end keeps this distance from the corner of its box.
const CORNER: f64 = 12.0;
const LANE_FROM: f64 = 12.0;
const LANE: f64 = 12.0;
/// How far the loop of a self relation reaches out.
pub(super) const LOOP_OUT: f64 = FOOT + 14.0;
/// How far an end reaches out of the box, and half its width.
const FOOT: f64 = 24.0;
const FOOT_HALF: f64 = 7.0;
const ROW: f64 = 22.0;
const PAD: f64 = 12.0;
const COL_GAP: f64 = 14.0;
const KEY_SIZE: f64 = 11.0;
const HEAD_PAD: f64 = 8.0;
const ROW_LINE: &str = "#E2E8F0";

/// How many rows one end of a relation may have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Card {
    One,
    ZeroOne,
    OneMany,
    ZeroMany,
}

#[derive(Clone)]
pub(crate) struct Field {
    pub name: String,
    pub ty: String,
    pub key: String,
    pub note: String,
}

// ---------------------------------------------------------------------------------------------- spec

/// `check_keys` that also knows the words other tools use.
pub(super) fn check_keys_er(obj: &Map<String, Value>, allowed: &[&str], whr: &str, p: &mut Vec<Problem>) {
    for key in obj.keys().filter(|k| !allowed.contains(&k.as_str())) {
        let hint = OTHER_NAMES
            .iter()
            .find(|(other, ours)| *other == key.to_ascii_lowercase() && allowed.contains(ours))
            .map_or_else(
                || suggest(key, allowed),
                |(other, ours)| match *ours {
                    "key" => format!("write \"key\": \"{}\" instead; ", other.to_ascii_uppercase()),
                    _ => format!("write \"{ours}\" instead; "),
                },
            );
        p.push(Problem::new("S02", whr, format!("unknown key \"{key}\"."), format!("{hint}allowed keys: {}.", allowed.join(", "))));
    }
}

/// One end: `1`, `0..1`, `N` (also `M`, `*`, `0..N`) or `1..N`.
fn card_end(s: &str) -> Option<Card> {
    let s = s.trim().to_ascii_uppercase().replace(['M', '*'], "N");
    Some(match s.as_str() {
        "1" | "1..1" => Card::One,
        "0..1" => Card::ZeroOne,
        "1..N" => Card::OneMany,
        "N" | "0..N" => Card::ZeroMany,
        _ => return None,
    })
}

pub(super) fn read_card(v: Option<&Value>, whr: &str, p: &mut Vec<Problem>) -> Option<(Card, Card)> {
    let read = v.and_then(Value::as_str).and_then(|s| s.split_once(':')).and_then(|(a, b)| Some((card_end(a)?, card_end(b)?)));
    if read.is_none() {
        let what = v.map_or_else(|| "\"card\" is missing.".to_owned(), |v| format!("card is {}.", pyjson::repr(v)));
        p.push(Problem::new("S03", whr, what, CARD_FORM));
    }
    read
}

/// `"PK"`, `"PK, FK"` or `["PK", "FK"]` -> `PK, FK`; `None` when a part is something else.
fn read_key(v: &Value) -> Option<String> {
    let parts: Vec<String> = match v {
        Value::Null => Vec::new(),
        Value::String(s) => s.split([',', '/', '+', ' ']).filter(|x| !x.is_empty()).map(str::to_ascii_uppercase).collect(),
        Value::Array(a) => a.iter().map(|x| x.as_str().map(|s| s.trim().to_ascii_uppercase())).collect::<Option<_>>()?,
        _ => return None,
    };
    if parts.iter().any(|x| !matches!(x.as_str(), "PK" | "FK" | "UK")) {
        return None;
    }
    Some(["PK", "FK", "UK"].into_iter().filter(|k| parts.iter().any(|x| x == k)).collect::<Vec<_>>().join(", "))
}

pub(super) fn read_fields(v: Option<&Value>, whr: &str, p: &mut Vec<Problem>) -> Vec<Field> {
    let Some(v) = v else { return Vec::new() };
    let Some(list) = v.as_array() else {
        p.push(Problem::new("S03", whr, "\"fields\" must be a list.", FIELD_FORM));
        return Vec::new();
    };
    if list.len() > FIELDS_MAX {
        p.push(Problem::new(
            "S06",
            whr,
            format!("{} fields (max {FIELDS_MAX}).", list.len()),
            "list only the key columns and the columns this diagram is about; the table definition holds the rest.",
        ));
    }
    let mut out: Vec<Field> = Vec::new();
    for (k, f) in list.iter().enumerate() {
        let whr = format!("{whr} fields[{k}]");
        let Some(f) = f.as_object() else {
            p.push(Problem::new("S03", whr, "a field must be an object.", FIELD_FORM));
            continue;
        };
        check_keys_er(f, &FIELD_KEYS, &whr, p);
        let mut text = |key: &str, max: usize| -> String {
            match f.get(key) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => {
                    let s = alt::one_line(s);
                    if chars(&s) > max {
                        p.push(Problem::new(
                            "S06",
                            &whr,
                            format!("field {key} is {} characters (max {max}).", chars(&s)),
                            "shorten it; the table definition holds the full text.",
                        ));
                    }
                    s
                }
                Some(_) => {
                    p.push(Problem::new("S03", &whr, format!("field {key} must be text."), "write it as a JSON string."));
                    String::new()
                }
            }
        };
        let (name, ty, note) = (text("name", NAME_MAX_CHARS), text("type", TYPE_MAX_CHARS), text("note", NAME_MAX_CHARS));
        if name.is_empty() {
            if !f.get("name").is_some_and(|v| !v.is_string()) {
                p.push(Problem::new("S06", &whr, "the field has no name.", "write the column name in \"name\"."));
            }
        } else if out.iter().any(|o| o.name == name) {
            p.push(Problem::new("S05", &whr, format!("field \"{name}\" is listed twice."), "keep one of them."));
        }
        let key = f.get("key").map_or(Some(String::new()), read_key).unwrap_or_else(|| {
            p.push(Problem::new(
                "S03",
                &whr,
                format!("key is {}.", repr_opt(f.get("key"))),
                "use \"PK\", \"FK\", \"UK\" or two of them (\"PK, FK\"), or leave \"key\" out.",
            ));
            String::new()
        });
        out.push(Field { name, ty, key, note });
    }
    out
}

/// `id bigint PK (note)` for the description in words.
pub(super) fn field_words(f: &Field) -> String {
    let mut out = f.name.clone();
    for part in [&f.ty, &f.key.replace(", ", " ")] {
        if !part.is_empty() {
            out.push(' ');
            out.push_str(part);
        }
    }
    if !f.note.is_empty() {
        out.push_str(&format!(" ({})", f.note));
    }
    out
}

// ---------------------------------------------------------------------------------------------- size and ends

/// Width of the columns key, name, type, note; 0 = the entity does not have that column.
fn columns(n: &Node) -> [f64; 4] {
    let widest = |size: f64, get: &dyn Fn(&Field) -> &str| n.fields.iter().map(|f| text_w(get(f), size)).fold(0.0, f64::max);
    [
        widest(KEY_SIZE, &|f| &f.key),
        widest(FONT_ITEM, &|f| &f.name) * 1.04, // key columns are bold
        widest(FONT_EDGE, &|f| &f.ty),
        widest(FONT_EDGE, &|f| &f.note),
    ]
}

fn header_h(n: &Node) -> f64 {
    n.lines.len() as f64 * FONT * LH + 2.0 * HEAD_PAD
}

pub(super) fn size_entity(n: &mut Node) {
    let used: Vec<f64> = columns(n).into_iter().filter(|w| *w > 0.0).collect();
    let row_w = used.iter().sum::<f64>() + COL_GAP * used.len().saturating_sub(1) as f64;
    let label_w = n.lines.iter().map(|l| text_w(l, FONT)).fold(0.0, f64::max) * 1.04;
    n.w = num::round0(MIN_W.max(row_w.max(label_w) + 2.0 * PAD));
    n.h = num::round0(MIN_H.max(header_h(n) + n.fields.len() as f64 * ROW));
}

/// Room between layer `r` and the next one: both ends, one lane per relation that changes its line, then the label
/// beside the last piece, next to the entity it belongs to.
pub(super) fn rank_room(tb: bool, links: usize, labels: &[&Edge]) -> f64 {
    let label = if tb {
        labels.iter().map(|e| e.lines.len() as f64 * FONT_EDGE * LH).fold(0.0, f64::max) + 18.0
    } else {
        labels.iter().flat_map(|e| e.lines.iter()).map(|l| text_w(l, FONT_EDGE)).fold(0.0, f64::max) + 18.0
    };
    RANK_GAP.max(2.0 * FOOT + LANE_FROM + LANE * links.saturating_sub(1) as f64 + label)
}

/// Main position of lane `k` behind the layer that ends at `start`.
pub(super) fn lane(start: f64, k: usize) -> f64 {
    start + FOOT + LANE_FROM + LANE * k as f64
}

/// Room a self relation takes beside its box; `tb`: the label stands beside the loop, else above it.
pub(super) fn loop_room(tb: bool, e: &Edge) -> f64 {
    let label = if tb {
        e.lines.iter().map(|l| text_w(l, FONT_EDGE)).fold(0.0, f64::max)
    } else {
        e.lines.len() as f64 * FONT_EDGE * LH
    };
    LOOP_OUT + 12.0 + if e.lines.is_empty() { 0.0 } else { label + 10.0 }
}

/// Wanted distance between the ends on one side; with `tb` the labels stand between the lines.
pub(super) fn port_gap<'a>(tb: bool, edges: impl Iterator<Item = &'a Edge>) -> f64 {
    let label = edges.flat_map(|e| e.lines.iter()).map(|l| text_w(l, FONT_EDGE)).fold(0.0, f64::max);
    if tb { PORT_GAP.max(label + 22.0) } else { PORT_GAP }
}

/// Whether a straight line can join two sides given as (centre, half length).
pub(super) fn facing(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= (a.1 - CORNER).max(0.0) + (b.1 - CORNER).max(0.0)
}

/// Spots for the ends on one side of a box: as near as possible to where each line comes from, in the given order, `gap`
/// apart when the side is long enough.
pub(super) fn spots(want: &[f64], centre: f64, half: f64, gap: f64) -> Vec<f64> {
    let last = want.len().saturating_sub(1) as f64;
    let reach = (half - CORNER).max(0.0);
    let (lo, hi) = (centre - reach, centre + reach);
    let gap = if last > 0.0 { gap.min((hi - lo) / last) } else { 0.0 };
    // blocks of (sum, count) on the line without the gaps: a later block never lies before an earlier one
    let mut blocks: Vec<(f64, usize)> = Vec::new();
    for (k, w) in want.iter().enumerate() {
        let mut cur = (w - gap * k as f64, 1usize);
        while let Some(prev) = blocks.last().copied().filter(|p| p.0 / p.1 as f64 > cur.0 / cur.1 as f64) {
            blocks.pop();
            cur = (cur.0 + prev.0, cur.1 + prev.1);
        }
        blocks.push(cur);
    }
    let top = (hi - gap * last).max(lo);
    blocks
        .iter()
        .flat_map(|(sum, n)| std::iter::repeat_n((sum / *n as f64).clamp(lo, top), *n))
        .enumerate()
        .map(|(k, v)| v + gap * k as f64)
        .collect()
}

/// Order of the lanes between two layers: move one lane at a time while that takes away shared lines or crossings.
pub(super) fn order_lanes(runs: &mut [(f64, f64, usize, usize)]) {
    let between = |v: f64, r: &(f64, f64, usize, usize)| r.0.min(r.1) < v && v < r.0.max(r.1);
    let cost = |runs: &[(f64, f64, usize, usize)]| -> usize {
        let mut sum = 0;
        for (i, p) in runs.iter().enumerate() {
            for q in runs.iter().skip(i + 1) {
                let shared = if (p.1 - q.0).abs() < 8.0 { 50 } else { 0 };
                sum += shared + usize::from(between(q.0, p)) + usize::from(between(p.1, q));
            }
        }
        sum
    };
    let mut best = cost(runs);
    let mut again = true;
    while again && best > 0 {
        again = false;
        for from in 0..runs.len() {
            for to in 0..runs.len() {
                let mut cand = runs.to_vec();
                let x = cand.remove(from);
                cand.insert(to, x);
                let c = cost(&cand);
                if c < best {
                    best = c;
                    runs.copy_from_slice(&cand);
                    again = true;
                }
            }
        }
    }
}

/// Smallest side of a box that `ends` relations enter, so that two ends never touch.
pub(super) fn side_for(ends: usize) -> f64 {
    ends.saturating_sub(1) as f64 * PORT_MIN + 2.0 * CORNER
}

/// The point where a relation meets the box, and the direction away from the box.
fn end_of(points: &[P], last: bool) -> Option<(P, P)> {
    let (p, q) = if last { (points.last()?, points.iter().rev().nth(1)?) } else { (points.first()?, points.get(1)?) };
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    Some((*p, if dx.abs() > dy.abs() { (dx.signum(), 0.0) } else { (0.0, dy.signum()) }))
}

/// Boxes around both ends of every relation: a label must not hide them.
pub(super) fn end_boxes(m: &Model) -> Vec<B> {
    let mut out = Vec::new();
    for e in m.edges.iter().filter(|e| e.card.is_some()) {
        for last in [false, true] {
            if let Some(((x, y), (ux, uy))) = end_of(&e.points, last) {
                let (x2, y2) = (x + ux * FOOT, y + uy * FOOT);
                let (hx, hy) = (uy.abs() * FOOT_HALF, ux.abs() * FOOT_HALF);
                out.push((x.min(x2) - hx, y.min(y2) - hy, (x - x2).abs() + 2.0 * hx, (y - y2).abs() + 2.0 * hy));
            }
        }
    }
    out
}

/// Crow's foot: the sign nearest the box says "one" or "many", the next one the least number (bar = 1, ring = 0).
fn end_svg((x, y): P, (ux, uy): P, card: Card) -> String {
    let at = |d: f64, side: f64| format!("{:.1},{:.1}", x + ux * d - uy * side, y + uy * d + ux * side);
    let bar = |d: f64| format!("M{} L{}", at(d, FOOT_HALF - 1.0), at(d, 1.0 - FOOT_HALF));
    let foot = format!("M{} L{} L{}", at(0.0, FOOT_HALF), at(12.0, 0.0), at(0.0, -FOOT_HALF));
    // the last piece of a dashed line is drawn solid, so that the sign has no holes
    let stem = format!("M{} L{}", at(0.0, 0.0), at(FOOT, 0.0));
    let (signs, ring) = match card {
        Card::One => (format!("{} {}", bar(8.0), bar(13.0)), None),
        Card::ZeroOne => (bar(8.0), Some(17.0)),
        Card::OneMany => (format!("{foot} {}", bar(17.0)), None),
        Card::ZeroMany => (foot, Some(17.5)),
    };
    let path = format!("<path d=\"{stem} {signs}\" fill=\"none\" stroke=\"{LINE}\" stroke-width=\"1.6\"/>");
    let Some(d) = ring else { return path };
    let (cx, cy) = (x + ux * d, y + uy * d);
    format!("{path}\n<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"4.8\" fill=\"#FFFFFF\" stroke=\"{LINE}\" stroke-width=\"1.6\"/>")
}

pub(super) fn ends_svg(e: &Edge) -> Vec<String> {
    let Some((a, b)) = e.card else { return Vec::new() };
    [(false, a), (true, b)].into_iter().filter_map(|(last, c)| end_of(&e.points, last).map(|(p, u)| end_svg(p, u, c))).collect()
}

// ---------------------------------------------------------------------------------------------- SVG

pub(super) fn entity_svg(n: &Node, (cx, cy, w, h): B) -> Vec<String> {
    let (x, y) = (cx - w / 2.0, cy - h / 2.0);
    let (fill, stroke, ink) = node_colors(n);
    let r = 4.0;
    let head = if n.fields.is_empty() { h } else { header_h(n) };
    let mut out = vec![format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{r:.1}\" fill=\"#FFFFFF\"/>")];
    if n.fields.is_empty() {
        out.push(format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{r:.1}\" fill=\"{fill}\"/>"));
    } else {
        out.push(format!(
            "<path d=\"M{x:.1},{:.1} v{:.1} a{r},{r} 0 0,1 {r},-{r} h{:.1} a{r},{r} 0 0,1 {r},{r} v{:.1} z\" fill=\"{fill}\"/>",
            y + head,
            r - head,
            w - 2.0 * r,
            head - r
        ));
    }
    let top = y + (head - n.lines.len() as f64 * FONT * LH) / 2.0;
    out.extend(svg_text(cx, top + FONT * 1.05, &n.lines, FONT, "middle", Some("600"), ink));
    let cols = columns(n);
    for (k, f) in n.fields.iter().enumerate() {
        let ry = y + head + k as f64 * ROW;
        let color = if k == 0 { stroke } else { ROW_LINE };
        out.push(format!("<line x1=\"{x:.1}\" y1=\"{ry:.1}\" x2=\"{:.1}\" y2=\"{ry:.1}\" stroke=\"{color}\" stroke-width=\"1\"/>", x + w));
        let mut at = x + PAD;
        let bold = f.key.contains("PK").then_some("600");
        let cells = [(&f.key, KEY_SIZE, Some("600"), stroke), (&f.name, FONT_ITEM, bold, INK), (&f.ty, FONT_EDGE, None, TYPE_INK), (&f.note, FONT_EDGE, None, INK)];
        for (cw, (text, size, weight, color)) in cols.iter().zip(cells) {
            if *cw <= 0.0 {
                continue;
            }
            if !text.is_empty() {
                out.extend(svg_text(at, ry + ROW / 2.0 + size * 0.36, std::slice::from_ref(text), size, "start", weight, color));
            }
            at += cw + COL_GAP;
        }
    }
    out.push(format!(
        "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{r:.1}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1.4\"/>"
    ));
    out
}

/// Darker than `MUTED`: small text on white needs 4.5:1.
const TYPE_INK: &str = "#526077";

// ---------------------------------------------------------------------------------------------- draw.io

fn drawio_arrow(c: Card) -> &'static str {
    match c {
        Card::One => "ERmandOne",
        Card::ZeroOne => "ERzeroToOne",
        Card::OneMany => "ERoneToMany",
        Card::ZeroMany => "ERzeroToMany",
    }
}

pub(super) fn drawio_ends((a, b): (Card, Card)) -> String {
    format!("startArrow={};startFill=0;startSize=12;endArrow={};endFill=0;endSize=12;", drawio_arrow(a), drawio_arrow(b))
}

/// A draw.io table (one row per field), so that columns stay editable.
pub(super) fn entity_drawio(m: &Model, i: usize, n: &Node, font: &str) -> Vec<String> {
    let (x, y, w, h) = node_box(m, i);
    let (fill, stroke, ink) = node_colors(n);
    let id = &n.id;
    if n.fields.is_empty() {
        return vec![format!(
            "<mxCell id=\"n_{id}\" value=\"{}\" style=\"rounded=1;absoluteArcSize=1;arcSize=8;whiteSpace=wrap;html=1;fontStyle=1;fillColor={fill};strokeColor={stroke};fontFamily={font};fontSize={FONT:.0};fontColor={ink};\" vertex=\"1\" parent=\"1\">{}</mxCell>",
            esc(&n.label),
            geom(x, y, w, h)
        )];
    }
    let head = header_h(n);
    let mut out = vec![format!(
        "<mxCell id=\"n_{id}\" value=\"{}\" style=\"shape=table;startSize={head:.0};container=1;collapsible=1;childLayout=tableLayout;fixedRows=1;rowLines=1;columnLines=0;fontStyle=1;align=center;resizeLast=1;html=1;whiteSpace=wrap;fillColor={fill};swimlaneFillColor=#FFFFFF;strokeColor={stroke};fontFamily={font};fontSize={FONT:.0};fontColor={ink};\" vertex=\"1\" parent=\"1\">{}</mxCell>",
        esc(&n.label),
        geom(x, y, w, h)
    )];
    let used: Vec<(usize, f64)> = columns(n).into_iter().enumerate().filter(|c| c.1 > 0.0).collect();
    for (k, f) in n.fields.iter().enumerate() {
        // the last row takes what is left when the box is higher than its rows
        let row_h = if k + 1 == n.fields.len() { h - head - k as f64 * ROW } else { ROW };
        out.push(format!(
            "<mxCell id=\"n_{id}_r{k}\" value=\"\" style=\"shape=tableRow;horizontal=0;startSize=0;swimlaneHead=0;swimlaneBody=0;fillColor=none;collapsible=0;dropTarget=0;points=[[0,0.5],[1,0.5]];portConstraint=eastwest;top=0;left=0;right=0;bottom=0;strokeColor={ROW_LINE};\" vertex=\"1\" parent=\"n_{id}\">{}</mxCell>",
            geom(0.0, head + k as f64 * ROW, w, row_h)
        ));
        let mut at = 0.0;
        for (pos, (col, cw)) in used.iter().enumerate() {
            let side = if pos == 0 { PAD } else { COL_GAP / 2.0 };
            let cell_w = if pos + 1 == used.len() { w - at } else { side + cw + COL_GAP / 2.0 };
            let (text, size, color, bold) = match col {
                0 => (&f.key, KEY_SIZE, stroke, true),
                1 => (&f.name, FONT_ITEM, INK, f.key.contains("PK")),
                2 => (&f.ty, FONT_EDGE, TYPE_INK, false),
                _ => (&f.note, FONT_EDGE, INK, false),
            };
            out.push(format!(
                "<mxCell id=\"n_{id}_r{k}_c{col}\" value=\"{}\" style=\"shape=partialRectangle;connectable=0;fillColor=none;top=0;left=0;bottom=0;right=0;align=left;spacingLeft={side:.0};fontStyle={};overflow=hidden;whiteSpace=wrap;html=1;fontFamily={font};fontSize={size:.0};fontColor={color};\" vertex=\"1\" parent=\"n_{id}_r{k}\"><mxGeometry x=\"{at:.1}\" width=\"{cell_w:.1}\" height=\"{row_h:.1}\" as=\"geometry\"><mxRectangle width=\"{cell_w:.1}\" height=\"{row_h:.1}\" as=\"alternateBounds\"/></mxGeometry></mxCell>",
                esc(text),
                i32::from(bold)
            ));
            at += cell_w;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- Mermaid

/// Words the `erDiagram` grammar reads as something else (11.4 to 13.0).
const ER_WORDS: [&str; 15] = [
    "end", "subgraph", "class", "classdef", "style", "title", "direction", "erdiagram", "acctitle", "accdescr", "one", "many",
    "to", "u", "optionally",
];

/// An entity whose id is an ER word gets a `_`: the reader sees the label, not this name.
fn mm_id(m: &Model, i: usize) -> String {
    let mut id = m.id(i).to_owned();
    if ER_WORDS.contains(&id.to_ascii_lowercase().as_str()) {
        while m.nodes.iter().any(|n| n.id == id) {
            id.push('_');
        }
    }
    id
}

/// Quoted ER text: `%` and `\` stop the older parser even inside quotes.
fn mm_quoted(s: &str) -> String {
    format!("\"{}\"", mm_text(s).replace('%', "#37;").replace('\\', "#92;"))
}

/// A column name or type as the ER grammar takes it: ASCII letters, digits and `_`, a letter first. `None` = nothing
/// readable is left (a Japanese name).
fn mm_word(s: &str) -> Option<String> {
    let mut out = String::new();
    for c in text::nfd(&s.replace('đ', "d").replace('Đ', "D")).chars().filter(|c| text::combining(*c) == 0) {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if c.is_alphanumeric() {
            return None;
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    while out.ends_with('_') && !s.ends_with('_') {
        out.pop();
    }
    if !out.chars().any(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    if matches!(out.to_ascii_uppercase().as_str(), "PK" | "FK" | "UK") {
        out.push('_');
    }
    Some(out)
}

/// `varchar(20)` and `int[]` are read as they are; `decimal(10,2)` only by newer viewers.
fn mm_type(ty: &str) -> Option<String> {
    let plain = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let base = ty.trim_end_matches("[]");
    let (word, arg) = base.split_once('(').map_or((base, None), |(w, a)| (w, a.strip_suffix(')')));
    if base.contains('(') && arg.is_none() || !arg.is_none_or(plain) || !plain(word) || !word.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return mm_word(ty.split('(').next().unwrap_or(ty));
    }
    mm_word(word).filter(|w| w == word).map(|_| ty.to_owned())
}

struct MmField {
    ty: String,
    name: String,
    /// What the grammar could not take, then the note.
    comment: Vec<String>,
    renamed: bool,
}

fn mm_fields(n: &Node) -> Vec<MmField> {
    let mut out: Vec<MmField> = Vec::new();
    for (k, f) in n.fields.iter().enumerate() {
        let mut comment: Vec<String> = Vec::new();
        let mut name = mm_word(&f.name).unwrap_or_else(|| format!("field_{}", k + 1));
        while out.iter().any(|o| o.name == name) {
            name.push('_');
        }
        let renamed = name != f.name;
        if renamed {
            comment.push(f.name.clone());
        }
        // a type is required: `_` stands for "not given"
        let ty = mm_type(&f.ty).unwrap_or_else(|| "_".to_owned());
        if !f.ty.is_empty() && ty != f.ty && ty != f.ty.replace(' ', "_") {
            comment.push(f.ty.clone());
        }
        if !f.note.is_empty() {
            comment.push(f.note.clone());
        }
        out.push(MmField { ty, name, comment, renamed });
    }
    out
}

/// The first field that Mermaid gets under another name: `(entity id, name, name in Mermaid)`.
pub(super) fn first_renamed(m: &Model) -> Option<(String, String, String)> {
    m.nodes.iter().find_map(|n| {
        let k = mm_fields(n).into_iter().zip(&n.fields).find(|(mm, _)| mm.renamed)?;
        Some((n.id.clone(), k.1.name.clone(), k.0.name))
    })
}

pub(super) fn mermaid_lines(m: &Model) -> Vec<String> {
    let mut out = Vec::new();
    for (i, n) in m.nodes.iter().enumerate() {
        let id = mm_id(m, i);
        let name = if n.label == id { id } else { format!("{id}[{}]", mm_quoted(&n.label)) };
        if n.fields.is_empty() {
            out.push(format!("    {name}"));
            continue;
        }
        out.push(format!("    {name} {{"));
        for (f, mm) in n.fields.iter().zip(mm_fields(n)) {
            let key = if f.key.is_empty() { String::new() } else { format!(" {}", f.key) };
            let note = if mm.comment.is_empty() { String::new() } else { format!(" {}", mm_quoted(&mm.comment.join(", "))) };
            out.push(format!("        {} {}{key}{note}", mm.ty, mm.name));
        }
        out.push("    }".to_owned());
    }
    for e in &m.edges {
        let Some((a, b)) = e.card else { continue };
        let left = match a {
            Card::One => "||",
            Card::ZeroOne => "|o",
            Card::OneMany => "}|",
            Card::ZeroMany => "}o",
        };
        let right = match b {
            Card::One => "||",
            Card::ZeroOne => "o|",
            Card::OneMany => "|{",
            Card::ZeroMany => "o{",
        };
        let line = if e.style == "dashed" { ".." } else { "--" };
        out.push(format!("    {} {left}{line}{right} {} : {}", mm_id(m, e.from), mm_id(m, e.to), mm_quoted(&e.label)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> (Option<Model>, Vec<String>, Vec<String>) {
        let (m, p, w) = build(&pyjson::loads(src).expect("json"));
        (m, p.iter().map(Problem::line).collect(), w.iter().map(|x| x.code.to_owned()).collect())
    }

    fn model(src: &str) -> Model {
        let (m, p, _) = run(src);
        assert!(p.is_empty(), "{p:?}");
        m.expect("model")
    }

    /// One entity with the given field list and a second one; one relation with the given extra keys.
    fn pair(fields: &str, edge: &str) -> String {
        format!(
            r#"{{"type":"er","nodes":[{{"id":"a","fields":{fields}}},{{"id":"b","label":"B"}}],"edges":[{{"from":"a","to":"b"{edge}}}]}}"#
        )
    }

    fn first_problem(src: &str) -> String {
        run(src).1.first().cloned().unwrap_or_default()
    }

    #[test]
    fn example_builds_every_output() {
        let m = model(EXAMPLE_ER);
        assert_eq!((m.nodes.len(), m.edges.len()), (4, 3));
        assert!(render::render_svg(&m).contains("order_item"));
        assert!(render::render_mermaid(&m, false).contains("    orders ||--|{ order_item : \"contains\""));
        let d = render::render_drawio(&m);
        assert!(d.contains("startArrow=ERmandOne;") && d.contains("endArrow=ERoneToMany;") && d.contains("endArrow=ERzeroToMany;"));
        assert!(d.contains("shape=table;") && d.contains("parent=\"n_orders_r1\""));
    }

    #[test]
    fn cardinality_forms() {
        for (s, want) in [
            ("1:N", Some((Card::One, Card::ZeroMany))),
            ("n:m", Some((Card::ZeroMany, Card::ZeroMany))),
            ("0..1 : 1..*", Some((Card::ZeroOne, Card::OneMany))),
            ("1:0..N", Some((Card::One, Card::ZeroMany))),
            ("1-N", None),
            ("1:2", None),
            ("1", None),
        ] {
            let mut p = Vec::new();
            assert_eq!(read_card(Some(&Value::from(s)), "edges[0]", &mut p), want, "{s}");
            assert_eq!(p.is_empty(), want.is_some(), "{s}");
        }
        assert!(first_problem(&pair("[]", "")).starts_with("S03 edges[0]: \"card\" is missing. Fix: write \"<from end>:<to end>\""));
    }

    #[test]
    fn field_problems_name_the_place_and_the_fix() {
        let card = r#","card":"1:N""#;
        let list = |n: usize| format!("[{}]", (0..n).map(|k| format!(r#"{{"name":"c{k}"}}"#)).collect::<Vec<_>>().join(","));
        assert!(run(&pair(&list(12), card)).1.is_empty());
        assert!(first_problem(&pair(&list(13), card)).contains("S06 node \"a\": 13 fields (max 12). Fix: list only the key columns"));
        assert!(first_problem(&pair(r#"["id"]"#, card)).starts_with("S03 node \"a\" fields[0]: a field must be an object."));
        assert!(first_problem(&pair(r#"[{"name":"id","key":"primary"}]"#, card)).contains("key is 'primary'. Fix: use \"PK\""));
        assert!(first_problem(&pair(r#"[{"name":"id"},{"name":"id"}]"#, card)).starts_with("S05 node \"a\" fields[1]"));
        assert!(first_problem(&pair(r#"[{"type":"int"}]"#, card)).contains("the field has no name."));
        assert!(first_problem(&pair(r#"[{"name":"id","comment":"x"}]"#, card)).contains("write \"note\" instead;"));
        assert!(first_problem(&pair(r#"[{"name":"id","pk":true}]"#, card)).contains("write \"key\": \"PK\" instead;"));
        let items = r#"{"type":"er","nodes":[{"id":"a","items":["id"]}]}"#;
        assert_eq!(run(items).1, ["S02 nodes[0]: unknown key \"items\". Fix: write \"fields\" instead; allowed keys: id, label, fields, tone, shape."]);
    }

    #[test]
    fn keys_in_any_usual_form() {
        for (v, want) in [(r#""PK""#, Some("PK")), (r#""fk, pk""#, Some("PK, FK")), (r#"["PK","FK"]"#, Some("PK, FK")), ("null", Some("")), ("true", None)] {
            assert_eq!(read_key(&pyjson::loads(v).expect("json")).as_deref(), want, "{v}");
        }
    }

    #[test]
    fn mermaid_words() {
        assert_eq!(mm_word("Số lượng").as_deref(), Some("So_luong"));
        assert_eq!(mm_word("Đơn giá").as_deref(), Some("Don_gia"));
        assert_eq!(mm_word("合計"), None);
        assert_eq!(mm_word("1st").as_deref(), Some("_1st"));
        assert_eq!(mm_word("pk").as_deref(), Some("pk_"));
        assert_eq!(mm_word("order_id").as_deref(), Some("order_id"));
        assert_eq!(mm_type("varchar(20)").as_deref(), Some("varchar(20)"));
        assert_eq!(mm_type("int[]").as_deref(), Some("int[]"));
        assert_eq!(mm_type("decimal(10,2)").as_deref(), Some("decimal"));
        assert_eq!(mm_type("double precision").as_deref(), Some("double_precision"));
        assert_eq!(mm_type("数値"), None);
    }

    #[test]
    fn mermaid_keeps_the_real_names() {
        let m = model(
            r#"{"type":"er","nodes":[{"id":"class","label":"受注 50%","fields":[{"name":"合計","type":"decimal(10,2)","note":"税込"},{"name":"id","type":"int","key":"PK"}]},{"id":"to"}],
            "edges":[{"from":"class","to":"to","card":"0..1:N","style":"dashed"},{"from":"to","to":"to","card":"1..N:0..1","label":"a \"b\""}]}"#,
        );
        assert_eq!(
            mermaid_lines(&m),
            [
                "    class_[\"受注 50#37;\"] {",
                "        decimal field_1 \"合計, decimal(10,2), 税込\"",
                "        int id PK",
                "    }",
                "    to_[\"to\"]",
                "    class_ |o..o{ to_ : \"\"",
                "    to_ }|--o| to_ : \"a #quot;b#quot;\"",
            ]
        );
        let (_, _, warnings) = run(r#"{"type":"er","nodes":[{"id":"a","fields":[{"name":"合計"}]}]}"#);
        assert_eq!(warnings, ["W04"]);
        assert!(run(EXAMPLE_ER).2.is_empty());
    }

    #[test]
    fn ends_stay_outside_and_apart() {
        // loop of three, two relations between the same entities, a self relation; both directions
        for dir in ["LR", "TB"] {
            let m = model(&format!(
                r#"{{"type":"er","direction":"{dir}","nodes":[{{"id":"a"}},{{"id":"b"}},{{"id":"c"}}],"edges":[
                {{"from":"a","to":"b","card":"1:N","label":"ships to"}},{{"from":"a","to":"b","card":"0..1:N","label":"bills to"}},
                {{"from":"b","to":"c","card":"1:1..N"}},{{"from":"c","to":"a","card":"N:1"}},{{"from":"b","to":"b","card":"0..1:N"}}]}}"#
            ));
            let ends = end_boxes(&m);
            assert_eq!(ends.len(), 10);
            let hit = |a: B, b: B| a.0 < b.0 + b.2 - 0.1 && b.0 < a.0 + a.2 - 0.1 && a.1 < b.1 + b.3 - 0.1 && b.1 < a.1 + a.3 - 0.1;
            for (i, e) in ends.iter().enumerate() {
                assert!((0..3).all(|n| !hit(*e, node_box(&m, n))), "{dir}: end {i} inside a box");
                assert!(ends.iter().skip(i + 1).all(|o| !hit(*e, *o)), "{dir}: end {i} touches another end");
            }
            // the edge that closes the loop keeps its own direction and cardinality
            let back = m.edges.get(3).expect("edge");
            assert_eq!((m.id(back.from), m.id(back.to), back.card), ("c", "a", Some((Card::ZeroMany, Card::One))));
            let (first, c) = (back.points.first().copied().expect("point"), node_box(&m, 2));
            assert!(first.0 >= c.0 - 0.6 && first.0 <= c.0 + c.2 + 0.6 && first.1 >= c.1 - 0.6 && first.1 <= c.1 + c.3 + 0.6);
        }
    }

    #[test]
    fn spots_keep_order_and_gap() {
        assert_eq!(spots(&[100.0, 200.0], 150.0, 100.0, 40.0), [100.0, 200.0]);
        assert_eq!(spots(&[150.0, 150.0], 150.0, 100.0, 40.0), [130.0, 170.0]);
        assert_eq!(spots(&[0.0, 0.0], 150.0, 24.0, 40.0), [138.0, 162.0]);
        assert_eq!(spots(&[10.0], 150.0, 24.0, 40.0), [138.0]);
    }

    #[test]
    fn lanes_without_crossing() {
        // three lines going up: the topmost must turn first
        let mut runs = vec![(30.0, 3.0, 2, 0), (20.0, 2.0, 1, 0), (10.0, 1.0, 0, 0)];
        order_lanes(&mut runs);
        assert_eq!(runs.iter().map(|r| r.2).collect::<Vec<_>>(), [0, 1, 2]);
    }
}
