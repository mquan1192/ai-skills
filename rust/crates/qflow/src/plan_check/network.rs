//! The links between the tasks that hold work: loops, critical path, slack.
//!
//! Slack is counted on the planned dates: how many working days a task can move with everything behind it moving only
//! when something forces it, before the last day of the plan moves. Work days are those of the owners of each task. Two
//! things force a task: its links, and the person who first has to finish another task. The second is not in the file: a
//! person is taken to do their tasks in the planned order (`--links-only` leaves it out).

use super::{Kind, Link, Plan, Task};
use crate::sheet::{Day, iso, some};
use std::collections::BTreeMap;

type Span = (Day, Day);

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

struct Edge {
    pred: usize,
    succ: usize,
    link: Link,
    same: bool,
    /// The same person does one after the other; no link in the file.
    person: Option<usize>,
}

pub struct Net {
    people: bool,
    /// Between leaves; a link to a parent counts for every task below it.
    edges: Vec<Edge>,
    /// Rows that wait for their own parent or child: (row, the other).
    own: Vec<(usize, usize)>,
    /// Leaves in an order where a predecessor comes first; `None` with a loop.
    order: Option<Vec<usize>>,
}

/// Predecessors first; `None` when a loop is left.
fn sorted(n: usize, edges: &[Edge]) -> Option<Vec<usize>> {
    let mut wait = vec![0_usize; n];
    for e in edges {
        if let Some(w) = wait.get_mut(e.succ) {
            *w += 1;
        }
    }
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges {
        if let Some(v) = next.get_mut(e.pred) {
            v.push(e.succ);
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
    (out.len() == n).then_some(out)
}

/// One loop, each waiting for the one before it; empty when there is none.
fn one_loop(n: usize, edges: &[Edge]) -> Vec<usize> {
    // shortest way back to each start; the graph of a plan is small
    let mut next: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for e in edges {
        next.entry(e.pred).or_default().push(e.succ);
    }
    let mut best: Vec<usize> = Vec::new();
    for start in 0..n {
        let mut from: BTreeMap<usize, usize> = BTreeMap::new();
        let mut queue = vec![start];
        let mut at = 0;
        while let Some(i) = queue.get(at).copied() {
            at += 1;
            if from.contains_key(&start) {
                break;
            }
            for s in next.get(&i).into_iter().flatten() {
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
fn turns(plan: &Plan) -> Vec<Edge> {
    let mut out = Vec::new();
    for (i, _) in plan.people.iter().enumerate().filter(|(_, p)| !p.group && p.capacity <= 1.0) {
        let mine: Vec<(usize, Span)> = plan
            .leaves()
            .filter(|(_, t)| t.owners.contains(&i) && t.work() > 0.0 && plan.density(t) >= 0.5)
            .filter_map(|(k, t)| Some((k, t.span()?)))
            .collect();
        for (pred, a) in &mine {
            for (succ, b) in mine.iter().filter(|(_, b)| b.0 > a.1) {
                // a third task between the two carries the order
                if !mine.iter().any(|(_, c)| c.0 > a.1 && c.1 < b.0) {
                    let link = Link { pred: *pred, kind: Kind::Fs, lag: 0 };
                    out.push(Edge { pred: *pred, succ: *succ, link, same: false, person: Some(i) });
                }
            }
        }
    }
    out
}

impl Net {
    /// `people`: the order of the tasks of one person counts too.
    pub fn new(plan: &Plan, people: bool) -> Net {
        let (mut edges, mut own) = (Vec::new(), Vec::new());
        for (i, t) in plan.tasks.iter().enumerate() {
            for l in &t.links {
                if l.pred == i || plan.above(i, l.pred) || plan.above(l.pred, i) {
                    own.push((i, l.pred));
                    continue;
                }
                for succ in plan.leaves_of(i) {
                    for pred in plan.leaves_of(l.pred) {
                        let (Some(p), Some(s)) = (plan.tasks.get(pred), plan.tasks.get(succ)) else { continue };
                        // half a day and half a day share one day; so does a milestone
                        let same = l.kind == Kind::Fs
                            && l.lag == 0
                            && p.end == s.start
                            && plan.density(p) + plan.density(s) <= 1.001;
                        edges.push(Edge { pred, succ, link: *l, same, person: None });
                    }
                }
            }
        }
        let n = plan.tasks.len();
        let mut order = sorted(n, &edges);
        if people && order.is_some() {
            let links = edges.len();
            edges.extend(turns(plan));
            match sorted(n, &edges) {
                Some(o) => order = Some(o),
                // dates that contradict a link (PL04): the links alone decide
                None => edges.truncate(links),
            }
        }
        Net { people, edges, own, order }
    }

    /// (line, id, text) of every loop, at most 10.
    pub fn loops(&self, plan: &Plan) -> Vec<(usize, String, String)> {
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
        let mut edges: Vec<Edge> = self.edges.iter().map(|e| Edge { ..*e }).collect();
        while out.len() < 10 {
            let way = one_loop(plan.tasks.len(), &edges);
            let (Some(first), Some(last)) = (way.first().copied(), way.last().copied()) else { break };
            let mut names = plan.ids(&way);
            names.push(row(first).1);
            let (line, id) = row(first);
            out.push((line, id, format!("the predecessors form a loop: {}", names.join(" → "))));
            edges.retain(|e| !(e.pred == last && e.succ == first));
        }
        out
    }

    /// The critical path with the free days before each task, and the slack of every task with dates.
    pub fn answer(&self, plan: &Plan) -> (Vec<Step>, BTreeMap<usize, i64>) {
        let mut slack = BTreeMap::new();
        let Some(order) = &self.order else { return (Vec::new(), slack) };
        let Some(end) = plan.leaves().filter_map(|(_, t)| t.span()).map(|s| s.1).max() else { return (Vec::new(), slack) };
        let mut after: BTreeMap<usize, Vec<&Edge>> = BTreeMap::new();
        for e in &self.edges {
            after.entry(e.pred).or_default().push(e);
        }
        let mut latest: BTreeMap<usize, Span> = BTreeMap::new();
        for i in order.iter().rev() {
            let Some((t, span)) = plan.tasks.get(*i).filter(|t| t.leaf()).and_then(|t| Some((t, t.span()?))) else { continue };
            let fits = |at: Span| {
                at.1 <= end
                    && after.get(i).into_iter().flatten().all(|e| match (plan.tasks.get(e.succ), latest.get(&e.succ)) {
                        (Some(s), Some(late)) => holds(plan, s, e.link, e.same, at, *late),
                        _ => true,
                    })
            };
            let (n, at) = shift(plan, t, span, fits);
            slack.insert(*i, n);
            latest.insert(*i, at);
        }
        (self.path(plan, end), slack)
    }

    /// Back from the last day along the predecessor that leaves the fewest free days.
    fn path(&self, plan: &Plan, end: Day) -> Vec<Step> {
        let mut best: Vec<Step> = Vec::new();
        for (last, _) in plan.leaves().filter(|(_, t)| t.span().is_some_and(|s| s.1 == end)) {
            let mut way = Vec::new();
            let mut at = last;
            while let Some((t, span)) = plan.tasks.get(at).and_then(|t| Some((t, t.span()?))) {
                let before = self
                    .edges
                    .iter()
                    .filter(|e| e.succ == at)
                    .filter_map(|e| {
                        let p = plan.tasks.get(e.pred)?;
                        let (free, _) = shift(plan, p, p.span()?, |s| s.1 <= end && holds(plan, t, e.link, e.same, s, span));
                        Some((free, e.person, std::cmp::Reverse(p.end), e.pred))
                    })
                    .min();
                way.push(Step { task: at, free: before.map_or(0, |b| b.0), person: before.and_then(|b| b.1) });
                match before {
                    Some((_, _, _, pred)) => at = pred,
                    None => break,
                }
            }
            way.reverse();
            if way.len() > best.len() {
                best = way;
            }
        }
        best
    }

    /// The lines of the report about path and slack.
    pub fn lines(&self, plan: &Plan, path: &[Step], slack: &BTreeMap<usize, i64>) -> Vec<String> {
        if self.order.is_none() {
            return vec!["Critical path: not computed, the predecessors form a loop (PL03)".into()];
        }
        if self.edges.iter().all(|e| e.person.is_some()) || path.is_empty() {
            return vec!["Critical path: not computed, no predecessor with dates in the plan".into()];
        }
        let name = |i: &usize| plan.tasks.get(*i).map_or(String::new(), |t| t.id.clone());
        let mut way = String::new();
        for s in path {
            let mut why: Vec<String> = Vec::new();
            why.extend(s.person.and_then(|p| plan.people.get(p)).map(|p| p.name.clone()));
            why.extend((s.free > 0).then(|| format!("{} free", s.free)));
            if !way.is_empty() {
                way.push_str(&if why.is_empty() { " → ".into() } else { format!(" →({})→ ", why.join(", ")) });
            }
            way.push_str(&name(&s.task));
        }
        let end = path.last().and_then(|s| plan.tasks.get(s.task)).and_then(|t| t.end).map_or(String::new(), iso);
        let mut out = vec![format!("Critical path to {end} ({} tasks): {way}", path.len())];
        let on_path = |i: &usize| path.iter().any(|s| s.task == *i);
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

/// The most working days a task can move while `fits` holds, and where it then stands.
fn shift(plan: &Plan, t: &Task, span: Span, fits: impl Fn(Span) -> bool) -> (i64, Span) {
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
        if n > 4000 || !fits(next) {
            return (n, at);
        }
        (n, at) = (n + 1, next);
    }
}
