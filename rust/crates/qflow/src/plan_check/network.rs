//! The links between the tasks that hold work: loops, critical path, slack.
//!
//! Slack is counted on the planned dates: how many working days a task can move with everything behind it moving only
//! when something forces it, before the last day of the plan moves. Work days are those of the owners of each task. Two
//! things force a task: its links, and the person who first has to finish another task. The second is not in the file: a
//! person is taken to do their tasks in the planned order (`--links-only` leaves it out).
//!
//! A link between two parents holds for every task of one and every task of the other. These pairs are never listed: a
//! parent has one node that comes after all its tasks and one that comes before them, and a link joins two such nodes.

use super::{Kind, Link, Plan, Task};
use crate::sheet::{Day, chain, iso, some};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Span = (Day, Day);

/// Steps of the critical path or of a loop that are printed without `--all`.
const MAX_STEPS: usize = 25;

/// Whether a link holds. `same`: the next task may start on the day the predecessor ends.
pub fn holds(plan: &Plan, t: &Task, l: Link, same: bool, pred: Span, succ: Span) -> bool {
    let ((ps, pe), (ss, se)) = (pred, succ);
    // `from`: first day that is free; `at`: the day that must not come too early
    let (from, at) = match l.kind {
        Kind::Fs => (if same { pe } else { pe + 1 }, ss),
        Kind::Ss => (ps, ss),
        Kind::Ff => (pe, se),
    };
    if l.lag >= 0 {
        at >= from && (l.lag == 0 || plan.days(t, from, at - 1) >= l.lag)
    } else {
        at >= from || plan.days(t, at, from - 1) <= -l.lag
    }
}

/// A link of the file: `succ` waits for `link.pred`. Both are rows; a parent stands for every task below it.
struct Wait {
    succ: usize,
    link: Link,
}

/// The same person does one after the other; no link in the file.
struct Turn {
    pred: usize,
    succ: usize,
    person: usize,
}

/// One line of the graph of `3 n` nodes: the tasks, the ends of the parents (`n + i`), their starts (`2 n + i`).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Edge {
    from: usize,
    to: usize,
    link: bool,
}

pub struct Net {
    people: bool,
    waits: Vec<Wait>,
    /// Row -> the `waits` in which it is the predecessor, and in which it waits.
    after: Vec<Vec<usize>>,
    before: Vec<Vec<usize>>,
    turns: Vec<Turn>,
    /// Rows that wait for their own parent or child: (row, the other).
    own: Vec<(usize, usize)>,
    edges: Vec<Edge>,
    /// Nodes in an order where a predecessor comes first; `None` with a loop.
    order: Option<Vec<usize>>,
    /// Of each task: how full its days are, and a number for the work days of its owners.
    density: Vec<f64>,
    calendar: Vec<usize>,
}

/// Predecessors first, and the nodes of a loop or behind one, which have no place in the order.
fn sorted(n: usize, edges: impl Iterator<Item = (usize, usize)>) -> (Vec<usize>, Vec<bool>) {
    let mut wait = vec![0_usize; n];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (from, to) in edges {
        if let (Some(w), Some(v)) = (wait.get_mut(to), next.get_mut(from)) {
            *w += 1;
            v.push(to);
        }
    }
    let mut out: Vec<usize> = (0..n).filter(|i| wait.get(*i) == Some(&0)).collect();
    let mut at = 0;
    while let Some(i) = out.get(at).copied() {
        at += 1;
        for s in next.get(i).into_iter().flatten() {
            if let Some(w) = wait.get_mut(*s) {
                *w -= 1;
                if *w == 0 {
                    out.push(*s);
                }
            }
        }
    }
    (out, wait.iter().map(|w| *w > 0).collect())
}

/// One loop, each waiting for the one before it; empty when there is none. `tasks` = the nodes that are tasks.
fn one_loop(n: usize, tasks: usize, edges: &[Edge]) -> Vec<usize> {
    // only what is neither before nor behind every loop
    let (_, behind) = sorted(n, edges.iter().map(|e| (e.from, e.to)));
    let (_, ahead) = sorted(n, edges.iter().map(|e| (e.to, e.from)));
    let core = |i: usize| behind.get(i) == Some(&true) && ahead.get(i) == Some(&true);
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges.iter().filter(|e| core(e.from) && core(e.to)) {
        if let Some(v) = next.get_mut(e.from) {
            v.push(e.to);
        }
    }
    // shortest way back to each start
    let mut best: Vec<usize> = Vec::new();
    for start in (0..tasks).filter(|i| core(*i)) {
        let mut from: HashMap<usize, usize> = HashMap::new();
        let mut queue = vec![start];
        let mut at = 0;
        while let Some(i) = queue.get(at).copied() {
            at += 1;
            if from.contains_key(&start) {
                break;
            }
            for s in next.get(i).into_iter().flatten() {
                if !from.contains_key(s) {
                    from.insert(*s, i);
                    queue.push(*s);
                }
            }
        }
        if from.contains_key(&start) {
            let mut way = vec![start];
            let mut i = start;
            while let Some(p) = from.get(&i).copied().filter(|p| *p != start) {
                way.push(p);
                i = p;
            }
            way.reverse();
            let first = way.iter().enumerate().min_by_key(|(_, i)| **i).map_or(0, |(at, _)| at);
            way.rotate_left(first);
            if best.is_empty() || way.len() < best.len() {
                best = way;
            }
        }
    }
    best
}

/// Task after task of one person. A task that fills less than half of its days runs beside the others.
fn turns(plan: &Plan, density: &[f64]) -> Vec<Turn> {
    let mut mine: Vec<Vec<(Span, usize)>> = vec![Vec::new(); plan.people.len()];
    for (k, t) in plan.leaves().filter(|(k, t)| t.work() > 0.0 && density.get(*k).is_some_and(|d| *d >= 0.5)) {
        for i in &t.owners {
            if let (Some(list), Some(span)) = (mine.get_mut(*i), t.span()) {
                list.push((span, k));
            }
        }
    }
    let mut out = Vec::new();
    for (person, (list, p)) in mine.iter_mut().zip(&plan.people).enumerate() {
        if p.group || p.capacity > 1.0 {
            continue;
        }
        list.sort_unstable();
        // the first end among the tasks from here on: what starts after it has a third task before it
        let mut ends: Vec<Day> = list.iter().map(|x| x.0.1).collect();
        for k in (1..ends.len()).rev() {
            if let (Some(b), Some(a)) = (ends.get(k).copied(), ends.get_mut(k - 1)) {
                *a = b.min(*a);
            }
        }
        for ((_, end), pred) in list.iter() {
            let at = list.partition_point(|x| x.0.0 <= *end);
            let Some(first_end) = ends.get(at) else { continue };
            for (_, succ) in list.iter().skip(at).take_while(|x| x.0.0 <= *first_end) {
                out.push(Turn { pred: *pred, succ: *succ, person });
            }
        }
    }
    out
}

/// Tasks whose owners are off on the same days get the same number.
fn calendars(plan: &Plan) -> Vec<usize> {
    let mut seen: BTreeMap<BTreeSet<&BTreeSet<Day>>, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for t in &plan.tasks {
        let off: BTreeSet<&BTreeSet<Day>> = plan.owners(t).map(|(_, p)| &p.off).collect();
        // one owner without a day off works on every day
        let off = if off.iter().any(|o| o.is_empty()) { BTreeSet::new() } else { off };
        let n = seen.len();
        out.push(*seen.entry(off).or_insert(n));
    }
    out
}

fn same_day(a: f64, b: f64) -> bool {
    a + b <= 1.001
}

/// How late the tasks of one row can be: what a predecessor of the row has to know about them.
#[derive(Default)]
struct Late {
    /// Planned start -> (density, latest start) of the tasks, by density.
    starts: BTreeMap<Day, Vec<(f64, Day)>>,
    /// The first latest start of each planned start.
    firsts: Vec<(Day, Day)>,
    /// Number of the calendar -> (a task with it, first latest start, first latest end).
    calendars: BTreeMap<usize, (usize, Day, Day)>,
}

impl Late {
    /// The last day on which a predecessor with this end and density may end.
    fn limit(&self, end: Day, density: f64) -> Option<Day> {
        let others = self.firsts.iter().find(|(planned, _)| *planned != end).map(|x| x.1 - 1);
        // half a day and half a day share one day; so does a milestone
        let near = self.starts.get(&end).into_iter().flatten().map(|(d, late)| if same_day(density, *d) { *late } else { late - 1 }).min();
        others.into_iter().chain(near).min()
    }
}

/// The best predecessor of a task: free days, person, the later end first, row.
type Best = (i64, Option<usize>, Reverse<Day>, usize);

/// What decides which task of a row is the best predecessor: the link, the dates of the successor, its density when it
/// may share a day, its calendar when there is a lag.
type Question = (usize, u8, i64, Span, u64, usize);

impl Net {
    /// `people`: the order of the tasks of one person counts too.
    pub fn new(plan: &Plan, people: bool) -> Net {
        let n = plan.tasks.len();
        let leaf = |i: usize| plan.tasks.get(i).is_some_and(Task::leaf);
        let end_of = |i: usize| if leaf(i) { i } else { n + i };
        let start_of = |i: usize| if leaf(i) { i } else { 2 * n + i };
        let (mut waits, mut own, mut edges) = (Vec::new(), Vec::new(), Vec::new());
        let (mut after, mut before) = (vec![Vec::new(); n], vec![Vec::new(); n]);
        for (i, t) in plan.tasks.iter().enumerate() {
            if let Some(p) = t.parent {
                edges.push(Edge { from: end_of(i), to: n + p, link: false });
                edges.push(Edge { from: 2 * n + p, to: start_of(i), link: false });
            }
            for l in &t.links {
                if l.pred == i || plan.above(i, l.pred) || plan.above(l.pred, i) {
                    own.push((i, l.pred));
                    continue;
                }
                if let (Some(a), Some(b)) = (after.get_mut(l.pred), before.get_mut(i)) {
                    a.push(waits.len());
                    b.push(waits.len());
                }
                waits.push(Wait { succ: i, link: *l });
                edges.push(Edge { from: end_of(l.pred), to: start_of(i), link: true });
            }
        }
        let density: Vec<f64> = plan.tasks.iter().map(|t| if t.leaf() { plan.density(t) } else { 1.0 }).collect();
        let sort = |turns: &[Turn]| {
            let (order, _) = sorted(3 * n, edges.iter().map(|e| (e.from, e.to)).chain(turns.iter().map(|t| (t.pred, t.succ))));
            (order.len() == 3 * n).then_some(order)
        };
        let mut order = sort(&[]);
        let mut by_person = Vec::new();
        if people && order.is_some() {
            by_person = turns(plan, &density);
            match sort(&by_person) {
                Some(o) => order = Some(o),
                // dates that contradict a link (PL04): the links alone decide
                None => by_person.clear(),
            }
        }
        Net { people, waits, after, before, turns: by_person, own, edges, order, density, calendar: calendars(plan) }
    }

    /// (line, id, text) of every loop, at most 10.
    pub fn loops(&self, plan: &Plan, all: bool) -> Vec<(usize, String, String)> {
        let row = |i: usize| plan.tasks.get(i).map_or((0, String::new()), |t| (t.line, t.id.clone()));
        let mut out = Vec::new();
        for (i, other) in &self.own {
            let (line, id) = row(*i);
            let what = if i == other { "itself".to_owned() } else { format!("{}, the parent or child of it", row(*other).1) };
            out.push((line, id, format!("waits for {what}")));
        }
        if self.order.is_some() {
            return out;
        }
        let n = plan.tasks.len();
        let mut edges = self.edges.clone();
        while out.len() < 10 {
            let mut way = one_loop(3 * n, n, &edges);
            let Some(first) = way.first().copied() else { break };
            let ids = plan.ids(&way); // the nodes of parents have no id here
            let mut names: Vec<String> =
                ids.iter().chain([&row(first).1]).enumerate().map(|(k, id)| if k == 0 { id.clone() } else { format!(" → {id}") }).collect();
            if all {
                names = vec![names.concat()];
            }
            let (line, id) = row(first);
            out.push((line, id, format!("the predecessors form a loop: {}", chain(&names, MAX_STEPS))));
            // the last link of this loop goes, to find the next one
            way.push(first);
            let link = |x: &[usize]| edges.iter().find(|e| e.link && x == [e.from, e.to]).copied();
            let Some(cut) = way.windows(2).rev().find_map(link) else { break };
            edges.retain(|e| *e != cut);
        }
        out
    }

    /// The row and the rows above it.
    fn up(plan: &Plan, i: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(i), |i| plan.tasks.get(*i).and_then(|t| t.parent))
    }

    fn late(&self, plan: &Plan, row: usize, latest: &[Option<Span>]) -> Late {
        let mut out = Late::default();
        for i in plan.leaves_of(row) {
            let (Some(Some((start, end))), Some(t)) = (latest.get(i), plan.tasks.get(i)) else { continue };
            let (Some(planned), Some(density), Some(calendar)) = (t.start, self.density.get(i), self.calendar.get(i)) else { continue };
            out.starts.entry(planned).or_default().push((*density, *start));
            let c = out.calendars.entry(*calendar).or_insert((i, *start, *end));
            *c = (c.0, c.1.min(*start), c.2.min(*end));
        }
        for list in out.starts.values_mut() {
            // tasks of one density: only the first counts
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            list.dedup_by(|b, a| a.0.total_cmp(&b.0).is_eq());
        }
        out.firsts = out.starts.iter().filter_map(|(d, l)| Some((*d, l.iter().map(|x| x.1).min()?))).collect();
        out.firsts.sort_unstable_by_key(|x| x.1);
        out
    }

    /// The critical path with the free days before each task, and the slack of every task with dates.
    pub fn answer(&self, plan: &Plan) -> (Vec<Step>, BTreeMap<usize, i64>) {
        let mut slack = BTreeMap::new();
        let Some(order) = &self.order else { return (Vec::new(), slack) };
        let Some(end) = plan.leaves().filter_map(|(_, t)| t.span()).map(|s| s.1).max() else { return (Vec::new(), slack) };
        let n = plan.tasks.len();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
        for t in &self.turns {
            if let Some(v) = next.get_mut(t.pred) {
                v.push(t.succ);
            }
        }
        let mut latest: Vec<Option<Span>> = vec![None; n];
        let mut late: HashMap<usize, Late> = HashMap::new();
        for node in order.iter().rev() {
            // a parent after all its tasks, a task after itself
            let row = if *node < n { *node } else { node.saturating_sub(2 * n) };
            let waits = |of: &Vec<Vec<usize>>| of.get(row).is_some_and(|w| !w.is_empty());
            if *node >= 2 * n && waits(&self.before) {
                late.insert(row, self.late(plan, row, &latest));
            }
            let Some((t, span)) = plan.tasks.get(*node).filter(|t| t.leaf()).and_then(|t| Some((t, t.span()?))) else { continue };
            let density = self.density.get(*node).copied().unwrap_or(1.0);
            // the last day it may end, and the links that need a look at the calendar
            let mut last = end;
            let mut rest: BTreeMap<(u8, i64, usize), (Link, usize, Span)> = BTreeMap::new();
            for w in Self::up(plan, *node).filter_map(|i| self.after.get(i)).flatten().filter_map(|k| self.waits.get(*k)) {
                let Some(late) = late.get(&w.succ) else { continue };
                if w.link.kind == Kind::Fs && w.link.lag == 0 {
                    last = last.min(late.limit(span.1, density).unwrap_or(end));
                    continue;
                }
                for (calendar, (task, start, end)) in &late.calendars {
                    let r = rest.entry((w.link.kind as u8, w.link.lag, *calendar)).or_insert((w.link, *task, (*start, *end)));
                    r.2 = (r.2.0.min(*start), r.2.1.min(*end));
                }
            }
            for s in next.get(*node).into_iter().flatten() {
                last = last.min(latest.get(*s).copied().flatten().map_or(end, |s| s.0 - 1));
            }
            let fits = |at: Span| {
                at.1 <= last && rest.values().all(|(l, s, late)| plan.tasks.get(*s).is_none_or(|s| holds(plan, s, *l, false, at, *late)))
            };
            let (days, at) = shift(plan, t, span, i64::MAX, fits);
            slack.insert(*node, days);
            if let Some(l) = latest.get_mut(*node) {
                *l = Some(at);
            }
            if waits(&self.before) {
                late.insert(row, self.late(plan, row, &latest));
            }
        }
        (self.path(plan, end), slack)
    }

    /// Back from the last day along the predecessor that leaves the fewest free days.
    fn path(&self, plan: &Plan, end: Day) -> Vec<Step> {
        let mut turns: HashMap<usize, Vec<&Turn>> = HashMap::new();
        for t in &self.turns {
            turns.entry(t.succ).or_default().push(t);
        }
        let mut rows: HashMap<usize, Vec<(Day, usize)>> = HashMap::new();
        let mut known: HashMap<Question, Option<Best>> = HashMap::new();
        // task -> its best predecessor and the length of the way to it
        let mut done: HashMap<usize, (Option<Best>, usize)> = HashMap::new();
        let mut best: Option<(usize, usize)> = None;
        for (last, _) in plan.leaves().filter(|(_, t)| t.span().is_some_and(|s| s.1 == end)) {
            let mut way = Vec::new();
            let mut at = last;
            while !done.contains_key(&at) {
                let Some((t, span)) = plan.tasks.get(at).and_then(|t| Some((t, t.span()?))) else { break };
                let mut b: Option<Best> = None;
                for w in Self::up(plan, at).filter_map(|i| self.before.get(i)).flatten().filter_map(|k| self.waits.get(*k)) {
                    let density = if w.link.kind == Kind::Fs && w.link.lag == 0 { self.density.get(at).copied().unwrap_or(1.0) } else { 0.0 };
                    let calendar = if w.link.lag == 0 { 0 } else { self.calendar.get(at).copied().unwrap_or(0) };
                    let ask = (w.link.pred, w.link.kind as u8, w.link.lag, span, density.to_bits(), calendar);
                    let found = known.entry(ask).or_insert_with(|| {
                        let list = rows.entry(w.link.pred).or_insert_with(|| by_end(plan, w.link.pred));
                        self.nearest(plan, list, w.link, (t, span, density), end)
                    });
                    b = b.into_iter().chain(*found).min();
                }
                for turn in turns.get(&at).into_iter().flatten() {
                    let Some((p, s)) = plan.tasks.get(turn.pred).and_then(|p| Some((p, p.span()?))) else { continue };
                    let (free, _) = shift(plan, p, s, i64::MAX, |s| s.1 <= end && s.1 < span.0);
                    b = b.into_iter().chain([(free, Some(turn.person), Reverse(s.1), turn.pred)]).min();
                }
                way.push((at, b));
                match b {
                    Some((_, _, _, pred)) => at = pred,
                    None => break,
                }
            }
            for (at, b) in way.into_iter().rev() {
                let before = b.and_then(|b| done.get(&b.3)).map_or(0, |d| d.1);
                done.insert(at, (b, before + 1));
            }
            let length = done.get(&last).map_or(0, |d| d.1);
            if best.is_none_or(|(_, n)| length > n) {
                best = Some((last, length));
            }
        }
        let mut out = Vec::new();
        let mut at = best.map(|b| b.0);
        while let Some((task, (b, _))) = at.and_then(|i| Some((i, done.get(&i)?))) {
            out.push(Step { task, free: b.map_or(0, |b| b.0), person: b.and_then(|b| b.1) });
            at = b.map(|b| b.3);
        }
        out.reverse();
        out
    }

    /// The task of a row (`list`, the last end first) that can move least before it pushes `t`.
    fn nearest(&self, plan: &Plan, list: &[(Day, usize)], link: Link, (t, span, density): (&Task, Span, f64), end: Day) -> Option<Best> {
        let mut best: Option<Best> = None;
        for (_, i) in list {
            let Some((p, own)) = plan.tasks.get(*i).and_then(|p| Some((p, p.span()?))) else { continue };
            let same = link.kind == Kind::Fs && link.lag == 0 && own.1 == span.0 && same_day(self.density.get(*i).copied().unwrap_or(1.0), density);
            let most = best.map_or(i64::MAX, |b| b.0);
            let (free, _) = shift(plan, p, own, most, |s| s.1 <= end && holds(plan, t, link, same, s, span));
            best = best.into_iter().chain([(free, None, Reverse(own.1), *i)]).min();
        }
        best
    }

    /// The lines of the report about path and slack.
    pub fn lines(&self, plan: &Plan, path: &[Step], slack: &BTreeMap<usize, i64>, all: bool) -> Vec<String> {
        if self.order.is_none() {
            return vec!["Critical path: not computed, the predecessors form a loop (PL03)".into()];
        }
        if self.waits.is_empty() || path.is_empty() {
            return vec!["Critical path: not computed, no predecessor with dates in the plan".into()];
        }
        let name = |i: &usize| plan.tasks.get(*i).map_or(String::new(), |t| t.id.clone());
        let mut way: Vec<String> = Vec::new();
        for s in path {
            let mut why: Vec<String> = Vec::new();
            why.extend(s.person.and_then(|p| plan.people.get(p)).map(|p| p.name.clone()));
            why.extend((s.free > 0).then(|| format!("{} free", s.free)));
            let arrow = match (way.is_empty(), why.is_empty()) {
                (true, _) => String::new(),
                (_, true) => " → ".into(),
                _ => format!(" →({})→ ", why.join(", ")),
            };
            way.push(arrow + &name(&s.task));
        }
        let way = if all { way.concat() } else { chain(&way, MAX_STEPS) };
        let end = path.last().and_then(|s| plan.tasks.get(s.task)).and_then(|t| t.end).map_or(String::new(), iso);
        let mut out = vec![format!("Critical path to {end} ({} tasks): {way}", path.len())];
        let on: BTreeSet<usize> = path.iter().map(|s| s.task).collect();
        let on_path = |i: &usize| on.contains(i);
        let zero: Vec<String> = slack.iter().filter(|(i, n)| **n == 0 && !on_path(i)).map(|(i, _)| name(i)).collect();
        if !zero.is_empty() {
            out.push(format!("No slack either: {}", some(&zero, 12)));
        }
        let mut rest: Vec<(i64, usize)> = slack.iter().filter(|(_, n)| **n > 0).map(|(i, n)| (*n, *i)).collect();
        rest.sort_unstable();
        if !rest.is_empty() {
            let rest: Vec<String> = rest.iter().map(|(n, i)| format!("{} {n}", name(i))).collect();
            let by = if self.people { "links, and each person in the planned order" } else { "links only" };
            out.push(format!("Slack in working days, smallest first ({by}): {}", some(&rest, 12)));
        }
        out
    }
}

/// One task of the critical path and what stands before it.
pub struct Step {
    pub task: usize,
    /// Working days the task before could still move.
    pub free: i64,
    /// The task before is the last one of this person, not a predecessor in the file.
    pub person: Option<usize>,
}

/// The tasks of a row that have dates, the last end first.
fn by_end(plan: &Plan, row: usize) -> Vec<(Day, usize)> {
    let mut out: Vec<(Day, usize)> =
        plan.leaves_of(row).into_iter().filter_map(|i| Some((plan.tasks.get(i)?.span()?.1, i))).collect();
    out.sort_unstable_by_key(|x| (Reverse(x.0), x.1));
    out
}

/// The most working days a task can move while `fits` holds, and where it then stands. More than `most` is not counted.
fn shift(plan: &Plan, t: &Task, span: Span, most: i64, fits: impl Fn(Span) -> bool) -> (i64, Span) {
    let step = |mut d: Day| {
        for _ in 0..400 {
            d += 1;
            if plan.open(t, d) {
                break;
            }
        }
        d
    };
    let (mut n, mut at) = (0, span);
    loop {
        let next = (step(at.0), step(at.1));
        if n > 4000 || n > most || !fits(next) {
            return (n, at);
        }
        (n, at) = (n + 1, next);
    }
}
