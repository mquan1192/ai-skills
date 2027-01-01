//! `transcript-check quotes TEXT TRANSCRIPT…`: is each quote of a text in the transcript, and at the time the text
//! names? Compared without case, punctuation, spacing and width (NFKC), so 「在庫は、3件。」 and 在庫は３件 are one; words
//! and numbers count only whole.

mod find;
mod flat;

use super::checks::{is_cjk, quote, slow_time};
use super::{re, read, stamp, unreadable};
use find::{Quote, Said};
use flat::{Flat, Numbers, Token};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::{obj, out, re_static, text};
use std::collections::HashSet;

const MAX_ROWS: usize = 30;
/// Below this a text in quotation marks is a term, not a quote.
const MIN_WORDS: usize = 4;
const MIN_CJK: usize = 8;
/// Seconds that a time may be off.
const TOLERANCE: i64 = 10;
/// Seconds that `[…]` may leave out: what lies further apart are two quotes.
const MAX_GAP: f64 = 120.0;

re_static!(GAP, r"\s*(?:\[\s*(?:…|\.\.\.)\s*\]|\(\s*(?:…|\.\.\.)\s*\)|…+|\.{3,}|。{2,})\s*");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    [vec![&GAP], find::statics()].concat()
}

const SPEC: Spec = Spec::new(
    "q write transcript-check quotes",
    &[
        Opt::value("tolerance").int().help("seconds a time may be off (10)"),
        Opt::flag("all").help("no limit on the lines"),
        Opt::flag("json"),
    ],
    &[Pos::one("text"), Pos::many("transcript")],
);

/// A transcript as one run of words, with the times each piece came from.
struct Track {
    name: String,
    exact: Flat,
    loose: Flat,
    /// The tokens before each piece (exact, loose), and its times.
    marks: Vec<(usize, usize, f64, f64)>,
    length: f64,
}

/// A stretch of a transcript that says a quote, or a part of it.
struct Place {
    /// One span, or several when the parts lie far apart.
    spans: Vec<(f64, f64)>,
    /// A number is cut in two at an end.
    cut: bool,
    tokens: Vec<(usize, usize)>,
}

impl Track {
    fn read(path: &str) -> Result<Track, QErr> {
        let t = read::load(path, None)?;
        let mut track = Track { name: path.to_owned(), exact: Flat::default(), loose: Flat::default(), marks: Vec::new(), length: t.last() };
        for i in 0..=t.segments.len() {
            // a text without a time lies between its neighbours
            let next = t.segments.get(i).map_or(track.length, |n| n.start);
            for l in t.lost.iter().filter(|l| l.before == i) {
                track.push(&l.text, track.marks.last().map_or(0.0, |m| m.3).min(next), next);
            }
            let Some(s) = t.segments.get(i) else { break };
            // only start times: up to the next one, but not longer than the words can take
            let next = t.segments.get(i + 1).map_or(f64::INFINITY, |n| n.start.max(s.start));
            let end = s.end.unwrap_or_else(|| next.min(s.start + slow_time(&s.text)));
            track.push(&s.text, s.start, end.max(s.start));
        }
        Ok(track)
    }

    fn push(&mut self, t: &str, from: f64, to: f64) {
        self.marks.push((self.exact.tokens.len(), self.loose.tokens.len(), from, to));
        self.exact.push(t, Numbers::Exact);
        self.loose.push(t, Numbers::Loose);
        self.length = self.length.max(to);
    }

    fn flat(&self, numbers: Numbers) -> &Flat {
        if numbers == Numbers::Exact { &self.exact } else { &self.loose }
    }

    /// The times of a token.
    fn times(&self, token: usize, numbers: Numbers) -> (f64, f64) {
        let start = |m: &(usize, usize, f64, f64)| if numbers == Numbers::Exact { m.0 } else { m.1 };
        let at = self.marks.partition_point(|m| start(m) <= token);
        at.checked_sub(1).and_then(|i| self.marks.get(i)).map_or((0.0, 0.0), |m| (m.2, m.3))
    }

    fn places(&self, parts: &[Flat], numbers: Numbers) -> Vec<Place> {
        let flat = self.flat(numbers);
        let place = |tokens: Vec<(usize, usize)>| {
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for (a, b) in &tokens {
                let (from, to) = (self.times(*a, numbers).0, self.times(b.saturating_sub(1), numbers).1);
                match spans.last_mut() {
                    Some(last) if from - last.1 <= MAX_GAP => last.1 = last.1.max(to),
                    _ => spans.push((from, to)),
                }
            }
            Place { spans, cut: tokens.iter().any(|(a, b)| flat.cuts(*a) || flat.cuts(*b)), tokens }
        };
        flat.places(parts).into_iter().map(place).collect()
    }

    /// The segment that shares most pairs of letters with the quote, and how many of them (0 to 1).
    #[allow(clippy::cast_precision_loss)]
    fn nearest(&self, want: &str) -> Option<(f64, f64)> {
        let pairs = |s: &str| -> HashSet<(char, char)> { s.chars().zip(s.chars().skip(1)).collect() };
        let want = pairs(want);
        let run = &self.exact.run;
        let at = |token: usize| self.exact.tokens.get(token).map_or(run.len(), |t| t.from);
        let mut best: Option<(f64, f64)> = None;
        for (i, m) in self.marks.iter().enumerate() {
            let end = self.marks.get(i + 2).map_or(run.len(), |n| at(n.0));
            let share = want.intersection(&pairs(run.get(at(m.0)..end).unwrap_or(""))).count() as f64 / want.len().max(1) as f64;
            if best.is_none_or(|b| share > b.0 + 1e-9) {
                // of the two segments the one that holds more of it
                let alone = |k: usize| {
                    let to = self.marks.get(k + 1).map_or(run.len(), |n| at(n.0));
                    let own = self.marks.get(k).and_then(|n| run.get(at(n.0)..to)).unwrap_or("");
                    want.intersection(&pairs(own)).count()
                };
                let first = if alone(i + 1) > alone(i) { self.marks.get(i + 1).unwrap_or(m) } else { m };
                best = Some((share, first.2));
            }
        }
        best.filter(|b| b.0 >= 0.6)
    }
}

struct Row {
    level: &'static str,
    code: &'static str,
    line: usize,
    message: String,
}

/// More than a term in quotation marks?
fn long(q: &str) -> bool {
    q.chars().filter(|c| is_cjk(*c)).count() >= MIN_CJK || text::split_ws(q).len() >= MIN_WORDS
}

struct Check<'a> {
    tracks: &'a [Track],
    slack: f64,
}

impl Check<'_> {
    fn parts(q: &str, numbers: Numbers) -> Result<Vec<Flat>, QErr> {
        let parts = re(&GAP)?.split(q, 0);
        Ok(parts.into_iter().map(|p| Flat::new(p, numbers)).filter(|p| !p.tokens.is_empty()).collect())
    }

    fn places(&self, q: &str, numbers: Numbers) -> Result<Vec<(&Track, Place)>, QErr> {
        let parts = Self::parts(q, numbers)?;
        Ok(self.tracks.iter().flat_map(|t| t.places(&parts, numbers).into_iter().map(move |p| (t, p))).collect())
    }

    fn fits(&self, said: Said, p: &Place) -> bool {
        p.spans.iter().any(|(from, to)| said.to >= from - self.slack && said.from <= to + self.slack)
    }

    /// What is wrong with one quote: level, code, message.
    fn faults(&self, q: &Quote) -> Result<Vec<(&'static str, &'static str, String)>, QErr> {
        for numbers in [Numbers::Exact, Numbers::Loose] {
            for t in &q.texts {
                let places = self.places(t, numbers)?;
                if !places.is_empty() {
                    return Ok(self.found(t, q.said, &places, numbers));
                }
            }
        }
        // several people in one block quote
        let mut each = Vec::new();
        for l in q.lines.iter().filter(|l| l.chars().any(char::is_alphanumeric)) {
            each.push(self.places(l, Numbers::Exact)?);
        }
        if !each.is_empty() && each.iter().all(|p| !p.is_empty()) {
            let said = q.said.filter(|s| !each.iter().flatten().any(|(_, p)| self.fits(*s, p)));
            let first: Vec<(&Track, Place)> = each.into_iter().next().unwrap_or_default();
            return Ok(said.map_or_else(Vec::new, |s| self.found(q.texts.last().map_or("", String::as_str), Some(s), &first, Numbers::Exact)));
        }
        let t = q.texts.last().map_or("", String::as_str);
        let whole = Flat::new(t, Numbers::Exact).run;
        let near = self.tracks.iter().filter_map(|x| x.nearest(&whole).map(|n| (x, n)));
        let hint = near.max_by(|x, y| x.1.0.total_cmp(&y.1.0)).map_or_else(String::new, |(x, (share, at))| {
            let of = if self.tracks.len() > 1 { format!(" of {}", x.name) } else { String::new() };
            format!("; closest at {}{of} ({:.0} % of the letter pairs): copy it from there", stamp(at), share * 100.0)
        });
        // without a time the quote may come from somewhere else
        let level = if q.said.is_some_and(|s| s.sure) { "FAIL" } else { "CHECK" };
        Ok(vec![(level, "TQ01", format!("not in the transcript: '{}'{hint}", quote(t)))])
    }

    fn found(&self, t: &str, said: Option<Said>, places: &[(&Track, Place)], numbers: Numbers) -> Vec<(&'static str, &'static str, String)> {
        let mut out = Vec::new();
        let at = |p: &Place| p.spans.iter().map(|s| stamp(s.0)).collect::<Vec<_>>().join(" and ");
        // the place the text means, else the one with the fewest doubts
        let doubts = |p: &Place| (said.is_some_and(|s| !self.fits(s, p)), p.spans.len() > 1, p.cut);
        let Some((track, best)) = places.iter().min_by_key(|(_, p)| doubts(p)) else { return out };
        if numbers == Numbers::Loose {
            let own: Vec<Token> = Self::parts(t, numbers).unwrap_or_default().into_iter().flat_map(|p| p.tokens).filter(|x| x.number).collect();
            let theirs: Vec<&Token> = best.tokens.iter().flat_map(|(a, b)| track.loose.tokens.get(*a..*b).unwrap_or(&[])).filter(|x| x.number).collect();
            let raw = |x: &Token| x.raw.trim_end_matches('.').to_owned();
            // 31.12 beside 31/12: the numbers do not stand in pairs
            let paired = own.len() == theirs.len() && own.iter().chain(theirs.iter().copied()).all(|x| !x.raw.is_empty());
            let pairs = own.iter().zip(&theirs).filter(|_| paired).map(|(a, b)| (raw(a), raw(b)));
            let differ = |(a, b): &(String, String)| Flat::new(a, Numbers::Exact).run != Flat::new(b, Numbers::Exact).run;
            let list: Vec<String> = pairs.filter(differ).take(3).map(|(a, b)| format!("{a} here, {b} there")).collect();
            let list = if list.is_empty() { String::new() } else { format!(" ({})", list.join("; ")) };
            out.push(("CHECK", "TQ01", format!("same words at {}, a number written another way{list}, the same amount? '{}'", at(best), quote(t))));
        }
        if best.spans.len() > 1 {
            out.push(("CHECK", "TQ01", format!("joined from places far apart, {}: '{}'", at(best), quote(t))));
        }
        if best.cut {
            out.push(("CHECK", "TQ01", format!("starts or ends inside a number that is written in words, at {}: '{}'", at(best), quote(t))));
        }
        if let Some(s) = said.filter(|s| !self.fits(*s, best)) {
            let list: Vec<String> = places.iter().take(3).map(|(_, p)| at(p)).collect();
            let level = if s.sure { "FAIL" } else { "CHECK" };
            out.push((level, "TQ02", format!("stands at {}, the text says {}: '{}'", list.join(", "), stamp(s.from), quote(t))));
        }
        out
    }
}

#[allow(clippy::cast_precision_loss)]
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let path = a.pos("text").unwrap_or("");
    let body = match read::text_of(path) {
        Ok(t) => t,
        Err(e) => return Ok(unreadable(path, &e)),
    };
    let slack = a.int("tolerance").unwrap_or(TOLERANCE);
    if slack < 0 {
        return Err(QErr::usage(format!("argument --tolerance: {slack} is less than 0")));
    }
    let mut tracks = Vec::new();
    for p in a.pos_all("transcript") {
        match Track::read(p) {
            Ok(t) => tracks.push(t),
            Err(e) => return Ok(unreadable(p, &e)),
        }
    }
    let length = tracks.iter().map(|t| t.length).fold(0.0, f64::max);
    let check = Check { tracks: &tracks, slack: slack as f64 };
    let mut rows: Vec<Row> = Vec::new();
    let (mut total, mut short, mut untimed) = (0, 0, 0);
    for q in find::quotes(&body, length + check.slack, long)? {
        if !q.texts.iter().any(|t| long(t)) {
            short += 1;
            continue;
        }
        total += 1;
        untimed += usize::from(q.said.is_none());
        rows.extend(check.faults(&q)?.into_iter().map(|(level, code, message)| Row { level, code, line: q.line, message }));
    }
    if total == 0 {
        out::err_line(&format!(
            "transcript_check quotes: no quote of {MIN_WORDS} words ({MIN_CJK} Japanese characters) or more in {path}; nothing was checked"
        ));
        return Ok(2);
    }
    let fails = rows.iter().filter(|r| r.level == "FAIL").count();
    if a.flag("json") {
        let list = |r: &Row| obj! {"level" => r.level, "code" => r.code, "line" => r.line, "message" => r.message.as_str()};
        let v = obj! {
            "quotes" => total,
            "too_short" => short,
            "without_time" => untimed,
            "fail" => fails,
            "check" => rows.len() - fails,
            "findings" => Value::Array(rows.iter().map(list).collect())
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
        return Ok(i32::from(fails > 0));
    }
    out::line(&format!(
        "transcript_check quotes: {total} quotes, {untimed} without a time, {short} too short to check; {fails} FAIL, {} CHECK",
        rows.len() - fails
    ));
    let show = if a.flag("all") { rows.len() } else { rows.len().min(MAX_ROWS) };
    for r in rows.iter().take(show) {
        out::line(&format!("{} {} line {}: {}", r.level, r.code, r.line, r.message));
    }
    if rows.len() > show {
        out::line(&format!("and {} more: --all", rows.len() - show));
    }
    out::line("NOTE a quote that is in the transcript is only as right as the transcript");
    Ok(i32::from(fails > 0))
}
