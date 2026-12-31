//! `transcript-check quotes TEXT TRANSCRIPT…`: is each quote of a text in the transcript, and at the time the text
//! names? Compared without case, punctuation, spacing and width (NFKC), so 「在庫は、3件。」 and 在庫は３件 are one.

use super::checks::{is_cjk, quote};
use super::{re, read, stamp, unreadable};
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

re_static!(QUOTE, "“([^”\\n]+)”|\"([^\"\\n]+)\"|«([^»\\n]+)»|「([^」\\n]+)」|『([^』\\n]+)』|„([^“”\\n]+)[“”]");
re_static!(TIME, r"(?<![\d:.])(\d{1,3}(?::[0-5]\d){1,2})(?![\d:])");
re_static!(GAP, r"\s*(?:\[\s*(?:…|\.\.\.)\s*\]|\(\s*(?:…|\.\.\.)\s*\)|…+|\.{3,}|。{2,})\s*");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&QUOTE, &TIME, &GAP]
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

/// Letters and digits only, in one form.
fn plain(t: &str) -> String {
    text::casefold(&text::nfkc(t)).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// A transcript as one run of letters, with the segment each piece came from.
struct Track {
    name: String,
    run: String,
    /// Where each segment starts in `run`, with its times.
    marks: Vec<(usize, f64, f64)>,
}

impl Track {
    fn read(path: &str) -> Result<Track, QErr> {
        let t = read::load(path, None)?;
        let mut run = String::new();
        let mut marks = Vec::new();
        for (i, s) in t.segments.iter().enumerate() {
            let next = t.segments.get(i + 1).map_or(s.start, |n| n.start.max(s.start));
            marks.push((run.len(), s.start, s.end.unwrap_or(next).max(s.start)));
            run.push_str(&plain(&s.text));
        }
        Ok(Track { name: path.to_owned(), run, marks })
    }

    /// Times of the words between two places of `run`.
    fn times(&self, from: usize, to: usize) -> (f64, f64) {
        let of = |at: usize| self.marks.iter().take_while(|m| m.0 <= at).last().map_or((0.0, 0.0), |m| (m.1, m.2));
        (of(from).0, of(to.saturating_sub(1).max(from)).1)
    }

    /// Every place where the parts stand, one after the other and not far apart.
    fn places(&self, parts: &[String]) -> Vec<(f64, f64)> {
        let Some((first, rest)) = parts.split_first() else { return Vec::new() };
        let mut out = Vec::new();
        for (at, _) in self.run.match_indices(first.as_str()).take(200) {
            let mut end = at + first.len();
            let all = rest.iter().all(|p| {
                let hit = self.run.get(end..).and_then(|r| r.find(p.as_str()));
                hit.map(|x| end += x + p.len()).is_some()
            });
            if all {
                out.push(self.times(at, end));
            }
        }
        out
    }

    /// The segment that shares most pairs of letters with the quote, and how many of them (0 to 1).
    #[allow(clippy::cast_precision_loss)]
    fn nearest(&self, want: &str) -> Option<(f64, f64, String)> {
        let pairs = |s: &str| -> HashSet<(char, char)> { s.chars().zip(s.chars().skip(1)).collect() };
        let want = pairs(want);
        let ends = self.marks.iter().skip(1).map(|m| m.0).chain([self.run.len()]);
        let spans: Vec<(f64, &str)> =
            self.marks.iter().zip(ends).filter_map(|(m, e)| Some((m.1, self.run.get(m.0..e)?))).collect();
        let mut best: Option<(f64, f64, String)> = None;
        for (i, (at, s)) in spans.iter().enumerate() {
            let both = format!("{s}{}", spans.get(i + 1).map_or("", |n| n.1));
            let share = want.intersection(&pairs(&both)).count() as f64 / want.len().max(1) as f64;
            if best.as_ref().is_none_or(|b| share > b.0 + 1e-9) {
                best = Some((share, *at, (*s).to_owned()));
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

/// The time that belongs to a quote: the nearest one of its line, first behind it, then before it.
fn time_of(line: &str, from: usize, to: usize, quotes: &[(usize, usize)]) -> Result<Option<f64>, QErr> {
    let inside = |a: usize| quotes.iter().any(|(x, y)| a >= *x && a < *y);
    let times: Vec<(usize, usize, f64)> = re(&TIME)?
        .find_iter(line)
        .iter()
        .filter(|m| !inside(m.start()))
        .map(|m| (m.start(), m.end(), read::seconds(m.group_str(1))))
        .collect();
    // up to the quote behind it, or back to the quote before it
    let next = quotes.iter().map(|q| q.0).filter(|q| *q >= to).min().unwrap_or(line.len());
    let last = quotes.iter().map(|q| q.1).filter(|q| *q <= from).max().unwrap_or(0);
    let behind = times.iter().find(|t| t.0 >= to && t.0 < next);
    let before = times.iter().rev().find(|t| t.1 <= from && t.0 >= last);
    // `[01:20] "a" [02:10] "b"`: the times stand first when the line starts with one
    let first = times.first().is_some_and(|t| quotes.first().is_some_and(|q| t.0 < q.0));
    let pick = if first { before.or(behind) } else { behind.or(before) };
    Ok(pick.map(|t| t.2))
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
    let mut tracks = Vec::new();
    for p in a.pos_all("transcript") {
        match Track::read(p) {
            Ok(t) => tracks.push(t),
            Err(e) => return Ok(unreadable(p, &e)),
        }
    }
    let slack = a.int("tolerance").unwrap_or(TOLERANCE).max(0) as f64;
    let (quote_re, gap) = (re(&QUOTE)?, re(&GAP)?);
    let mut rows: Vec<Row> = Vec::new();
    let (mut total, mut short, mut untimed) = (0, 0, 0);
    for (i, line) in body.lines().enumerate() {
        let hits: Vec<(usize, usize, &str)> = quote_re
            .find_iter(line)
            .iter()
            .filter_map(|m| (1..=6).find_map(|g| m.group(g)).map(|q| (m.start(), m.end(), q)))
            .collect();
        let spans: Vec<(usize, usize)> = hits.iter().map(|h| (h.0, h.1)).collect();
        for (from, to, q) in hits {
            let cjk = q.chars().filter(|c| is_cjk(*c)).count();
            if cjk < MIN_CJK && text::split_ws(q).len() < MIN_WORDS {
                short += 1;
                continue;
            }
            total += 1;
            let time = time_of(line, from, to, &spans)?;
            untimed += usize::from(time.is_none());
            let mut add = |level, code, message| rows.push(Row { level, code, line: i + 1, message });
            let parts: Vec<String> = gap.split(q, 0).into_iter().map(plain).filter(|p| !p.is_empty()).collect();
            let places: Vec<(&Track, (f64, f64))> =
                tracks.iter().flat_map(|t| t.places(&parts).into_iter().map(move |p| (t, p))).collect();
            if places.is_empty() {
                let whole = parts.concat();
                let near = tracks.iter().filter_map(|t| t.nearest(&whole).map(|n| (t, n)));
                let near = near.max_by(|x, y| x.1.0.total_cmp(&y.1.0));
                let hint = near.map_or_else(String::new, |(t, (share, at, _))| {
                    let of = if tracks.len() > 1 { format!(" of {}", t.name) } else { String::new() };
                    format!("; closest at {}{of} ({:.0} % of the letter pairs): copy it from there", stamp(at), share * 100.0)
                });
                // without a time the quote may come from somewhere else
                let level = if time.is_some() { "FAIL" } else { "CHECK" };
                add(level, "TQ01", format!("not in the transcript: '{}'{hint}", quote(q)));
            } else if let Some(said) = time {
                let fits = |p: &(f64, f64)| said >= p.0 - slack && said <= p.1 + slack;
                if !places.iter().any(|(_, p)| fits(p)) {
                    let list: Vec<String> = places.iter().take(3).map(|(_, p)| stamp(p.0)).collect();
                    let what = format!("stands at {}, the text says {}: '{}'", list.join(", "), stamp(said), quote(q));
                    add("FAIL", "TQ02", what);
                }
            }
        }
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
