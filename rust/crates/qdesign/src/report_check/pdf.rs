//! The PDF side of report_check.py: objects, fonts, missing glyphs, and text outside its page or clip box.
//! The Python byte patterns are written as small scanners over `&[u8]` (`qlib::re` works on text only).
//! Font names and the Japanese font check are in `fonts.rs`, image resolution in `images.rs`.

use super::{fonts, images};
use qlib::text;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read;

/// `(FAIL?, rule, message)`
pub type Finding = (bool, &'static str, String);

const STANDARD14: [&str; 5] = ["Times-", "Helvetica", "Courier", "Symbol", "ZapfDingbats"];
/// Points.
const TOLERANCE: f64 = 1.0;
pub(super) const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
const NO_CLIP: Rect = (-1e9, -1e9, 1e9, 1e9);

pub(super) type Matrix = [f64; 6];
/// left, bottom, right, top
type Rect = (f64, f64, f64, f64);

// ---------------------------------------------------------------------------------------------- byte scanning
pub(super) fn at(b: &[u8], i: usize) -> Option<u8> {
    b.get(i).copied()
}

pub(super) fn from(b: &[u8], i: usize) -> &[u8] {
    b.get(i..).unwrap_or(&[])
}

pub(super) fn cut(b: &[u8], start: usize, end: usize) -> &[u8] {
    b.get(start..end.min(b.len())).unwrap_or(&[])
}

/// `\s` of a bytes pattern.
pub(super) fn ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t'..=b'\r')
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// The offset after the run of bytes from `i` that satisfy `f`.
pub(super) fn skip(b: &[u8], i: usize, f: impl Fn(u8) -> bool) -> usize {
    i + from(b, i).iter().take_while(|c| f(**c)).count()
}

pub(super) fn find(b: &[u8], what: &[u8], start: usize) -> Option<usize> {
    let first = *what.first()?;
    let mut i = start;
    loop {
        i += from(b, i).iter().position(|c| *c == first)?;
        if from(b, i).starts_with(what) {
            return Some(i);
        }
        i += 1;
    }
}

/// The offsets after `key\s*`, for every `key`.
pub(super) fn after_key<'a>(b: &'a [u8], key: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let mut i = 0;
    std::iter::from_fn(move || {
        let p = find(b, key, i)? + key.len();
        i = p;
        Some(skip(b, p, ws))
    })
}

/// `/Type\s*<value>`; `end` = not followed by a word character.
pub(super) fn has_type(b: &[u8], value: &[u8], end: bool) -> bool {
    count_type(b, value, end).next().is_some()
}

fn count_type<'a>(b: &'a [u8], value: &'a [u8], end: bool) -> impl Iterator<Item = usize> + 'a {
    after_key(b, b"/Type")
        .filter(move |i| from(b, *i).starts_with(value) && !(end && at(b, i + value.len()).is_some_and(word)))
}

pub fn is_page(b: &[u8]) -> bool {
    has_type(b, b"/Page", true)
}

pub(super) fn number(b: &[u8]) -> Option<u64> {
    std::str::from_utf8(b).ok()?.parse().ok()
}

fn float(b: &[u8]) -> Option<f64> {
    std::str::from_utf8(b).ok().and_then(text::py_float)
}

/// `(\d+)\s+\d+\s+R` at `i`: the number and the offset after it.
pub(super) fn ref_at(b: &[u8], i: usize) -> Option<(u64, usize)> {
    let digits = |i: usize| Some(skip(b, i, |c| c.is_ascii_digit())).filter(|e| *e > i);
    let space = |i: usize| Some(skip(b, i, ws)).filter(|e| *e > i);
    let end = digits(i)?;
    let r = space(digits(space(end)?)?)?;
    (at(b, r) == Some(b'R')).then_some(())?;
    Some((number(cut(b, i, end))?, r + 1))
}

/// Every `(\d+)\s+\d+\s+R`.
fn refs(b: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        i = skip(b, i, |c| !c.is_ascii_digit());
        match ref_at(b, i) {
            Some((n, end)) => {
                out.push(n);
                i = end;
            }
            None => i = skip(b, i, |c| c.is_ascii_digit()),
        }
    }
    out
}

/// `key\s+(\d+)\s+\d+\s+R`: the first one.
pub fn key_ref(b: &[u8], key: &[u8]) -> Option<u64> {
    after_key(b, key).find_map(|i| if at(b, i.checked_sub(1)?).is_some_and(ws) { ref_at(b, i) } else { None }).map(|r| r.0)
}

/// `key\s*\[([^\]]*)\]`: the first one.
pub(super) fn key_array<'a>(b: &'a [u8], key: &'a [u8]) -> Option<&'a [u8]> {
    after_key(b, key).find_map(|i| if at(b, i) == Some(b'[') { until(b, i + 1, b']') } else { None })
}

/// The bytes from `i` up to the next `end`.
fn until(b: &[u8], i: usize, end: u8) -> Option<&[u8]> {
    let n = from(b, i).iter().position(|c| *c == end)?;
    b.get(i..i + n)
}

fn split_ws(b: &[u8]) -> impl Iterator<Item = &[u8]> {
    b.split(|c| ws(*c)).filter(|w| !w.is_empty())
}

// ---------------------------------------------------------------------------------------------- objects
/// `{object number: body}` in file order; a number given twice keeps its place and takes the last body.
pub struct Objects {
    list: Vec<(u64, Vec<u8>)>,
    index: HashMap<u64, usize>,
}

impl Objects {
    pub fn get(&self, n: u64) -> Option<&[u8]> {
        self.index.get(&n).and_then(|i| self.list.get(*i)).map(|(_, b)| b.as_slice())
    }

    pub(super) fn body(&self, n: u64) -> &[u8] {
        self.get(n).unwrap_or(&[])
    }

    pub fn iter(&self) -> impl Iterator<Item = (u64, &[u8])> {
        self.list.iter().map(|(n, b)| (*n, b.as_slice()))
    }

    fn set(&mut self, n: u64, body: Vec<u8>, replace: bool) {
        match self.index.get(&n).and_then(|i| self.list.get_mut(*i)) {
            Some(slot) => {
                if replace {
                    slot.1 = body;
                }
            }
            None => {
                self.index.insert(n, self.list.len());
                self.list.push((n, body));
            }
        }
    }
}

/// The object number of `<n> <gen> obj`, read backwards from the `obj` at `i` and not before `floor`.
fn object_number(b: &[u8], floor: usize, i: usize) -> Option<u64> {
    let back = |end: usize, f: fn(u8) -> bool| {
        let n = cut(b, floor, end).iter().rev().take_while(|c| f(**c)).count();
        if n == 0 { None } else { Some(end - n) }
    };
    let digit = |c: u8| c.is_ascii_digit();
    let end = back(back(back(i, ws)?, digit)?, ws)?;
    number(cut(b, back(end, digit)?, end))
}

/// All objects; those inside compressed object streams are added too.
pub fn objects(data: &[u8]) -> Objects {
    let mut objs = Objects { list: Vec::new(), index: HashMap::new() };
    let (mut floor, mut i) = (0, 0);
    while let Some(p) = find(data, b"obj", i) {
        i = p + 3;
        if at(data, i).is_some_and(word) {
            continue;
        }
        let Some(n) = object_number(data, floor, p) else { continue };
        let mut e = i;
        let end = loop {
            match find(data, b"endobj", e) {
                Some(x) if at(data, x.saturating_sub(1)).is_some_and(word) => e = x + 1,
                x => break x,
            }
        };
        let Some(end) = end else { break };
        objs.set(n, cut(data, i, end).to_vec(), true);
        i = end + 6;
        floor = i;
    }
    let packed: Vec<Vec<u8>> =
        objs.list.iter().filter(|(_, b)| has_type(b, b"/ObjStm", false)).map(|(_, b)| b.clone()).collect();
    for body in packed {
        let raw = stream(&body);
        let first = after_key(&body, b"/First")
            .find_map(|i| number(cut(&body, i, skip(&body, i, |c| c.is_ascii_digit()))))
            .and_then(|n| usize::try_from(n).ok());
        let Some(first) = first.filter(|_| !raw.is_empty()) else { continue };
        let head: Vec<usize> = split_ws(cut(&raw, 0, first)).map_while(|w| usize::try_from(number(w)?).ok()).collect();
        let pairs = head.as_chunks::<2>().0;
        for (k, [n, off]) in pairs.iter().enumerate() {
            let end = pairs.get(k + 1).map_or(raw.len(), |p| first.saturating_add(p[1]));
            let start = first.saturating_add(*off);
            objs.set(u64::try_from(*n).unwrap_or(u64::MAX), cut(&raw, start, end).to_vec(), false);
        }
    }
    objs
}

/// The decoded stream of an object; empty when there is none or it cannot be read.
pub(super) fn stream(body: &[u8]) -> Vec<u8> {
    let mut i = 0;
    while let Some(p) = find(body, b"stream", i) {
        i = p + 1;
        let eol = match (at(body, p + 6), at(body, p + 7)) {
            (Some(b'\n'), _) => 1,
            (Some(b'\r'), Some(b'\n')) => 2,
            _ => continue,
        };
        let start = p + 6 + eol;
        let Some(mut end) = find(body, b"endstream", start) else { return Vec::new() };
        let raw = cut(body, start, end);
        end -= if raw.ends_with(b"\r\n") { 2 } else { usize::from(raw.ends_with(b"\n") || raw.ends_with(b"\r")) };
        let raw = cut(body, start, end);
        if find(cut(body, 0, p), b"/FlateDecode", 0).is_none() {
            return raw.to_vec();
        }
        let mut out = Vec::new();
        return match flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out) {
            Ok(_) => out,
            Err(_) => Vec::new(),
        };
    }
    Vec::new()
}

/// `/Key (text)` or `/Key <hex>` holds something.
fn has_string(b: &[u8], key: &[u8]) -> bool {
    let literal = after_key(b, key).filter(|i| at(b, *i) == Some(b'(')).find_map(|i| {
        let s = from(b, i + 1);
        let end = (0..s.len()).find(|k| at(s, *k) == Some(b')') && (*k == 0 || at(s, k - 1) != Some(b'\\')))?;
        Some(!cut(s, 0, end).iter().all(|c| ws(*c)))
    });
    literal.unwrap_or_else(|| {
        let mut hex = after_key(b, key).filter(|i| at(b, *i) == Some(b'<')).filter_map(|i| {
            let end = skip(b, i + 1, |c| c.is_ascii_hexdigit() || ws(c));
            (at(b, end) == Some(b'>')).then(|| cut(b, i + 1, end).iter().any(|c| !ws(*c)))
        });
        hex.next().unwrap_or(false)
    })
}

// ---------------------------------------------------------------------------------------------- P08
/// `a` then `b`, as affine matrices `[a b c d e f]` (PDF order).
pub(super) fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let ([a0, a1, a2, a3, a4, a5], [b0, b1, b2, b3, b4, b5]) = (*a, *b);
    [
        a0 * b0 + a1 * b2,
        a0 * b1 + a1 * b3,
        a2 * b0 + a3 * b2,
        a2 * b1 + a3 * b3,
        a4 * b0 + a5 * b2 + b4,
        a4 * b1 + a5 * b3 + b5,
    ]
}

fn apply(m: &Matrix, x: f64, y: f64) -> (f64, f64) {
    let [a, b, c, d, e, f] = *m;
    (a * x + c * y + e, b * x + d * y + f)
}

fn rect(m: &Matrix, x: f64, y: f64, w: f64, h: f64) -> Rect {
    let corners = [(x + w, y), (x, y + h), (x + w, y + h)].map(|(x, y)| apply(m, x, y));
    let (x0, y0) = apply(m, x, y);
    corners.iter().fold((x0, y0, x0, y0), |r, (x, y)| (r.0.min(*x), r.1.min(*y), r.2.max(*x), r.3.max(*y)))
}

fn intersect(a: Rect, b: Rect) -> Rect {
    (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))
}

fn outside(r: Rect, x: f64, y: f64) -> bool {
    x < r.0 - TOLERANCE || x > r.2 + TOLERANCE || y < r.1 - TOLERANCE || y > r.3 + TOLERANCE
}

pub(super) enum Tok<'a> {
    Num(f64),
    Name(&'a [u8]),
    Op(&'a [u8]),
    Other,
}

/// The end of a literal string that starts at `i` (one level of nesting), or `None`.
fn literal_end(b: &[u8], i: usize) -> Option<usize> {
    let (mut k, mut depth) = (i + 1, 1);
    loop {
        match at(b, k)? {
            b'\\' => {
                at(b, k + 1)?;
                k += 1;
            }
            b'(' if depth == 2 => return None,
            b'(' => depth = 2,
            b')' if depth == 1 => return Some(k + 1),
            b')' => depth = 1,
            _ => {}
        }
        k += 1;
    }
}

/// `[-+]?(?:\d+\.?\d*|\.\d+)` at `i`: its end.
fn num_end(b: &[u8], i: usize) -> Option<usize> {
    let digit = |c: u8| c.is_ascii_digit();
    let start = if matches!(at(b, i), Some(b'-' | b'+')) { i + 1 } else { i };
    let whole = skip(b, start, digit);
    let dot = at(b, whole) == Some(b'.');
    let end = if dot { skip(b, whole + 1, digit) } else { whole };
    (whole > start || end > whole + 1).then_some(end)
}

/// The next token from `i` and its end; bytes that start no token are passed over.
pub(super) fn next_token(b: &[u8], mut i: usize) -> Option<(Tok<'_>, usize)> {
    loop {
        let c = at(b, i)?;
        let found = match c {
            b'(' => literal_end(b, i).map(|e| (Tok::Other, e)),
            b'<' | b'>' => {
                let hex = skip(b, i + 1, |c| c.is_ascii_hexdigit() || ws(c));
                if c == b'<' && at(b, hex) == Some(b'>') {
                    Some((Tok::Other, hex + 1))
                } else if at(b, i + 1) == Some(c) {
                    Some((Tok::Other, i + 2))
                } else {
                    None
                }
            }
            b'[' | b']' => Some((Tok::Other, i + 1)),
            b'/' => {
                let e = skip(b, i + 1, |c| !ws(c) && !b"/[]()<>{}%".contains(&c));
                Some((Tok::Name(cut(b, i + 1, e)), e))
            }
            b'%' => Some((Tok::Other, skip(b, i, |c| c != b'\r' && c != b'\n'))),
            b'-' | b'+' | b'.' | b'0'..=b'9' => {
                num_end(b, i).map(|e| (Tok::Num(float(cut(b, i, e)).unwrap_or(0.0)), e))
            }
            _ => {
                let mut e = skip(b, i, |c| c.is_ascii_alphabetic() || matches!(c, b'\'' | b'"' | b'*'));
                if e > i {
                    e += usize::from(at(b, e).is_some_and(|c| c.is_ascii_digit()));
                    e += usize::from(at(b, e) == Some(b'*'));
                    Some((Tok::Op(cut(b, i, e)), e))
                } else {
                    None
                }
            }
        };
        match found {
            Some(x) => return Some(x),
            None => i += 1,
        }
    }
}

type Forms = HashMap<Vec<u8>, (Vec<u8>, Matrix)>;

/// `(x, y, clip box)` of every text-showing operator: the text origin in page space with the clip in force
/// (rectangles of `re W n` only; any other clip path counts as no clip). Forms drawn with `Do` are followed 3 deep.
fn text_positions(content: &[u8], page: Rect, forms: &Forms, depth: usize) -> Vec<(f64, f64, Rect)> {
    let mut out = Vec::new();
    let (mut ctm, mut clip) = (IDENTITY, page);
    let mut stack = Vec::new();
    let (mut tm, mut tlm) = (IDENTITY, IDENTITY);
    let mut leading = 0.0;
    let mut nums: Vec<f64> = Vec::new();
    let (mut path, mut pending) = (None, false);
    let mut name: &[u8] = &[];
    let mut i = 0;
    while let Some((tok, end)) = next_token(content, i) {
        i = end;
        let op = match tok {
            Tok::Num(n) => {
                nums.push(n);
                continue;
            }
            Tok::Name(n) => {
                name = n;
                continue;
            }
            Tok::Other => continue,
            Tok::Op(op) => op,
        };
        let six = nums.last_chunk::<6>();
        let down = |by: f64, tlm: &Matrix| mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -by], tlm);
        match op {
            b"q" => stack.push((ctm, clip)),
            b"Q" => {
                if let Some(s) = stack.pop() {
                    (ctm, clip) = s;
                }
            }
            b"cm" => {
                if let Some(m) = six {
                    ctm = mul(m, &ctm);
                }
            }
            b"re" => {
                if let Some([x, y, w, h]) = nums.last_chunk::<4>() {
                    path = Some(rect(&ctm, *x, *y, *w, *h));
                }
            }
            b"W" | b"W*" => pending = true,
            b"n" | b"f" | b"f*" | b"S" | b"B" | b"B*" | b"b" | b"b*" | b"s" | b"F" => {
                if let Some(r) = path.take().filter(|_| pending) {
                    clip = intersect(clip, r);
                }
                pending = false;
            }
            b"BT" => (tm, tlm) = (IDENTITY, IDENTITY),
            b"Tm" => {
                if let Some(m) = six {
                    (tm, tlm) = (*m, *m);
                }
            }
            b"Td" | b"TD" => {
                if let Some([x, y]) = nums.last_chunk::<2>() {
                    if op == b"TD" {
                        leading = -y;
                    }
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, *x, *y], &tlm);
                    tm = tlm;
                }
            }
            b"TL" => leading = nums.last().copied().unwrap_or(leading),
            b"T*" => {
                tlm = down(leading, &tlm);
                tm = tlm;
            }
            b"Tj" | b"TJ" | b"'" | b"\"" => {
                if matches!(op, b"'" | b"\"") {
                    tlm = down(leading, &tlm);
                    tm = tlm;
                }
                let (x, y) = apply(&mul(&tm, &ctm), 0.0, 0.0);
                out.push((x, y, clip));
            }
            b"Do" if depth < 3 => {
                if let Some((body, matrix)) = forms.get(name) {
                    let m = mul(matrix, &ctm);
                    for (x, y, c) in text_positions(body, NO_CLIP, forms, depth + 1) {
                        let (x, y) = apply(&m, x, y);
                        let c = if c.0 < -1e8 {
                            clip
                        } else {
                            intersect(clip, rect(&m, c.0, c.1, c.2 - c.0, c.3 - c.1))
                        };
                        out.push((x, y, c));
                    }
                }
            }
            _ => {}
        }
        nums.clear();
    }
    out
}

/// The numbers of the first `/MediaBox [a b c d]`.
pub fn media_box(b: &[u8]) -> Option<[f64; 4]> {
    let boxes = after_key(b, b"/MediaBox").filter(|i| at(b, *i) == Some(b'[')).filter_map(|i| until(b, i + 1, b']'));
    let four = |a: &[u8]| {
        let v: Vec<f64> = split_ws(a).map(float).collect::<Option<_>>()?;
        <[f64; 4]>::try_from(v).ok()
    };
    boxes.filter_map(four).next()
}

fn page_box(objs: &Objects, n: u64) -> Option<Rect> {
    let mut body = objs.body(n);
    let mut seen = HashSet::new();
    loop {
        if let Some([x0, y0, x1, y1]) = media_box(body) {
            return Some((x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)));
        }
        let parent = key_ref(body, b"/Parent").filter(|p| seen.insert(*p))?;
        body = objs.body(parent);
    }
}

/// `(name, object number)` of the XObjects in the /Resources of a page or form (direct or referenced).
pub(super) fn xobjects<'a>(objs: &'a Objects, body: &'a [u8]) -> Vec<(&'a [u8], u64)> {
    let res = key_ref(body, b"/Resources").map_or(body, |n| objs.body(n));
    let table = after_key(res, b"/XObject").find_map(|i| {
        if let Some((n, _)) = ref_at(res, i) {
            return Some(objs.body(n));
        }
        let start = from(res, i).starts_with(b"<<").then_some(i + 2)?;
        find(res, b">>", start).map(|end| cut(res, start, end))
    });
    let table = table.unwrap_or(&[]);
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(p) = find(table, b"/", i) {
        i = p + 1;
        let end = skip(table, i, |c| !ws(c) && !b"/<>[]()".contains(&c));
        let gap = skip(table, end, ws);
        let Some((n, after)) = ref_at(table, gap).filter(|_| end > i && gap > end) else { continue };
        out.push((cut(table, i, end), n));
        i = after;
    }
    out
}

pub(super) fn is_subtype(obj: &[u8], value: &[u8]) -> bool {
    after_key(obj, b"/Subtype").any(|i| from(obj, i).starts_with(value))
}

pub(super) fn form_matrix(obj: &[u8]) -> Matrix {
    let numbers = key_array(obj, b"/Matrix").and_then(|a| split_ws(a).map(float).collect::<Option<Vec<f64>>>());
    numbers.and_then(|v| Matrix::try_from(v).ok()).unwrap_or(IDENTITY)
}

/// `{name: (content, matrix)}` of the Form XObjects a page names in its /Resources.
fn page_forms(objs: &Objects, body: &[u8]) -> Forms {
    let all = xobjects(objs, body).into_iter().map(|(name, n)| (name, objs.body(n)));
    let forms = all.filter(|(_, obj)| is_subtype(obj, b"/Form"));
    forms.map(|(name, obj)| (name.to_vec(), (stream(obj), form_matrix(obj)))).collect()
}

/// The content streams of a page, joined.
pub(super) fn page_content(objs: &Objects, body: &[u8]) -> Vec<u8> {
    let mut content = Vec::new();
    for part in contents(body) {
        content.extend(stream(objs.body(part)));
        content.push(b'\n');
    }
    content
}

/// The object numbers of every `/Contents [..]` or `/Contents n g R` of a page.
fn contents(body: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    for i in after_key(body, b"/Contents") {
        if let Some(list) = Some(i).filter(|i| at(body, *i) == Some(b'[')).and_then(|i| until(body, i + 1, b']')) {
            out.extend(refs(list));
        } else if let Some((n, _)) = ref_at(body, i) {
            out.push(n);
        }
    }
    out
}

/// Page object numbers in reading order; by number when the page tree cannot be read.
pub(super) fn page_order(objs: &Objects) -> Vec<u64> {
    let mut order = page_tree(objs);
    if order.is_empty() {
        order = objs.iter().filter(|(_, b)| is_page(b)).map(|(n, _)| n).collect();
        order.sort_unstable();
    }
    order
}

fn page_tree(objs: &Objects) -> Vec<u64> {
    let mut order = Vec::new();
    let Some(root) = key_ref(catalog(objs), b"/Pages") else { return order };
    let mut seen = HashSet::new();
    let mut todo = vec![root];
    while let Some(n) = todo.pop() {
        if seen.len() > 100_000 || !seen.insert(n) {
            continue;
        }
        let body = objs.body(n);
        if is_page(body) {
            order.push(n);
        } else {
            todo.extend(refs(key_array(body, b"/Kids").unwrap_or(&[])).into_iter().rev());
        }
    }
    order
}

pub(super) fn catalog(objs: &Objects) -> &[u8] {
    objs.iter().map(|(_, b)| b).find(|b| has_type(b, b"/Catalog", false)).unwrap_or(&[])
}

/// `(page number from 1, outside the page?, count)`: text that starts outside its page or outside its clip box.
fn overflow(objs: &Objects) -> Vec<(usize, bool, usize)> {
    let mut found = Vec::new();
    for (i, n) in page_order(objs).into_iter().enumerate() {
        let body = objs.body(n);
        let Some(page) = page_box(objs, n) else { continue };
        let content = page_content(objs, body);
        let (mut off_page, mut off_clip) = (0, 0);
        for (x, y, clip) in text_positions(&content, page, &page_forms(objs, body), 0) {
            if outside(page, x, y) {
                off_page += 1;
            } else if outside(clip, x, y) || clip.0 > clip.2 || clip.1 > clip.3 {
                off_clip += 1;
            }
        }
        found.extend([(i + 1, true, off_page), (i + 1, false, off_clip)].into_iter().filter(|f| f.2 > 0));
    }
    found
}

// ---------------------------------------------------------------------------------------------- P01-P07
/// Characters drawn with code 0 of a font in a content stream (`<0000…> Tj`, `[<0000…>] TJ`).
fn missing_glyphs(b: &[u8]) -> usize {
    let zeros = |hex: &[u8]| hex.as_chunks::<4>().0.iter().filter(|g| *g == b"0000").count();
    let hex_end = |b: &[u8], i: usize| skip(b, i, |c| c.is_ascii_hexdigit());
    let (mut n, mut i) = (0, 0);
    while let Some(c) = at(b, i) {
        i += 1;
        if c == b'<' {
            let end = hex_end(b, i);
            let op = skip(b, end + 1, ws);
            if end >= i + 4 && at(b, end) == Some(b'>') && from(b, op).starts_with(b"Tj") {
                n += zeros(cut(b, i, end));
                i = op + 2;
            }
        } else if c == b'['
            && let Some(list) = until(b, i, b']')
        {
            let op = skip(b, i + list.len() + 1, ws);
            if from(b, op).starts_with(b"TJ") {
                let mut k = 0;
                while let Some(p) = find(list, b"<", k) {
                    k = p + 1;
                    let end = hex_end(list, k);
                    if at(list, end) == Some(b'>') {
                        n += zeros(cut(list, k, end));
                    }
                }
                i = op + 2;
            }
        }
    }
    n
}

/// `(missing, standard)` font names without a font file.
fn fonts(objs: &Objects) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut missing, mut standard) = (BTreeSet::new(), BTreeSet::new());
    for (_, b) in objs.iter().filter(|(_, b)| has_type(b, b"/Font", true)) {
        let named = |key: &'static [u8], f: fn(u8) -> bool| {
            after_key(b, key).filter(|i| at(b, *i) == Some(b'/')).find_map(|i| {
                let end = skip(b, i + 1, f);
                if end > i + 1 { Some(cut(b, i + 1, end)) } else { None }
            })
        };
        let name: String = named(b"/BaseFont", |c| !ws(c) && !b"/<>[]()".contains(&c))
            .map_or("?".to_owned(), |n| n.iter().map(|c| char::from(*c)).collect());
        if matches!(named(b"/Subtype", word), Some(b"Type0" | b"Type3")) {
            continue;
        }
        let Some(desc) = key_ref(b, b"/FontDescriptor") else {
            let plain = name.rsplit('+').next().unwrap_or("");
            let known = STANDARD14.iter().any(|s| plain.starts_with(s));
            if known { &mut standard } else { &mut missing }.insert(name);
            continue;
        };
        let desc = objs.body(desc);
        if ![&b"/FontFile"[..], b"/FontFile2", b"/FontFile3"].iter().any(|k| key_ref(desc, k).is_some()) {
            missing.insert(name);
        }
    }
    (missing, standard)
}

/// Every finding of a PDF, and the text after `INFO <path>: ` when pages were found. `min_ppi`: see rule P10.
pub fn check(data: &[u8], pages_expected: i64, min_ppi: f64) -> (Vec<Finding>, Option<String>) {
    let mut out: Vec<Finding> = Vec::new();
    if !data.starts_with(b"%PDF-") {
        return (vec![(true, "P01", "not a PDF file".to_owned())], None);
    }
    if find(data, b"/Encrypt", 0).is_some() {
        return (vec![(false, "P01", "encrypted PDF: content checks skipped".to_owned())], None);
    }
    let objs = objects(data);
    let pages = objs.iter().filter(|(_, b)| is_page(b)).count();
    if pages == 0 {
        out.push((true, "P02", "no pages found".to_owned()));
    } else if pages_expected != 0 && i64::try_from(pages) != Ok(pages_expected) {
        out.push((false, "P02", format!("{pages} page(s), expected {pages_expected}")));
    }
    if !has_string(catalog(&objs), b"/Lang") {
        out.push((false, "P03", "no document language (/Lang): set <html lang> before printing".to_owned()));
    }
    if !objs.iter().any(|(_, b)| has_string(b, b"/Title")) {
        out.push((false, "P04", "no document title: set <title> before printing".to_owned()));
    }
    let (missing, standard) = fonts(&objs);
    for name in missing {
        out.push((true, "P05", format!("font {name} is not embedded: the PDF may look different elsewhere")));
    }
    for name in standard {
        out.push((false, "P05", format!("standard font {name} is not embedded (no Vietnamese / Japanese glyphs)")));
    }
    if find(data, b"/StructTreeRoot", 0).is_none() {
        out.push((false, "P06", "not a tagged PDF (no structure tree)".to_owned()));
    }
    let page_bodies = objs.iter().filter(|(_, b)| is_page(b));
    let notdef: usize = page_bodies.flat_map(|(_, b)| contents(b)).map(|n| missing_glyphs(&stream(objs.body(n)))).sum();
    if notdef > 0 {
        let m = format!(
            "{notdef} character(s) drawn with the missing glyph: they print as empty boxes (use a font that has them)"
        );
        out.push((true, "P07", m));
    }
    for (page, off_page, n) in overflow(&objs) {
        let what = if off_page {
            "the page: the text overflowed its box"
        } else {
            "their clip box: overflow hidden cut the text off"
        };
        let m = format!("page {page}: {n} text run(s) start outside {what} (shorten it, or make the box larger)");
        out.push((true, "P08", m));
    }
    let fonts = fonts::list(&objs);
    out.extend(fonts::wrong_for_japanese(&objs, &fonts).map(|m| (false, "P09", m)));
    out.extend(images::low_resolution(&objs, min_ppi).into_iter().map(|m| (false, "P10", m)));
    out.extend(fonts::private_codes(&fonts).map(|m| (false, "P11", m)));
    let info = format!("{pages} page(s), {}", fonts::summary(&fonts));
    (out, (pages > 0).then_some(info))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PDF: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R/Lang(vi)>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]\
        /MediaBox[0 0 100 100]>>endobj 3 0 obj<</Type/Page/Parent 2 0 R/Contents 4 0 R>>endobj 4 0 obj<<>>stream\n\
        q 0 0 50 50 re W n BT 10 10 Td (a(b)) Tj 60 0 Td [<0000>-3<00410000>] TJ 90 0 Td (x) ' ET Q\nendstream endobj";

    #[test]
    fn text_outside_page_and_clip_and_missing_glyphs() {
        let (found, info) = check(PDF, 1, 200.0);
        let rules: Vec<_> = found.iter().map(|f| (f.0, f.1)).collect();
        assert_eq!(rules, vec![(false, "P04"), (false, "P06"), (true, "P07"), (true, "P08"), (true, "P08")]);
        assert!(found[2].2.starts_with("2 character(s)"));
        assert!(found[3].2.contains("page 1: 1 text run(s) start outside the page"));
        assert_eq!(info.as_deref(), Some("1 page(s), 0 font(s)"));
    }

    #[test]
    fn a_pdf_with_no_readable_page_never_passes() {
        let cut = PDF.get(..60).unwrap_or(PDF);
        let stream: &[u8] = b"%PDF-1.5\n1 0 obj<</Type/ObjStm/N 1/First 4/Filter/FlateDecode>>stream\n\x78\x9c??\nendstream endobj";
        for data in [&b"%PDF-"[..], b"%PDF-1.4\n\x00\xff garbage", cut, stream, b"", b"<html>"] {
            let (found, info) = check(data, 0, 200.0);
            assert!(found.iter().any(|f| f.0), "{data:?}");
            assert_eq!(info, None);
        }
    }
}
