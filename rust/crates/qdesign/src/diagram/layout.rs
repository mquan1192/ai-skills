//! Layout of `diagram.rs`: layered placement (flow / block / state), edge routing, label placement, sequence layout,
//! frame and layout checks. Port of the matching functions of diagram.py.

use super::*;
use std::collections::HashMap;

fn to_xy(tb: bool, main: f64, cross: f64) -> P {
    if tb { (cross, main) } else { (main, cross) }
}

// ---------------------------------------------------------------------------------------------- layered layout

#[derive(Default)]
struct Blk {
    m: Vec<usize>,
    off: Vec<f64>,
    s: f64,
    n: usize,
}

type SizeFn<'a> = &'a dyn Fn(usize) -> f64;
type GapFn<'a> = &'a dyn Fn(usize, usize) -> f64;

/// `place()`: pool adjacent violators keep the order and the gaps while pulling items to their desired spot.
fn place(layer: &[usize], desired: &[f64], cross: &mut [f64], csize: SizeFn<'_>, gap: GapFn<'_>) {
    let mut blocks: Vec<Blk> = Vec::new();
    for &x in layer {
        blocks.push(Blk { m: vec![x], off: vec![0.0], s: desired.at(x), n: 1 });
        while blocks.len() > 1 {
            let l = blocks.len();
            let (Some(a), Some(c)) = (blocks.get(l - 2), blocks.get(l - 1)) else { break };
            let a_last = a.m.last().copied().unwrap_or(0);
            let c_first = c.m.first().copied().unwrap_or(0);
            let a_end = a.s / a.n as f64 + a.off.last().copied().unwrap_or(0.0) + csize(a_last) / 2.0;
            let c_start = c.s / c.n as f64 - csize(c_first) / 2.0;
            let g = gap(a_last, c_first);
            if a_end + g <= c_start + 1e-6 {
                break;
            }
            let shift = a.off.last().copied().unwrap_or(0.0) + csize(a_last) / 2.0 + g + csize(c_first) / 2.0;
            let Some(c) = blocks.pop() else { break };
            let Some(a) = blocks.last_mut() else { break };
            for (y, o) in c.m.iter().zip(c.off.iter()) {
                a.m.push(*y);
                a.off.push(shift + o);
            }
            a.s += c.s - shift * c.n as f64;
            a.n += c.n;
        }
    }
    for b in &blocks {
        let base = b.s / b.n as f64;
        for (y, o) in b.m.iter().zip(b.off.iter()) {
            put(cross, *y, base + o);
        }
    }
}

fn crossings(lays: &[Vec<usize>], rank: &[usize], links: &[(usize, usize)], total: usize) -> usize {
    let mut pos = vec![0usize; total];
    for layer in lays {
        for (k, x) in layer.iter().enumerate() {
            put(&mut pos, *x, k);
        }
    }
    let mut count = 0;
    for r in 0..lays.len().saturating_sub(1) {
        let pairs: Vec<(usize, usize)> = links.iter().filter(|(a, _)| rank.at(*a) == r).map(|(a, b)| (pos.at(*a), pos.at(*b))).collect();
        for i in 0..pairs.len() {
            for j in i + 1..pairs.len() {
                let (p, q) = (pairs.at_pair(i), pairs.at_pair(j));
                if (p.0 as i64 - q.0 as i64) * (p.1 as i64 - q.1 as i64) < 0 {
                    count += 1;
                }
            }
        }
    }
    count
}

trait AtPair {
    fn at_pair(&self, i: usize) -> (usize, usize);
}

impl AtPair for Vec<(usize, usize)> {
    fn at_pair(&self, i: usize) -> (usize, usize) {
        self.get(i).copied().unwrap_or((0, 0))
    }
}

pub(super) fn dfs(u: usize, succ: &[Vec<(usize, usize)>], state: &mut [u8], back: &mut [bool]) {
    put(state, u, 1);
    for &(ei, v) in succ.get(u).map_or(&[][..], Vec::as_slice) {
        match state.get(v).copied().unwrap_or(0) {
            1 => put(back, ei, true),
            0 => dfs(v, succ, state, back),
            _ => {}
        }
    }
    put(state, u, 2);
}

/// Number of real nodes beyond `x` on one side of its layer (`beyond()`).
fn beyond(layers: &[Vec<usize>], rank: &[usize], n: usize, x: usize, side: i32) -> i32 {
    let Some(layer) = layers.get(rank.at(x)) else { return 0 };
    let k = layer.iter().position(|y| *y == x).unwrap_or(0);
    let rest: &[usize] = if side > 0 { layer.get(k + 1..).unwrap_or(&[]) } else { layer.get(..k).unwrap_or(&[]) };
    rest.iter().filter(|y| **y < n).count() as i32
}

/// Another order of each layer, the same for the same `turn`; `turn` 0 keeps the order.
fn shuffle(layers: &mut [Vec<usize>], turn: u32) {
    if turn == 0 {
        return;
    }
    let mut x = turn.wrapping_mul(0x9E37_79B9) | 1;
    for layer in layers {
        for i in (1..layer.len()).rev() {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            layer.swap(i, x as usize % (i + 1));
        }
    }
}

/// How often two lines of the drawing cross. A line that ends on another, or runs into the same arrow, does not.
pub(super) fn drawn_crossings(m: &Model) -> usize {
    let mut segs: Vec<(usize, P, P)> = Vec::new();
    for (ei, e) in m.edges.iter().enumerate() {
        segs.extend(e.points.windows(2).filter_map(|w| Some((ei, *w.first()?, *w.get(1)?))));
    }
    let flat = |s: &(usize, P, P)| (s.1.1 - s.2.1).abs() < 0.5;
    let inside = |v: f64, a: f64, b: f64| a.min(b) + 1.0 < v && v < a.max(b) - 1.0;
    let level: Vec<_> = segs.iter().filter(|s| flat(s)).collect();
    let upright: Vec<_> = segs.iter().filter(|s| !flat(s)).collect();
    level
        .iter()
        .map(|h| upright.iter().filter(|v| v.0 != h.0 && inside(v.1.0, h.1.0, h.2.0) && inside(h.1.1, v.1.1, v.2.1)).count())
        .sum()
}

/// Layer, order and place the nodes of flow / block / state; route the edges. `order` 0 starts from the order of the
/// spec, any other number from another one.
pub(super) fn layered(m: &mut Model, order: u32) {
    let tb = m.direction == "TB";
    let n = m.nodes.len();
    let ne = m.edges.len();
    let groups: Vec<String> = m.groups.iter().map(|g| g.id.clone()).collect();
    let has_groups = !groups.is_empty();
    let auto = m.order == "auto" && !has_groups;
    let is_er = m.ty == "er";
    let mut flipped = vec![false; ne];
    let mut rank: Vec<usize> = vec![0; n];
    let mut back = vec![false; ne];
    if has_groups {
        for (k, nd) in m.nodes.iter().enumerate() {
            put(&mut rank, k, groups.iter().position(|g| Some(g) == nd.group.as_ref()).unwrap_or(0));
        }
    } else {
        let mut succ: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        for (ei, e) in m.edges.iter().enumerate() {
            if e.from != e.to
                && let Some(s) = succ.get_mut(e.from)
            {
                s.push((ei, e.to));
            }
        }
        let mut state = vec![0u8; n];
        for nid in 0..n {
            if state.at(nid) == 0 {
                dfs(nid, &succ, &mut state, &mut back);
            }
        }
        if is_er {
            // a relation has no direction, so a loop needs no line around the drawing: turn the edge that closes it
            for ((e, b), f) in m.edges.iter_mut().zip(&mut back).zip(&mut flipped) {
                if std::mem::take(b) {
                    turn(e);
                    *f = true;
                }
            }
        }
        for _ in 0..=n {
            let mut changed = false;
            for (ei, e) in m.edges.iter().enumerate() {
                if back.get(ei).copied().unwrap_or(false) || e.from == e.to {
                    continue;
                }
                if rank.at(e.to) < rank.at(e.from) + 1 {
                    let nr = rank.at(e.from) + 1;
                    put(&mut rank, e.to, nr);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        if is_er {
            // an entity that only starts relations moves next to the nearest one it is related to
            for x in 0..n {
                if m.edges.iter().any(|e| e.to == x && e.from != x) {
                    continue;
                }
                if let Some(near) = m.edges.iter().filter(|e| e.from == x && e.to != x).map(|e| rank.at(e.to)).min() {
                    put(&mut rank, x, near.saturating_sub(1));
                }
            }
        }
    }
    for (ei, e) in m.edges.iter_mut().enumerate() {
        let (rs, rt) = (rank.at(e.from), rank.at(e.to));
        e.route = if e.from == e.to {
            Route::SelfLoop
        } else if back.get(ei).copied().unwrap_or(false) || rt < rs {
            Route::Back
        } else if rt == rs {
            Route::Same
        } else {
            Route::Down
        };
    }
    let nranks = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); nranks];
    for nid in 0..n {
        if let Some(l) = layers.get_mut(rank.at(nid)) {
            l.push(nid);
        }
    }
    // dummy nodes for long forward edges
    let mut chains: Vec<Vec<usize>> = vec![Vec::new(); ne];
    let mut next_id = n;
    for (ei, e) in m.edges.iter().enumerate() {
        if e.route != Route::Down {
            continue;
        }
        let mut chain = vec![e.from];
        for r in rank.at(e.from) + 1..rank.at(e.to) {
            let did = next_id;
            next_id += 1;
            rank.push(r);
            if let Some(l) = layers.get_mut(r) {
                l.push(did);
            }
            chain.push(did);
        }
        chain.push(e.to);
        if let Some(c) = chains.get_mut(ei) {
            *c = chain;
        }
    }
    shuffle(&mut layers, order);
    let total = next_id;
    let mut links: Vec<(usize, usize)> = Vec::new();
    for chain in &chains {
        for w in chain.windows(2) {
            if let [a, b] = w {
                links.push((*a, *b));
            }
        }
    }
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); total];
    let mut down: Vec<Vec<usize>> = vec![Vec::new(); total];
    for &(a, b) in &links {
        if let Some(d) = down.get_mut(a) {
            d.push(b);
        }
        if let Some(u) = up.get_mut(b) {
            u.push(a);
        }
    }
    if auto {
        let mut best = layers.clone();
        let mut best_c = crossings(&layers, &rank, &links, total);
        let mut cur = layers.clone();
        for it in 0..8 {
            let order: Vec<usize> = if it % 2 == 0 { (1..nranks).collect() } else { (0..nranks.saturating_sub(1)).rev().collect() };
            for r in order {
                let ref_layer: Vec<usize> = cur.get(if it % 2 == 0 { r - 1 } else { r + 1 }).cloned().unwrap_or_default();
                let nb = if it % 2 == 0 { &up } else { &down };
                let layer_r: Vec<usize> = cur.get(r).cloned().unwrap_or_default();
                let mut keyed: Vec<(f64, usize, usize)> = Vec::new();
                for (k, x) in layer_r.iter().enumerate() {
                    let ns: Vec<usize> = nb
                        .get(*x)
                        .map_or(&[][..], Vec::as_slice)
                        .iter()
                        .filter_map(|y| ref_layer.iter().position(|z| z == y))
                        .collect();
                    let key = if ns.is_empty() { k as f64 } else { ns.iter().sum::<usize>() as f64 / ns.len() as f64 };
                    keyed.push((key, k, *x));
                }
                keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
                if let Some(l) = cur.get_mut(r) {
                    *l = keyed.into_iter().map(|t| t.2).collect();
                }
            }
            let c = crossings(&cur, &rank, &links, total);
            if c < best_c {
                best = cur.clone();
                best_c = c;
            }
        }
        layers = best;
    }
    // a back edge (or loop) leaves and enters on one side: pick the side, move the ends there when allowed
    let mut used: HashMap<usize, Vec<i32>> = HashMap::new();
    let mut idxs: Vec<usize> = (0..ne).collect();
    idxs.sort_by_key(|i| m.edges.get(*i).is_some_and(|e| e.route == Route::SelfLoop));
    for ei in idxs {
        let Some(e) = m.edges.get(ei) else { continue };
        if !matches!(e.route, Route::Back | Route::SelfLoop) {
            continue;
        }
        let is_self = e.route == Route::SelfLoop;
        let ends: Vec<usize> = if is_self { vec![e.from] } else { vec![e.from, e.to] };
        let from = e.from;
        let cost = |s: i32| -> i32 {
            ends.iter().map(|x| beyond(&layers, &rank, n, *x, s)).sum::<i32>()
                + if is_self && used.get(&from).is_some_and(|v| v.contains(&s)) { 10 } else { 0 }
        };
        let side = if cost(-1) < cost(1) { -1 } else { 1 };
        if let Some(e) = m.edges.get_mut(ei) {
            e.side = side;
        }
        for x in &ends {
            used.entry(*x).or_default().push(side);
        }
        if auto {
            for x in &ends {
                if beyond(&layers, &rank, n, *x, side) > 0
                    && let Some(layer) = layers.get_mut(rank.at(*x))
                {
                    layer.retain(|y| y != x);
                    if side > 0 {
                        layer.push(*x);
                    } else {
                        layer.insert(0, *x);
                    }
                }
            }
        }
    }
    if is_er {
        for (x, nd) in m.nodes.iter_mut().enumerate() {
            let ends = |to: bool| m.edges.iter().filter(|e| e.route == Route::Down && (if to { e.to } else { e.from }) == x).count();
            let side = er::side_for(ends(true).max(ends(false)));
            if tb {
                nd.w = nd.w.max(side);
            } else {
                nd.h = nd.h.max(side);
            }
        }
    }
    // sizes in (main, cross) space
    let nw: Vec<f64> = m.nodes.iter().map(|x| x.w).collect();
    let nh: Vec<f64> = m.nodes.iter().map(|x| x.h).collect();
    let ngroup: Vec<Option<String>> = m.nodes.iter().map(|x| x.group.clone()).collect();
    let msize = |x: usize| -> f64 { if x >= n { 0.0 } else if tb { nh.at(x) } else { nw.at(x) } };
    let csize = |x: usize| -> f64 { if x >= n { 0.0 } else if tb { nw.at(x) } else { nh.at(x) } };
    let mut gap_after: Vec<f64> = Vec::new();
    for r in 0..nranks {
        let mut g = rank_gap(&m.direction)
            + if has_groups { 2.0 * GROUP_PAD + if tb { GROUP_TITLE } else { 0.0 } } else { 0.0 };
        let labeled: Vec<&Edge> = m.edges.iter().filter(|e| !e.label.is_empty() && e.route == Route::Down && rank.at(e.from) == r).collect();
        if is_er {
            let into: Vec<&Edge> = m.edges.iter().filter(|e| e.route == Route::Down && rank.at(e.to) == r + 1).collect();
            g = er::rank_room(tb, links.iter().filter(|(a, _)| rank.at(*a) == r).count(), &into);
        } else if !labeled.is_empty() {
            if tb {
                g = g.max(96.0);
            } else {
                let w = labeled.iter().flat_map(|e| e.lines.iter()).map(|l| text_w(l, FONT_EDGE)).fold(0.0, f64::max);
                g = g.max(w + 56.0);
            }
        }
        gap_after.push(g);
    }
    let lay_size: Vec<f64> = layers.iter().map(|l| l.iter().map(|x| msize(*x)).fold(0.0, f64::max)).collect();
    let mut at = if has_groups && !tb { GROUP_TITLE + GROUP_PAD } else { 0.0 } + if has_groups && tb { GROUP_PAD } else { 0.0 };
    at += if has_groups && tb { GROUP_TITLE } else { 0.0 };
    let mut main_c: Vec<f64> = Vec::new();
    for r in 0..nranks {
        main_c.push(at + lay_size.at(r) / 2.0);
        at += lay_size.at(r) + gap_after.at(r);
    }
    // cross positions; (before, after) = room for the loop of a self relation
    let mut loops = vec![(0.0f64, 0.0f64); total];
    for e in m.edges.iter().filter(|e| is_er && e.route == Route::SelfLoop) {
        let (room, old) = (er::loop_room(tb, e), loops.at(e.from));
        put(&mut loops, e.from, if e.side < 0 { (old.0.max(room), old.1) } else { (old.0, old.1.max(room)) });
    }
    let gap_between = |a: usize, b: usize| -> f64 {
        let room = loops.at(a).1 + loops.at(b).0;
        if room > 0.0 {
            room + DUMMY_GAP
        } else if a >= n || b >= n {
            DUMMY_GAP
        } else if has_groups && ngroup.get(a) != ngroup.get(b) {
            NODE_GAP + 2.0 * GROUP_PAD
        } else {
            NODE_GAP
        }
    };
    let mut cross = vec![0.0f64; total];
    for layer in &layers {
        let mut at = 0.0;
        for (k, x) in layer.iter().enumerate() {
            if k > 0 {
                at += gap_between(layer.at(k - 1), *x);
            }
            put(&mut cross, *x, at + csize(*x) / 2.0);
            at += csize(*x);
        }
        let shift = at / 2.0;
        for x in layer {
            let v = cross.at(*x) - shift;
            put(&mut cross, *x, v);
        }
    }
    for it in 0..10 {
        let order: Vec<usize> = if it % 2 == 0 { (1..nranks).collect() } else { (0..nranks.saturating_sub(1)).rev().collect() };
        let nb = if it % 2 == 0 { &up } else { &down };
        for r in order {
            let layer = layers.get(r).cloned().unwrap_or_default();
            let mut desired = vec![0.0f64; total];
            for x in &layer {
                let mut ns: Vec<f64> = nb.get(*x).map_or(&[][..], Vec::as_slice).iter().map(|y| cross.at(*y)).collect();
                let d = if ns.is_empty() {
                    cross.at(*x)
                } else {
                    ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let h = ns.len() / 2;
                    if ns.len() % 2 == 1 { ns.at(h) } else { (ns.at(h - 1) + ns.at(h)) / 2.0 }
                };
                put(&mut desired, *x, d);
            }
            place(&layer, &desired, &mut cross, &csize, &gap_between);
        }
    }
    for r in 1..nranks {
        let layer = layers.get(r).cloned().unwrap_or_default();
        let mut desired = vec![0.0f64; total];
        for x in &layer {
            let first_up = up.get(*x).and_then(|u| u.first()).copied();
            let d = match first_up {
                Some(u) if *x >= n => cross.at(u),
                _ => cross.at(*x),
            };
            put(&mut desired, *x, d);
        }
        place(&layer, &desired, &mut cross, &csize, &gap_between);
    }
    // geometry in screen space (before the margin shift)
    let mut geo: Vec<B> = vec![(0.0, 0.0, 0.0, 0.0); total];
    for (r, layer) in layers.iter().enumerate() {
        for x in layer {
            let (mc, cc) = (main_c.at(r), cross.at(*x));
            let (cx, cy) = if tb { (cc, mc) } else { (mc, cc) };
            let (w, h) = if tb { (csize(*x), msize(*x)) } else { (msize(*x), csize(*x)) };
            put(&mut geo, *x, (cx, cy, w, h));
        }
    }
    m.layers = layers;
    m.rank = rank;
    m.geo = geo;
    m.main_c = main_c;
    m.lay_size = lay_size;
    m.gap_after = gap_after;
    route_edges(m, &chains);
    for (e, _) in m.edges.iter_mut().zip(&flipped).filter(|(_, f)| **f) {
        turn(e);
        e.points.reverse();
    }
    m.crossings = drawn_crossings(m);
}

/// Swap the two ends of a relation.
fn turn(e: &mut Edge) {
    std::mem::swap(&mut e.from, &mut e.to);
    e.card = e.card.map(|(a, b)| (b, a));
}

/// A cross run `(from, to, edge, segment)` of a channel.
type Run = (f64, f64, usize, usize);

#[derive(Default)]
struct Ports {
    out: HashMap<usize, f64>,
    inn: HashMap<usize, f64>,
    side_exit: HashMap<usize, i32>,
}

fn route_edges(m: &mut Model, chains: &[Vec<usize>]) {
    let tb = m.direction == "TB";
    let geo = m.geo.clone();
    let rank = m.rank.clone();
    let layers = m.layers.clone();
    let main_c = m.main_c.clone();
    let lay_size = m.lay_size.clone();
    let gap_after = m.gap_after.clone();
    let has_groups = !m.groups.is_empty();
    let is_er = m.ty == "er";
    let shapes: Vec<String> = m.nodes.iter().map(|n| n.shape.clone()).collect();
    // (main center, cross center, main half, cross half)
    let mc = |x: usize| -> (f64, f64, f64, f64) {
        let (cx, cy, w, h) = geo.at(x);
        if tb { (cy, cx, h / 2.0, w / 2.0) } else { (cx, cy, w / 2.0, h / 2.0) }
    };
    let ne = m.edges.len();
    let route: Vec<Route> = m.edges.iter().map(|e| e.route).collect();
    let from: Vec<usize> = m.edges.iter().map(|e| e.from).collect();
    let to: Vec<usize> = m.edges.iter().map(|e| e.to).collect();
    let side_of: Vec<i32> = m.edges.iter().map(|e| e.side).collect();
    // ports on the leaving / entering side of each node, spread in the order of the other end
    let mut out_side: Vec<(usize, Vec<(f64, usize)>)> = Vec::new();
    let mut in_side: Vec<(usize, Vec<(f64, usize)>)> = Vec::new();
    fn push(table: &mut Vec<(usize, Vec<(f64, usize)>)>, nid: usize, item: (f64, usize)) {
        match table.iter_mut().find(|t| t.0 == nid) {
            Some(t) => t.1.push(item),
            None => table.push((nid, vec![item])),
        }
    }
    for ei in 0..ne {
        if route.at_route(ei) != Route::Down {
            continue;
        }
        let ch = chains.get(ei).map_or(&[][..], Vec::as_slice);
        let second = ch.get(1).copied().unwrap_or(0);
        let before_last = ch.len().checked_sub(2).and_then(|k| ch.get(k)).copied().unwrap_or(0);
        push(&mut out_side, from.at(ei), (mc(second).1, ei));
        push(&mut in_side, to.at(ei), (mc(before_last).1, ei));
    }
    let mut ports = Ports::default();
    for (is_out, table) in [(true, &mut out_side), (false, &mut in_side)] {
        for (nid, lst) in table.iter_mut() {
            lst.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
            let (_, c0, _, ch) = mc(*nid);
            let shape = shapes.get(*nid).map_or("", String::as_str);
            let map = if is_out { &mut ports.out } else { &mut ports.inn };
            if POINT_SHAPES.contains(&shape) || shape == "decision" {
                if is_out && shape == "decision" && lst.len() > 1 {
                    // nearest target leaves from the tip, others from the side tips facing them
                    let nearest = lst
                        .iter()
                        .min_by(|a, b| (a.0 - c0).abs().partial_cmp(&(b.0 - c0).abs()).unwrap_or(std::cmp::Ordering::Equal))
                        .map_or(0, |t| t.1);
                    for (c, i) in lst.iter() {
                        if *i != nearest {
                            ports.side_exit.insert(*i, if *c > c0 { 1 } else { -1 });
                        }
                        map.insert(*i, c0);
                    }
                } else {
                    for (_, i) in lst.iter() {
                        map.insert(*i, c0);
                    }
                }
                continue;
            }
            let cnt = lst.len();
            let span = if cnt > 1 { (2.0 * ch * 0.7).min((cnt - 1) as f64 * 24.0) } else { 0.0 };
            for (k, (_, i)) in lst.iter().enumerate() {
                let add = if cnt > 1 { span * k as f64 / (cnt - 1) as f64 } else { 0.0 };
                map.insert(*i, c0 - span / 2.0 + add);
            }
        }
    }
    if is_er {
        // each side in turn moves its ends towards the other end of the line: most relations become straight
        for pass in 0..6 {
            let (table, is_out) = if pass % 2 == 0 { (&out_side, true) } else { (&in_side, false) };
            for (nid, lst) in table {
                let (_, c0, _, ch) = mc(*nid);
                let want: Vec<f64> = lst
                    .iter()
                    .map(|(c, i)| {
                        let far = if is_out { to.at(*i) } else { from.at(*i) };
                        // a line that starts in a bend anyway leaves from the middle of the side
                        let (other, half) = if chains.get(*i).is_some_and(|ch| ch.len() == 2) {
                            (if is_out { &ports.inn } else { &ports.out }.get(i).copied().unwrap_or(*c), mc(far).3)
                        } else {
                            (*c, 0.0)
                        };
                        if er::facing((c0, ch), (*c, half)) { other } else { c0 }
                    })
                    .collect();
                let gap = er::port_gap(tb, lst.iter().filter_map(|(_, i)| m.edges.get(*i)));
                for ((_, i), v) in lst.iter().zip(er::spots(&want, c0, ch, gap)) {
                    if is_out { &mut ports.out } else { &mut ports.inn }.insert(*i, v);
                }
            }
        }
    }
    // channels: for each gap, the cross runs get their own main position
    let mut runs: Vec<(usize, Vec<Run>)> = Vec::new();
    let mut plan: HashMap<usize, Vec<f64>> = HashMap::new();
    for ei in 0..ne {
        if route.at_route(ei) != Route::Down {
            continue;
        }
        let ch = chains.get(ei).map_or(&[][..], Vec::as_slice);
        let mut crossp = vec![ports.out.get(&ei).copied().unwrap_or(0.0)];
        if ch.len() >= 2 {
            crossp.extend(ch.get(1..ch.len() - 1).unwrap_or(&[]).iter().map(|x| mc(*x).1));
        }
        crossp.push(ports.inn.get(&ei).copied().unwrap_or(0.0));
        for k in 0..ch.len().saturating_sub(1) {
            let (a, b) = (crossp.at(k), crossp.at(k + 1));
            if k == 0 && ports.side_exit.contains_key(&ei) {
                continue;
            }
            if (a - b).abs() > 0.5 {
                let r = rank.at(ch.at(k));
                match runs.iter_mut().find(|t| t.0 == r) {
                    Some(t) => t.1.push((a, b, ei, k)),
                    None => runs.push((r, vec![(a, b, ei, k)])),
                }
            }
        }
        plan.insert(ei, crossp);
    }
    let mut chan: HashMap<(usize, usize), f64> = HashMap::new();
    for (r, lst) in runs.iter_mut() {
        let start = main_c.at(*r) + lay_size.at(*r) / 2.0;
        let gap = gap_after.at(*r);
        let (mut lo, mut hi) = (start + gap * 0.3, start + gap * 0.7);
        if has_groups {
            lo = start + GROUP_PAD + 14.0;
            hi = start + gap - GROUP_PAD - if tb { GROUP_TITLE } else { 0.0 } - 14.0;
        }
        // runs going right are stacked from the top, runs going left from the bottom: fewer crossings
        lst.sort_by(|p, q| {
            let kp = (p.1 < p.0, if p.1 > p.0 { p.0 } else { -p.0 });
            let kq = (q.1 < q.0, if q.1 > q.0 { q.0 } else { -q.0 });
            kp.0.cmp(&kq.0).then(kp.1.partial_cmp(&kq.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        if is_er {
            er::order_lanes(lst);
        }
        let cnt = lst.len();
        for (k, (_, _, i, seg)) in lst.iter().enumerate() {
            let v = if is_er { er::lane(start, k) } else if cnt == 1 { (lo + hi) / 2.0 } else { lo + (hi - lo) * k as f64 / (cnt - 1) as f64 };
            chan.insert((*i, *seg), v);
        }
    }
    let mut lanes = 0usize;
    let mut all_points: Vec<Vec<P>> = Vec::new();
    for ei in 0..ne {
        let mut pts: Vec<P> = Vec::new();
        let (f, t) = (from.at(ei), to.at(ei));
        match route.at_route(ei) {
            Route::Down => {
                let ch = chains.get(ei).map_or(&[][..], Vec::as_slice);
                let crossp = plan.get(&ei).cloned().unwrap_or_default();
                let (sm, sc, smh, sch) = mc(f);
                let exit = ports.side_exit.get(&ei).copied();
                let start_k;
                if let Some(side) = exit {
                    let sd = f64::from(side);
                    let nxt = crossp.at(1);
                    pts.push((sm, sc + sd * sch));
                    if (nxt - sc) * sd <= sch + 12.0 {
                        // target almost below: step out, down, then across
                        let outer = sc + sd * (sch + 20.0);
                        let r0 = rank.at(f);
                        let cm = main_c.at(r0) + lay_size.at(r0) / 2.0 + gap_after.at(r0) * 0.5;
                        pts.extend([(sm, outer), (cm, outer), (cm, nxt)]);
                    } else {
                        pts.push((sm, nxt));
                    }
                    let c1 = mc(ch.at(1));
                    if ch.len() == 2 {
                        pts.push((c1.0 - c1.2, nxt));
                    } else {
                        pts.push((c1.0, nxt));
                    }
                    start_k = 1;
                } else {
                    pts.push((sm + smh, crossp.at(0)));
                    start_k = 0;
                }
                for k in start_k..ch.len().saturating_sub(1) {
                    let (a, b) = (crossp.at(k), crossp.at(k + 1));
                    if k > start_k || exit.is_some() {
                        let ck = mc(ch.at(k));
                        pts.push((ck.0 + ck.2, a));
                    }
                    if (a - b).abs() > 0.5 {
                        let cm = chan.get(&(ei, k)).copied().unwrap_or(0.0);
                        pts.push((cm, a));
                        pts.push((cm, b));
                    }
                }
                let (tm, _, tmh, _) = mc(t);
                pts.push((tm - tmh, crossp.last().copied().unwrap_or(0.0)));
            }
            Route::Back => {
                let (sm, sc, _, sch) = mc(f);
                let (tm, tc, _, tch) = mc(t);
                let (lo_r, hi_r) = (rank.at(f).min(rank.at(t)), rank.at(f).max(rank.at(t)));
                let d = f64::from(side_of.at(ei));
                let mut ext: Vec<f64> = Vec::new();
                for r in lo_r..=hi_r {
                    for x in layers.get(r).map_or(&[][..], Vec::as_slice) {
                        let c = mc(*x);
                        ext.push(c.1 + d * c.3);
                    }
                }
                let far = if d > 0.0 { ext.iter().copied().fold(f64::MIN, f64::max) } else { ext.iter().copied().fold(f64::MAX, f64::min) };
                let lane = far + d * (36.0 + 22.0 * lanes as f64);
                lanes += 1;
                pts = vec![(sm, sc + d * sch), (sm, lane), (tm, lane), (tm, tc + d * tch)];
            }
            Route::SelfLoop => {
                let (sm, sc, _, sch) = mc(f);
                let d = f64::from(side_of.at(ei));
                let (half, out) = if is_er { (18.0, er::LOOP_OUT) } else { (10.0, 30.0) };
                pts = vec![(sm - half, sc + d * sch), (sm - half, sc + d * (sch + out)), (sm + half, sc + d * (sch + out)), (sm + half, sc + d * sch)];
            }
            Route::Same => {
                let (sm, sc, smh, sch) = mc(f);
                let (tm, tc, tmh, tch) = mc(t);
                let layer = layers.get(rank.at(f)).map_or(&[][..], Vec::as_slice);
                let pf = layer.iter().position(|y| *y == f).unwrap_or(0) as i64;
                let pt = layer.iter().position(|y| *y == t).unwrap_or(0) as i64;
                if (pf - pt).abs() == 1 {
                    let d = if tc > sc { 1.0 } else { -1.0 };
                    pts = vec![(sm, sc + d * sch), (tm, tc - d * tch)];
                } else {
                    let outer = (sm + smh).max(tm + tmh) + 22.0;
                    pts = vec![(sm + smh, sc), (outer, sc), (outer, tc), (tm + tmh, tc)];
                }
            }
        }
        all_points.push(simplify(&pts.iter().map(|(a, b)| to_xy(tb, *a, *b)).collect::<Vec<_>>()));
    }
    for (e, p) in m.edges.iter_mut().zip(all_points) {
        e.points = p;
    }
}

trait AtRoute {
    fn at_route(&self, i: usize) -> Route;
}

impl AtRoute for Vec<Route> {
    fn at_route(&self, i: usize) -> Route {
        self.get(i).copied().unwrap_or_default()
    }
}

pub(super) fn simplify(pts: &[P]) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for p in pts {
        let p = (num::round_n(p.0, 1), num::round_n(p.1, 1));
        if let Some(l) = out.last()
            && (l.0 - p.0).abs() < 0.5
            && (l.1 - p.1).abs() < 0.5
        {
            continue;
        }
        out.push(p);
    }
    let mut k = 1;
    while k + 1 < out.len() {
        let (a, b, c) = (out.at(k - 1), out.at(k), out.at(k + 1));
        if ((a.0 - b.0).abs() < 0.5 && (b.0 - c.0).abs() < 0.5) || ((a.1 - b.1).abs() < 0.5 && (b.1 - c.1).abs() < 0.5) {
            out.remove(k);
        } else {
            k += 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- labels

fn label_box_size(m: &Model, e: &Edge) -> (f64, f64) {
    let (size, pad) = (m.edge_font(), if m.compact { 1.0 } else { 4.0 });
    let w = e.lines.iter().map(|l| text_w(l, size)).fold(f64::MIN, f64::max) + if m.compact { 4.0 } else { 10.0 };
    (w, e.lines.len() as f64 * size * m.line_h() + pad)
}

fn seg_len(a: P, b: P) -> f64 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

fn overlap(a: B, b: B, margin: f64) -> bool {
    a.0 < b.0 + b.2 + margin && b.0 < a.0 + a.2 + margin && a.1 < b.1 + b.3 + margin && b.1 < a.1 + a.3 + margin
}

pub(super) fn seg_hits_box(p: P, q: P, bx: B, shrink: f64) -> bool {
    let (x, y, w, h) = (bx.0 + shrink, bx.1 + shrink, bx.2 - 2.0 * shrink, bx.3 - 2.0 * shrink);
    if w <= 0.0 || h <= 0.0 {
        return false;
    }
    if (p.0 - q.0).abs() < 0.5 {
        let (lo, hi) = (p.1.min(q.1), p.1.max(q.1));
        return x < p.0 && p.0 < x + w && lo < y + h && hi > y;
    }
    let (lo, hi) = (p.0.min(q.0), p.0.max(q.0));
    y < p.1 && p.1 < y + h && lo < x + w && hi > x
}

fn box_hits_path(bx: B, pts: &[P]) -> bool {
    pts.windows(2).any(|w| matches!(w, [p, q] if seg_hits_box(*p, *q, bx, 0.0)))
}

fn node_box(m: &Model, i: usize) -> B {
    let (cx, cy, w, h) = m.geo.at(i);
    (cx - w / 2.0, cy - h / 2.0, w, h)
}

/// Pick for each edge label the first spot that hits no node, label or other edge. A label without such a spot gets a
/// second, closer search when all labels stand.
pub(super) fn place_labels(m: &mut Model) {
    let mut boxes: Vec<B> = (0..m.nodes.len()).map(|i| node_box(m, i)).collect();
    boxes.extend(er::end_boxes(m));
    let all_pts: Vec<Vec<P>> = m.edges.iter().map(|e| e.points.clone()).collect();
    let air = if m.compact { 1.5 } else { 3.0 };
    let mut result: Vec<Option<B>> = vec![None; m.edges.len()];
    // (boxes and labels hit, lines hit) at the spot `bb` of label `ei`
    let hits = |bb: B, ei: usize, result: &[Option<B>]| -> (usize, usize) {
        let over = boxes.iter().filter(|nb| overlap(bb, **nb, air)).count();
        let others = result.iter().enumerate().filter(|(oi, _)| *oi != ei).filter_map(|(_, b)| b.as_ref());
        let mut lines = all_pts.iter().enumerate().filter(|(oi, op)| *oi != ei && box_hits_path(bb, op)).count();
        if m.edges.get(ei).is_some_and(|e| e.card.is_some()) {
            lines += all_pts.get(ei).map_or(0, |pts| pts.windows(2).filter(|w| matches!(w, [p, q] if seg_hits_box(*p, *q, bb, 0.0))).count());
        }
        (over + others.filter(|pb| overlap(bb, **pb, air)).count(), lines)
    };
    let mut tight: Vec<usize> = Vec::new();
    for (ei, e) in m.edges.iter().enumerate() {
        if e.lines.is_empty() || e.kind == "note" {
            continue;
        }
        let (w, h) = label_box_size(m, e);
        let pts = &e.points;
        let spots: &[f64] = if e.card.is_some() { &[0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8] } else { &[0.5, 0.3, 0.7] };
        let mut best: Option<(usize, B)> = None;
        for bb in label_spots(e, w, h, spots) {
            let (over, lines) = hits(bb, ei, &result);
            if best.is_none_or(|b| over + lines < b.0) {
                best = Some((over + lines, bb));
            }
            if over + lines == 0 {
                break;
            }
        }
        if best.is_some_and(|b| b.0 > 0) {
            tight.push(ei);
        }
        let chosen = best.map_or_else(
            || {
                let (x, y) = pts.at(0);
                (x + 6.0, y, w, h)
            },
            |b| b.1,
        );
        put(&mut result, ei, Some(chosen));
    }
    let close: Vec<f64> = (0..=24).flat_map(|k| [0.5 + 0.02 * f64::from(k), 0.5 - 0.02 * f64::from(k)]).collect();
    for ei in tight {
        let (Some(e), Some(now)) = (m.edges.get(ei), result.get(ei).copied().flatten()) else { continue };
        // of two free spots the one off its own line and with some air to the others
        let near = |bb: B| hits((bb.0 - 3.0, bb.1, bb.2 + 6.0, bb.3), ei, &result).1 + usize::from(box_hits_path(bb, &e.points));
        let bad = |bb: B| (hits(bb, ei, &result), near(bb));
        let mut best = (bad(now), now);
        for bb in label_spots(e, now.2, now.3, &close) {
            let h = bad(bb);
            if h < best.0 {
                best = (h, bb);
            }
        }
        put(&mut result, ei, Some(best.1));
    }
    for (e, r) in m.edges.iter_mut().zip(result) {
        if r.is_some() {
            e.label_box = r;
        }
    }
}

/// Spots for a label of `w` x `h` beside its line, the best piece first; `along`: where on each piece.
fn label_spots(e: &Edge, w: f64, h: f64, along: &[f64]) -> Vec<B> {
    let pts = &e.points;
    let mut segs: Vec<usize> = (0..pts.len().saturating_sub(1)).collect();
    if e.route != Route::Down {
        segs.sort_by(|a, b| {
            let la = seg_len(pts.at(*a), pts.at(*a + 1));
            let lb = seg_len(pts.at(*b), pts.at(*b + 1));
            lb.partial_cmp(&la).unwrap_or(std::cmp::Ordering::Equal)
        });
    } else if e.card.is_some() {
        segs.reverse(); // the piece that enters the entity `to` is the relation's own; lanes lie close together
    }
    let mut out = Vec::new();
    for k in segs {
        let (p1, p2) = (pts.at(k), pts.at(k + 1));
        if seg_len(p1, p2) < 16.0 {
            continue;
        }
        for t in along {
            let (x, y) = (p1.0 + (p2.0 - p1.0) * t, p1.1 + (p2.1 - p1.1) * t);
            if (p1.0 - p2.0).abs() < 0.5 {
                out.extend([(x + 6.0, y - h / 2.0, w, h), (x - 6.0 - w, y - h / 2.0, w, h)]);
            } else {
                out.extend([(x - w / 2.0, y - 4.0 - h, w, h), (x - w / 2.0, y + 4.0, w, h)]);
            }
        }
    }
    out
}

/// Labels with the line of another edge behind them: `(edge of the line, edge of the label)`.
pub(super) fn covered(m: &Model) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (li, e) in m.edges.iter().enumerate() {
        let Some(bb) = e.label_box else { continue };
        out.extend(m.edges.iter().enumerate().filter(|(oi, o)| *oi != li && box_hits_path(bb, &o.points)).map(|(oi, _)| (oi, li)));
    }
    out
}

// ---------------------------------------------------------------------------------------------- sequence layout

pub(super) fn sequence_layout(m: &mut Model) {
    let np = m.nodes.len();
    let ws: Vec<f64> = m.nodes.iter().map(|n| n.w).collect();
    let hs: Vec<f64> = m.nodes.iter().map(|n| n.h).collect();
    let mut gaps: Vec<f64> = (0..np.saturating_sub(1)).map(|k| (ws.at(k) / 2.0 + ws.at(k + 1) / 2.0 + 48.0).max(150.0)).collect();
    for e in &m.edges {
        if e.kind == "note" {
            continue;
        }
        let (a, b) = (e.from.min(e.to), e.from.max(e.to));
        let lw = e.lines.iter().map(|l| text_w(l, FONT_EDGE)).fold(0.0, f64::max);
        if a == b {
            if a < gaps.len() {
                let v = gaps.at(a).max(lw + 70.0);
                put(&mut gaps, a, v);
            }
            continue;
        }
        let need = lw + 40.0;
        let have: f64 = (a..b).map(|k| gaps.at(k)).sum();
        if have < need {
            for k in a..b {
                let v = gaps.at(k) + (need - have) / (b - a) as f64;
                put(&mut gaps, k, v);
            }
        }
    }
    let mut xs: Vec<f64> = Vec::new();
    let mut at = MARGIN + ws.at(0) / 2.0;
    for k in 0..np {
        xs.push(at);
        if k < gaps.len() {
            at += gaps.at(k);
        }
    }
    let top = MARGIN + if m.title.is_empty() { 0.0 } else { FONT_TITLE * LH + 12.0 };
    let head_h = hs.iter().copied().fold(0.0, f64::max);
    let geo: Vec<B> = (0..np).map(|k| (xs.at(k), top + head_h / 2.0, ws.at(k), head_h)).collect();
    let mut y = top + head_h + 36.0;
    for e in &mut m.edges {
        let (a, b) = (e.from, e.to);
        let lh = e.lines.len() as f64 * FONT_EDGE * LH;
        let lwid = e.lines.iter().map(|l| text_w(l, FONT_EDGE)).fold(f64::MIN, f64::max);
        if e.kind == "note" {
            let (lo, hi) = (a.min(b), a.max(b));
            let w = lwid + 20.0;
            let mut x0 = xs.at(lo) - if lo == hi { w / 2.0 } else { 30.0 };
            let mut x1 = xs.at(hi) + if lo == hi { w / 2.0 } else { 30.0 };
            if x1 - x0 < w {
                let mid = (x0 + x1) / 2.0;
                x0 = mid - w / 2.0;
                x1 = mid + w / 2.0;
            }
            e.note_box = Some((x0, y, x1 - x0, lh + 12.0));
            e.points = Vec::new();
            y += lh + 12.0 + 24.0;
        } else if a == b {
            y += lh + 6.0;
            let xa = xs.at(a);
            e.points = vec![(xa, y), (xa + 34.0, y), (xa + 34.0, y + 22.0), (xa, y + 22.0)];
            e.label_box = if e.lines.is_empty() { None } else { Some((xa + 40.0, y - lh / 2.0 + 4.0, lwid + 8.0, lh)) };
            y += 22.0 + 26.0;
        } else {
            y += lh + 6.0;
            e.points = vec![(xs.at(a), y), (xs.at(b), y)];
            if !e.lines.is_empty() {
                let w = lwid + 8.0;
                e.label_box = Some(((xs.at(a) + xs.at(b)) / 2.0 - w / 2.0, y - lh - 4.0, w, lh));
            }
            y += 30.0;
        }
    }
    m.geo = geo;
    m.seq_bottom = y + 8.0;
    m.crossings = 0;
}

// ---------------------------------------------------------------------------------------------- frame + checks

/// `(group id, box)` of every group with members, in the order of `groups`.
pub(super) fn group_boxes(m: &Model) -> Vec<(String, B)> {
    let mut out = Vec::new();
    for g in &m.groups {
        let members: Vec<B> = m.nodes.iter().enumerate().filter(|(_, n)| n.group.as_deref() == Some(g.id.as_str())).map(|(i, _)| m.geo.at(i)).collect();
        if members.is_empty() {
            continue;
        }
        let x0 = members.iter().map(|(cx, _, w, _)| cx - w / 2.0).fold(f64::MAX, f64::min) - GROUP_PAD;
        let y0 = members.iter().map(|(_, cy, _, h)| cy - h / 2.0).fold(f64::MAX, f64::min) - GROUP_PAD - GROUP_TITLE;
        let mut x1 = members.iter().map(|(cx, _, w, _)| cx + w / 2.0).fold(f64::MIN, f64::max) + GROUP_PAD;
        let y1 = members.iter().map(|(_, cy, _, h)| cy + h / 2.0).fold(f64::MIN, f64::max) + GROUP_PAD;
        x1 = x1.max(x0 + text_w(&g.label, FONT_EDGE + 1.0) + 2.0 * 10.0);
        out.push((g.id.clone(), (x0, y0, x1 - x0, y1 - y0)));
    }
    out
}

/// Shift everything so the drawing starts at the margin; title above. Sets `w`, `h`.
pub(super) fn frame(m: &mut Model) {
    let n = m.nodes.len();
    let mut boxes: Vec<B> = Vec::new();
    for (i, (cx, cy, w, h)) in m.geo.iter().enumerate() {
        if i < n {
            boxes.push((cx - w / 2.0, cy - h / 2.0, *w, *h));
        }
    }
    for e in &m.edges {
        boxes.extend(e.label_box);
        boxes.extend(e.note_box);
        boxes.extend(e.points.iter().map(|(x, y)| (*x, *y, 0.0, 0.0)));
    }
    boxes.extend(group_boxes(m).into_iter().map(|g| g.1));
    let minx = boxes.iter().map(|b| b.0).fold(f64::MAX, f64::min);
    let miny = boxes.iter().map(|b| b.1).fold(f64::MAX, f64::min);
    let top = m.margin() + if m.title.is_empty() { 0.0 } else { FONT_TITLE * m.line_h() + 12.0 };
    let dx = m.margin() - minx;
    let dy = if m.ty != "sequence" { top - miny } else { 0.0 };
    // shift_all
    for g in &mut m.geo {
        *g = (g.0 + dx, g.1 + dy, g.2, g.3);
    }
    for e in &mut m.edges {
        for p in &mut e.points {
            *p = (p.0 + dx, p.1 + dy);
        }
        for bb in [&mut e.label_box, &mut e.note_box].into_iter().flatten() {
            *bb = (bb.0 + dx, bb.1 + dy, bb.2, bb.3);
        }
    }
    if m.ty == "sequence" {
        m.seq_bottom += dy;
    }
    let boxes: Vec<B> = boxes.iter().map(|b| (b.0 + dx, b.1 + dy, b.2, b.3)).collect();
    let mut w = num::round0(boxes.iter().map(|b| b.0 + b.2).fold(f64::MIN, f64::max) + m.margin());
    let mut bottom = boxes.iter().map(|b| b.1 + b.3).fold(f64::MIN, f64::max);
    if m.ty == "sequence" {
        bottom = bottom.max(m.seq_bottom);
    }
    if !m.title.is_empty() {
        w = w.max(num::round0(text_w(&m.title, FONT_TITLE) + 2.0 * m.margin()));
    }
    if !m.note.is_empty() {
        bottom += 12.0 + m.edge_font() * m.line_h();
        w = w.max(num::round0(text_w(&m.note, m.edge_font()) + 2.0 * m.margin()));
    }
    m.w = num::round_int(w).unwrap_or(0);
    m.h = num::round_int(num::round0(bottom + m.margin())).unwrap_or(0);
}

fn reorder_fix(m: &Model, nid: &str) -> String {
    let other = if m.direction == "TB" { "LR" } else { "TB" };
    if m.order == "input" || !m.groups.is_empty() {
        format!(
            "move \"{nid}\" before or after its neighbours in \"nodes\" (the layout keeps that order in each layer), or set \"direction\": \"{other}\", or split the diagram."
        )
    } else {
        format!(
            "remove the cause by hand: set \"order\": \"input\" and list \"{nid}\" before or after its neighbours in \"nodes\", or set \"direction\": \"{other}\", or split the diagram."
        )
    }
}

fn shared_run(p1: P, q1: P, p2: P, q2: P) -> f64 {
    let sorted = |a: f64, b: f64| (a.min(b), a.max(b));
    let (a, b);
    if (p1.0 - q1.0).abs() < 0.5 && (p2.0 - q2.0).abs() < 0.5 && (p1.0 - p2.0).abs() < 2.0 {
        a = sorted(p1.1, q1.1);
        b = sorted(p2.1, q2.1);
    } else if (p1.1 - q1.1).abs() < 0.5 && (p2.1 - q2.1).abs() < 0.5 && (p1.1 - p2.1).abs() < 2.0 {
        a = sorted(p1.0, q1.0);
        b = sorted(p2.0, q2.0);
    } else {
        return 0.0;
    }
    a.1.min(b.1) - a.0.max(b.0)
}

/// `(problems, warnings)` of the drawn layout.
pub(super) fn check_layout(m: &Model) -> (Vec<Problem>, Vec<Problem>) {
    let mut problems: Vec<Problem> = Vec::new();
    let mut warnings: Vec<Problem> = Vec::new();
    let real = m.nodes.len();
    let boxes: Vec<B> = (0..real).map(|i| node_box(m, i)).collect();
    for i in 0..real {
        for j in i + 1..real {
            if overlap(boxes.at(i), boxes.at(j), 4.0) {
                problems.push(Problem::new(
                    "L01",
                    format!("nodes \"{}\" and \"{}\"", m.id(i), m.id(j)),
                    "the nodes overlap.",
                    reorder_fix(m, m.id(j)),
                ));
            }
        }
    }
    for (gid, gb) in group_boxes(m) {
        for (i, n) in m.nodes.iter().enumerate() {
            if n.group.as_deref() != Some(gid.as_str()) && overlap(gb, boxes.at(i), 0.0) {
                problems.push(Problem::new(
                    "L01",
                    format!("group \"{gid}\""),
                    format!("node \"{}\" of another group lies inside it.", n.id),
                    "list the nodes of each group together, or put the node in this group.",
                ));
            }
        }
    }
    let seq = m.ty == "sequence";
    for e in &m.edges {
        let pts = &e.points;
        let name = format!("edge {}->{}", m.id(e.from), m.id(e.to));
        for k in 0..pts.len().saturating_sub(1) {
            for i in 0..real {
                if (i == e.from || i == e.to) && seq {
                    continue;
                }
                let own = (i == e.from && k == 0) || (i == e.to && k + 2 == pts.len());
                if own {
                    continue;
                }
                if !seq && seg_hits_box(pts.at(k), pts.at(k + 1), boxes.at(i), 2.0) {
                    problems.push(Problem::new("L02", &name, format!("the edge runs over node \"{}\".", m.id(i)), reorder_fix(m, m.id(i))));
                    break;
                }
            }
        }
        if let Some(lb) = e.label_box {
            for i in 0..real {
                if overlap(lb, boxes.at(i), 1.0) {
                    problems.push(Problem::new(
                        "L03",
                        &name,
                        format!("the edge label overlaps node \"{}\".", m.id(i)),
                        "shorten the edge label to 1-3 words, or move the detail into \"items\".",
                    ));
                    break;
                }
            }
        }
    }
    let labels: Vec<(&Edge, B)> = m.edges.iter().filter_map(|e| e.label_box.or(e.note_box).map(|b| (e, b))).collect();
    for i in 0..labels.len() {
        for j in i + 1..labels.len() {
            if let (Some((a, ba)), Some((b, bb))) = (labels.get(i), labels.get(j))
                && overlap(*ba, *bb, 1.0)
            {
                problems.push(Problem::new(
                    "L03",
                    format!("edges {}->{} and {}->{}", m.id(a.from), m.id(a.to), m.id(b.from), m.id(b.to)),
                    "the two labels overlap.",
                    "shorten one label, or drop a label the reader does not need.",
                ));
            }
        }
    }
    if !seq {
        let mut segs: Vec<(usize, P, P)> = Vec::new();
        for (ei, e) in m.edges.iter().enumerate() {
            for w in e.points.windows(2) {
                if let [p, q] = w {
                    segs.push((ei, *p, *q));
                }
            }
        }
        let mut seen: Vec<(usize, usize)> = Vec::new();
        for i in 0..segs.len() {
            for j in i + 1..segs.len() {
                let (Some((i1, p1, q1)), Some((i2, p2, q2))) = (segs.get(i), segs.get(j)) else { continue };
                let (Some(e1), Some(e2)) = (m.edges.get(*i1), m.edges.get(*i2)) else { continue };
                let one_end = e1.from == e2.from || e1.to == e2.to;
                // relations have their own ends, so even two of the same entity never share a line
                if i1 == i2 || (one_end && m.ty != "er") {
                    continue;
                }
                if shared_run(*p1, *q1, *p2, *q2) > 12.0 && !seen.contains(&(*i1, *i2)) {
                    seen.push((*i1, *i2));
                    problems.push(Problem::new(
                        "L05",
                        format!("edges {}->{} and {}->{}", m.id(e1.from), m.id(e1.to), m.id(e2.from), m.id(e2.to)),
                        "the two edges run on the same line.",
                        reorder_fix(m, m.id(e2.to)),
                    ));
                }
            }
        }
    }
    if m.crossings > 2 {
        warnings.push(Problem::new(
            "W01",
            "layout",
            format!("{} edge crossings.", m.crossings),
            format!("try \"direction\": \"{}\", or split the diagram.", if m.direction == "TB" { "LR" } else { "TB" }),
        ));
    }
    let covered = covered(m);
    if !covered.is_empty() {
        let name = |ei: usize| m.edges.get(ei).map_or_else(String::new, |e| format!("{}->{}", m.id(e.from), m.id(e.to)));
        let list: Vec<String> = covered.iter().take(3).map(|(line, label)| format!("{} behind the label of {}", name(*line), name(*label))).collect();
        let more = if covered.len() > 3 { format!(" and {} more", covered.len() - 3) } else { String::new() };
        warnings.push(Problem::new(
            "W05",
            "layout",
            format!("a line runs behind the label of another one: {}{more}.", list.join("; ")),
            "look at the picture; if a label can be read as the label of the wrong line, shorten it, drop it or move its words into the next step.",
        ));
    }
    (problems, warnings)
}
