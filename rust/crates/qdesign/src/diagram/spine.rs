//! Layout of a flow from top to bottom: the main path stands in one straight column, a side exit stands beside its
//! step at the same height, and every other line runs on a lane outside. `layout::layered` stays for all other cases.

use super::layout::{dfs, drawn_crossings, seg_hits_box, simplify};
use super::*;

pub(super) const LINE_H: f64 = 1.25;
pub(super) const FONT_ROLE: f64 = 13.0;
const WRAP_MAIN: f64 = 300.0;
const WRAP_SIDE: f64 = 170.0;
/// How far the pointed ends of a decision reach beyond its text.
pub(super) const TIP: f64 = 16.0;
const LANE: f64 = 18.0;
const LANES: usize = 5;

type Cell = (i32, usize);

/// `wrap` with lines of about the same length: no single word is left for the last one.
fn wrap_even(s: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = wrap(s, size, width);
    if s.chars().any(text::east_asian_wide) {
        return lines; // even already, and broken between words
    }
    let mut narrow = width - 6.0;
    while lines.len() > 1 && narrow > 40.0 {
        let next = wrap(s, size, narrow);
        if next.len() > lines.len() || next.iter().any(|l| text_w(l, size) > narrow) {
            break;
        }
        lines = next;
        narrow -= 6.0;
    }
    lines
}

/// The narrowest wrap of an edge label with two lines at most.
fn wrap_label(label: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for width in [84.0, 110.0, 150.0, WRAP_PX] {
        lines = wrap_even(label, FONT_ROLE, width);
        if lines.len() <= LABEL_MAX_LINES {
            break;
        }
    }
    lines
}

fn size(n: &mut Node, width: f64) {
    n.lines = wrap_even(&n.label, FONT, width);
    let items: Vec<String> = n.items.iter().map(|i| format!("\u{2022} {i}")).collect();
    let text = n.lines.iter().map(|l| text_w(l, FONT) * if items.is_empty() { 1.0 } else { 1.06 }).fold(0.0, f64::max);
    // items stand 18 px from the left side
    let small = items.iter().map(|l| text_w(l, FONT_ITEM) + 8.0).chain(n.role.iter().map(|l| text_w(l, FONT_ROLE))).fold(0.0, f64::max);
    let content = body_height(n, LINE_H);
    let extra = match n.shape.as_str() {
        "decision" => 2.0 * TIP,
        "io" => 28.0,
        "start" | "end" => 14.0,
        _ => 0.0,
    };
    n.w = num::round0((text.max(small) + 24.0 + extra).max(96.0));
    n.h = num::round0((content + 11.0).max(30.0)) + if n.shape == "store" { 14.0 } else { 0.0 };
}

/// The main path: the longest way through the flow without its returns; an `end` node wins a tie.
fn main_path(m: &Model, back: &[bool]) -> Vec<usize> {
    let n = m.nodes.len();
    let shape = |x: usize| m.nodes.get(x).map_or("", |n| n.shape.as_str());
    let forward: Vec<(usize, usize)> =
        m.edges.iter().enumerate().filter(|(i, _)| !back.at(*i)).map(|(_, e)| (e.from, e.to)).collect();
    let mut best: Vec<usize> = (0..n).map(|x| if shape(x) == "end" { 15 } else { 10 }).collect();
    let mut next: Vec<Option<usize>> = vec![None; n];
    for _ in 0..n {
        for (a, b) in &forward {
            if best.at(*b) + 10 > best.at(*a) {
                let v = best.at(*b) + 10;
                put(&mut best, *a, v);
                put(&mut next, *a, Some(*b));
            }
        }
    }
    let roots = (0..n).filter(|x| !forward.iter().any(|(_, b)| b == x));
    let Some(root) = roots.max_by_key(|x| (shape(*x) == "start", best.at(*x), std::cmp::Reverse(*x))) else { return Vec::new() };
    let mut path = vec![root];
    while let Some(b) = next.get(path.last().copied().unwrap_or(0)).copied().flatten() {
        path.push(b);
    }
    path
}

/// A cell `(column, row)` per node; column 0 holds the main path. `None`: a part of the flow has no place.
fn cells(m: &Model, back: &[bool], path: &[usize]) -> Option<Vec<Cell>> {
    let n = m.nodes.len();
    let into = |x: usize| m.edges.iter().enumerate().filter(move |(i, e)| !back.at(*i) && e.to == x).map(|(_, e)| e.from);
    let out = |x: usize| m.edges.iter().enumerate().filter(move |(i, e)| !back.at(*i) && e.from == x).map(|(_, e)| e.to);
    let mut at: Vec<Option<Cell>> = vec![None; n];
    let free = |at: &[Option<Cell>], c: Cell| !at.contains(&Some(c));
    // nodes that can be placed now: every step before them stands, or they only feed a step that does
    let ready = |at: &[Option<Cell>], s: usize| -> Vec<usize> {
        let placed = |x: usize| x == s || at.at(x).is_some();
        (0..n)
            .filter(|x| at.at(*x).is_none() && !path.contains(x))
            .filter(|x| if into(*x).next().is_some() { into(*x).all(placed) } else { out(*x).any(placed) })
            .collect()
    };
    let mut row = 0;
    for (k, &s) in path.iter().enumerate() {
        if k > 0 {
            row += 1;
        }
        let kids = ready(&at, s).len().min(2);
        while (kids > 0 && [1, -1].into_iter().filter(|c| free(&at, (*c, row))).count() < kids) || !free(&at, (0, row)) {
            row += 1;
        }
        put(&mut at, s, Some((0, row)));
        loop {
            let mut kids = ready(&at, s);
            // exits first, then what only feeds a step
            kids.sort_by_key(|x| into(*x).next().is_none());
            let Some(x) = kids.first().copied() else { break };
            let near = into(x).chain(out(x).filter(|_| into(x).next().is_none())).filter_map(|p| at.at(p)).max_by_key(|c| c.1)?;
            let (c, r) = near;
            let spots: Vec<Cell> = if c == 0 {
                vec![(1, r), (-1, r), (1, r + 1), (-1, r + 1), (2, r + 1), (-2, r + 1)]
            } else {
                let far = c + c.signum();
                vec![(c, r + 1), (far, r), (far, r + 1), (c, r + 2), (far, r + 2)]
            };
            let spot = spots.into_iter().find(|c| free(&at, *c))?;
            put(&mut at, x, Some(spot));
        }
    }
    at.into_iter().collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    L,
    R,
    T,
    B,
}

/// One way to draw a line: its points, the side it leaves and the side it enters.
struct Way {
    points: Vec<P>,
    out: Side,
    inn: Side,
}

struct Router<'a> {
    boxes: &'a [B],
    shapes: &'a [String],
    /// x of the lanes and the free height above and below each node.
    lanes: Vec<f64>,
    above: Vec<f64>,
    below: Vec<f64>,
    ways: Vec<Option<Way>>,
    ends: Vec<(usize, usize)>,
    /// Width of the label of each line.
    labels: Vec<f64>,
}

impl Router<'_> {
    fn port(&self, x: usize, side: Side) -> P {
        let (l, t, w, h) = self.boxes.at(x);
        // the slanted side of a parallelogram stands back at half height
        let slant = if self.shapes.get(x).is_some_and(|s| s == "io") { 7.0 } else { 0.0 };
        match side {
            Side::L => (l + slant, t + h / 2.0),
            Side::R => (l + w - slant, t + h / 2.0),
            Side::T => (l + w / 2.0, t),
            Side::B => (l + w / 2.0, t + h),
        }
    }

    fn candidates(&self, a: usize, b: usize) -> Vec<Way> {
        let mut all: Vec<Way> = Vec::new();
        let mut add = |out: Side, inn: Side, middle: &[P]| {
            let mut points = vec![self.port(a, out)];
            points.extend_from_slice(middle);
            points.push(self.port(b, inn));
            // each piece is level or upright
            if points.windows(2).all(|w| matches!(w, [p, q] if (p.0 - q.0).abs() < 0.5 || (p.1 - q.1).abs() < 0.5)) {
                all.push(Way { points: simplify(&points), out, inn });
            }
        };
        let (pa, pb) = (self.port(a, Side::B), self.port(b, Side::T));
        let (over, under) = (self.above.at(b), self.below.at(a));
        add(Side::B, Side::T, &[]);
        add(Side::B, Side::T, &[(pa.0, over), (pb.0, over)]);
        add(Side::B, Side::T, &[(pa.0, under), (pb.0, under)]);
        for side in [Side::L, Side::R] {
            let (ya, yb) = (self.port(a, side).1, self.port(b, side).1);
            add(side, if side == Side::L { Side::R } else { Side::L }, &[]);
            add(side, Side::T, &[(pb.0, ya)]);
            add(Side::B, side, &[(pa.0, yb)]);
            add(Side::T, side, &[(pa.0, yb)]);
            for x in &self.lanes {
                add(side, Side::T, &[(*x, ya), (*x, over), (pb.0, over)]);
                add(Side::B, side, &[(pa.0, under), (*x, under), (*x, yb)]);
                for enter in [Side::L, Side::R] {
                    add(side, enter, &[(*x, ya), (*x, self.port(b, enter).1)]);
                }
            }
        }
        for x in &self.lanes {
            add(Side::B, Side::T, &[(pa.0, under), (*x, under), (*x, over), (pb.0, over)]);
        }
        all
    }

    fn cost(&self, ei: usize, w: &Way) -> f64 {
        let (a, b) = self.ends.at(ei);
        let segs: Vec<(P, P)> = w.points.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))).collect();
        let last = segs.len().saturating_sub(1);
        let mut cost = segs.len() as f64 * 8.0;
        for (k, (p, q)) in segs.iter().enumerate() {
            cost += ((p.0 - q.0).abs() + (p.1 - q.1).abs()) * 0.05;
            for (i, bx) in self.boxes.iter().enumerate() {
                let own = (i == a && k == 0) || (i == b && k == last);
                let room = if i == a || i == b { 2.0 } else { -7.0 };
                if if own { inside(*p, *q, *bx, i == a, w) } else { seg_hits_box(*p, *q, *bx, room) } {
                    cost += 1000.0;
                }
            }
        }
        if w.out == Side::T {
            cost += 10.0;
        }
        // the label stands at the exit, before the line meets another one
        if matches!(w.out, Side::L | Side::R) && segs.first().is_some_and(|(p, q)| (p.0 - q.0).abs() < self.labels.at(ei) + 6.0) {
            cost += if self.labels.at(ei) > 0.0 { 40.0 } else { 0.0 };
        }
        for (oi, other) in self.ways.iter().enumerate() {
            let Some(o) = other.as_ref().filter(|_| oi != ei) else { continue };
            let (oa, ob) = self.ends.at(oi);
            if (oa == a && o.out == w.out) || (oa == b && o.out == w.inn) || (ob == a && o.inn == w.out) {
                cost += 150.0;
            }
            for (p, q) in &segs {
                for r in o.points.windows(2) {
                    let (Some(r0), Some(r1)) = (r.first(), r.get(1)) else { continue };
                    if crosses(*p, *q, *r0, *r1) || crosses(*r0, *r1, *p, *q) {
                        cost += 70.0;
                    }
                    let (apart, along) = beside(*p, *q, *r0, *r1);
                    if along > 4.0 && apart < 12.0 && !(ob == b && apart < 1.0) && !(oa == a && apart < 1.0) {
                        cost += if ob == b { 60.0 } else { 300.0 };
                    }
                }
            }
        }
        cost
    }

    fn route(&mut self, ei: usize) {
        let (a, b) = self.ends.at(ei);
        put(&mut self.ways, ei, None);
        let best = self.candidates(a, b).into_iter().map(|w| (self.cost(ei, &w), w)).min_by(|x, y| x.0.total_cmp(&y.0));
        put(&mut self.ways, ei, best.map(|b| b.1));
    }
}

/// The first piece must lead away from its box, the last one towards it.
fn inside(p: P, q: P, bx: B, start: bool, w: &Way) -> bool {
    let (side, far) = if start { (w.out, q) } else { (w.inn, p) };
    match side {
        Side::L => far.0 > bx.0 - 5.0,
        Side::R => far.0 < bx.0 + bx.2 + 5.0,
        Side::T => far.1 > bx.1 - 5.0,
        Side::B => far.1 < bx.1 + bx.3 + 5.0,
    }
}

/// The level piece `p q` and the upright piece `r s` cross, not only touch.
fn crosses(p: P, q: P, r: P, s: P) -> bool {
    let within = |v: f64, a: f64, b: f64| a.min(b) + 1.0 < v && v < a.max(b) - 1.0;
    (p.1 - q.1).abs() < 0.5 && (r.0 - s.0).abs() < 0.5 && within(r.0, p.0, q.0) && within(p.1, r.1, s.1)
}

/// Distance of two parallel pieces and the length they run side by side.
fn beside(p: P, q: P, r: P, s: P) -> (f64, f64) {
    let along = |a: f64, b: f64, c: f64, d: f64| a.max(b).min(c.max(d)) - a.min(b).max(c.min(d));
    let upright = |a: P, b: P| (a.0 - b.0).abs() < 0.5;
    match (upright(p, q), upright(r, s)) {
        (true, true) => ((p.0 - r.0).abs(), along(p.1, q.1, r.1, s.1)),
        (false, false) => ((p.1 - r.1).abs(), along(p.0, q.0, r.0, s.0)),
        _ => (f64::MAX, 0.0),
    }
}

/// Lay out `m` around its main path; false when the flow has no such form.
pub(super) fn spine(m: &mut Model) -> bool {
    let (n, ne) = (m.nodes.len(), m.edges.len());
    let mut succ: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, e) in m.edges.iter().enumerate() {
        if let Some(s) = succ.get_mut(e.from) {
            s.push((ei, e.to));
        }
    }
    let mut state = vec![0u8; n];
    let mut back = vec![false; ne];
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|x| (m.nodes.get(*x).is_none_or(|n| n.shape != "start"), m.edges.iter().any(|e| e.to == *x)));
    for x in order {
        if state.at(x) == 0 {
            dfs(x, &succ, &mut state, &mut back);
        }
    }
    let path = main_path(m, &back);
    let Some(cell) = cells(m, &back, &path) else { return false };
    if path.len() < 2 {
        return false;
    }
    m.compact = true;
    for e in &mut m.edges {
        e.lines = if e.label.is_empty() { Vec::new() } else { wrap_label(&e.label) };
        e.route = Route::Down;
    }
    for (x, nd) in m.nodes.iter_mut().enumerate() {
        size(nd, if cell.at(x).0 == 0 { WRAP_MAIN } else { WRAP_SIDE });
    }
    // a line that runs through a gap between two rows needs room beside the label there: widen those gaps, draw again
    let mut wide: Vec<usize> = Vec::new();
    for _ in 0..3 {
        let Some(used) = draw(m, &cell, &path, &wide) else { return false };
        if used.iter().all(|r| wide.contains(r)) {
            break;
        }
        wide.extend(used);
    }
    m.crossings = drawn_crossings(m);
    true
}

/// Set the boxes and route the lines. Returns the gaps (row above) in which a line runs level.
fn draw(m: &mut Model, cell: &[Cell], path: &[usize], wide: &[usize]) -> Option<Vec<usize>> {
    let (n, ne) = (m.nodes.len(), m.edges.len());
    // one width per column
    let col = |x: usize| cell.at(x).0;
    let (lo, hi) = ((0..n).map(col).min().unwrap_or(0), (0..n).map(col).max().unwrap_or(0));
    let round = |x: usize| m.nodes.get(x).is_some_and(|n| matches!(n.shape.as_str(), "start" | "end"));
    let widest = |c: i32, all: bool| {
        (0..n).filter(|x| col(*x) == c && (all || !round(*x))).filter_map(|x| m.nodes.get(x)).map(|n| n.w).fold(0.0, f64::max)
    };
    let widths: Vec<(i32, f64, f64)> = (lo..=hi).map(|c| (c, widest(c, false), widest(c, true))).collect();
    let width = |c: i32| widths.iter().find(|w| w.0 == c).map_or((0.0, 0.0), |w| (w.1, w.2));
    let same: Vec<f64> = (0..n).map(|x| if round(x) { m.nodes.get(x).map_or(0.0, |n| n.w) } else { width(col(x)).0 }).collect();
    for (nd, w) in m.nodes.iter_mut().zip(same) {
        nd.w = w;
    }
    // room for the labels between the columns and before the first lane
    let label_w = |e: &Edge| e.lines.iter().map(|l| text_w(l, FONT_ROLE)).fold(0.0, f64::max);
    let level = |e: &Edge| cell.at(e.from).1 == cell.at(e.to).1;
    let between = |a: i32, b: i32| {
        m.edges
            .iter()
            .filter(|e| level(e) && (col(e.from), col(e.to)) == (a, b) || (col(e.from), col(e.to)) == (b, a) && level(e))
            .map(|e| label_w(e) + 30.0)
            .fold(44.0, f64::max)
    };
    let mut center = vec![(0, 0.0)];
    for sign in [1, -1] {
        let (mut c, mut edge) = (sign, f64::from(sign) * width(0).1 / 2.0);
        while lo <= c && c <= hi {
            let s = f64::from(sign);
            let mid = edge + s * (between(c - sign, c) + width(c).1 / 2.0);
            center.push((c, mid));
            edge = mid + s * width(c).1 / 2.0;
            c += sign;
        }
    }
    let x_of = |c: i32| center.iter().find(|t| t.0 == c).map_or(0.0, |t| t.1);
    // rows: every box of a row at the same height
    let rows = (0..n).map(|x| cell.at(x).1).max().unwrap_or(0) + 1;
    let row_h: Vec<f64> = (0..rows)
        .map(|r| m.nodes.iter().enumerate().filter(|(x, _)| cell.at(*x).1 == r).map(|(_, n)| n.h).fold(0.0, f64::max))
        .collect();
    let gap = |r: usize| {
        let below = m.edges.iter().filter(|e| cell.at(e.from).1 == r && cell.at(e.to).1 == r + 1 && col(e.from) == col(e.to));
        let label = below.map(|e| e.lines.len()).max().unwrap_or(0) as f64 * FONT_ROLE * LINE_H;
        // a long flow has to fit one page
        let (base, room): (f64, f64) = match rows {
            0..=9 => (28.0, 8.0),
            10..=17 => (20.0, 8.0),
            _ => (16.0, 5.0),
        };
        let gap = if label > 0.0 { base.max(label + room) } else { base };
        if wide.contains(&r) { gap.max(20.0) + if label > 0.0 { 14.0 } else { 4.0 } } else { gap }
    };
    let mut row_y = Vec::new();
    let mut y = 0.0;
    for r in 0..rows {
        row_y.push(y + row_h.at(r) / 2.0);
        y += row_h.at(r) + gap(r);
    }
    m.geo = m.nodes.iter().enumerate().map(|(x, n)| (x_of(col(x)), row_y.at(cell.at(x).1), n.w, n.h)).collect();
    // lanes: outside the drawing on both sides, and beside the main column where it has the room
    let boxes: Vec<B> = m.geo.iter().map(|(cx, cy, w, h)| (cx - w / 2.0, cy - h / 2.0, *w, *h)).collect();
    let stub = m.edges.iter().filter(|e| !level(e) && (cell.at(e.from).1 + 1 != cell.at(e.to).1 || col(e.from) != col(e.to)));
    let stub = stub.map(label_w).fold(16.0, f64::max) + 14.0;
    let left = boxes.iter().map(|b| b.0).fold(f64::MAX, f64::min);
    let right = boxes.iter().map(|b| b.0 + b.2).fold(f64::MIN, f64::max);
    let mut lanes: Vec<f64> = Vec::new();
    for k in 0..LANES {
        let step = k as f64 * LANE;
        let half = width(0).1 / 2.0;
        lanes.extend([-half - stub - step, left - 22.0 - step, left - stub - step, right + 22.0 + step, right + stub + step, half + 22.0 + step]);
    }
    let row_edge = |x: usize, s: f64| {
        let r = cell.at(x).1;
        let (a, b) = if s < 0.0 { (r.checked_sub(1), Some(r)) } else { (Some(r), Some(r + 1)) };
        let bottom = a.map_or(-24.0, |a| row_y.at(a) + row_h.at(a) / 2.0);
        let top = b.filter(|b| *b < rows).map_or(bottom + 24.0, |b| row_y.at(b) - row_h.at(b) / 2.0);
        // in a widened gap below the label
        if top - bottom > 32.0 { top - 13.0 } else { (bottom + top) / 2.0 - 1.0 }
    };
    let shapes: Vec<String> = m.nodes.iter().map(|n| n.shape.clone()).collect();
    let mut router = Router {
        boxes: &boxes,
        shapes: &shapes,
        lanes,
        above: (0..n).map(|x| row_edge(x, -1.0)).collect(),
        below: (0..n).map(|x| row_edge(x, 1.0)).collect(),
        ways: (0..ne).map(|_| None).collect(),
        ends: m.edges.iter().map(|e| (e.from, e.to)).collect(),
        labels: m.edges.iter().map(label_w).collect(),
    };
    // the main path first, then the short lines: a short return gets the inner lane
    let on_path = |e: &Edge| path.windows(2).any(|w| matches!(w, [a, b] if *a == e.from && *b == e.to));
    let mut turn: Vec<usize> = (0..ne).collect();
    turn.sort_by_key(|i| {
        m.edges.get(*i).map(|e| (!on_path(e), cell.at(e.from).1.abs_diff(cell.at(e.to).1), (col(e.from) - col(e.to)).abs()))
    });
    for _ in 0..3 {
        for ei in &turn {
            router.route(*ei);
        }
    }
    for (e, w) in m.edges.iter_mut().zip(router.ways) {
        e.points = w?.points;
    }
    let level_at = |y: f64| {
        m.edges.iter().any(|e| e.points.windows(2).any(|w| matches!(w, [p, q] if (p.1 - q.1).abs() < 0.5 && (p.1 - y).abs() < 1.0)))
    };
    let gaps = (0..rows.saturating_sub(1)).filter(|r| (0..n).any(|x| (cell.at(x).1 == *r && level_at(row_edge(x, 1.0))) || (cell.at(x).1 == r + 1 && level_at(row_edge(x, -1.0)))));
    Some(gaps.collect())
}

/// Where a line joins another one that goes to the same step: a dot shows that they meet and do not cross.
pub(super) fn joints(m: &Model) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for (i, e) in m.edges.iter().enumerate() {
        for f in m.edges.iter().skip(i + 1).filter(|f| f.to == e.to && f.from != e.from) {
            for (a, b) in [(e, f), (f, e)] {
                // the first corner of `a` that lies inside a piece of `b`
                let hit = a.points.iter().skip(1).rev().skip(1).rev().find(|p| {
                    b.points.windows(2).any(|w| {
                        let (Some(r), Some(s)) = (w.first(), w.get(1)) else { return false };
                        let on = |v: f64, x: f64, y: f64| x.min(y) + 1.0 < v && v < x.max(y) - 1.0;
                        ((r.0 - s.0).abs() < 0.5 && (p.0 - r.0).abs() < 0.5 && on(p.1, r.1, s.1))
                            || ((r.1 - s.1).abs() < 0.5 && (p.1 - r.1).abs() < 0.5 && on(p.0, r.0, s.0))
                    })
                });
                if let Some(p) = hit.filter(|p| !out.iter().any(|o| (o.0 - p.0).abs() + (o.1 - p.1).abs() < 1.0)) {
                    out.push(*p);
                }
            }
        }
    }
    out
}
