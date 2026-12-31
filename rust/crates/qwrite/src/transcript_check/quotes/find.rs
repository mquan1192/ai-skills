//! The quotes of a text, and the time that belongs to each: marks of three languages, also over several lines, and `>`
//! block quotes. A clock time ("Họp 14:00") is not the time of a quote.

use crate::transcript_check::{read, re};
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::{re_static, text};

re_static!(
    QUOTE,
    concat!(
        "“([^“”]+)”|„([^“”„]+)[“”]|«([^«»]+)»|「([^」]+)」|『([^』]+)』|‘((?:[^‘’]|’(?=\\w))+)’(?!\\w)",
        // no inches in front (24"), no letter behind
        "|(?<!\\d)\"(?=\\S)([^\"]+)\"(?![A-Za-zÀ-ỹ0-9])",
        "|(?<![^\\s(\\[:,–—-])'(?=[^\\s\\d])((?:[^']|'(?=\\w))+)'(?![\\w'])"
    )
);
re_static!(MARKS, r"^\s*((?:>\s?)+)");
// a list item, a heading, a row of a table
re_static!(ITEM, r"^\s*(?:[-*+•]\s|\d{1,3}[.)]\s|#{1,6}\s|\|)");
re_static!(STAMP_FIRST, r"^\s*(?:[*_]{1,2})?[\[(［（【]?\d{1,3}[:：][0-5]\d");
macro_rules! time {
    () => {
        r"\d{1,3}(?:[:：][0-5]\d){1,2}"
    };
}
re_static!(TIME, concat!(r"(?<![\d:：./])(", time!(), r")(?:[.,]\d+)?(?:\s*(?:-|–|—|~|〜|～|→|-->|đến|to)\s*(", time!(), r")(?:[.,]\d+)?)?(?![:：]?\d)"));
re_static!(BRACKET, r"[\[(［（【]([^\[\]()［］（）【】]{1,60})[\])］）】]");
// words that make a time a time of the day
re_static!(CLOCK_BEFORE, r"(?:(?<!\w)(?:lúc|hồi|vào|từ|họp|lịch|giờ|kl|hẹn|meeting|call|since|from|until|starts?|started|around)|午前|午後|会議|打ち合わせ|定例|開始|本日|今日)\s*$", I);
re_static!(CLOCK_BEHIND, r"^\s*(?:(?:am|pm|a\.m|p\.m|giờ|h|sáng|trưa|chiều|tối|ngày|hôm|today|yesterday|start)(?!\w)|開始|から|に開)", I);
// what may stand between a time and the quote it stands beside
re_static!(BESIDE, r"^[\s\-–—:：,、|*_~>»]*$");
re_static!(SENTENCE_END, r"[.!?;](?=\s)|[。！？]");
re_static!(CALLOUT, r"^\s*(?:\[!|(?:[*_]{1,2})?(?:lưu ý|ghi chú|chú ý|chú thích|nguồn|tóm tắt|note|notes|tip|warning|important|source|summary|注|注意|備考|メモ|補足|出典)(?!\w))", I);
re_static!(SPEAKER, "^\\s*[*_]{0,2}[^:：“\"「『‘«\\n]{1,40}?[*_]{0,2}\\s*[:：][*_]{0,2}\\s*");
re_static!(SIGNED, r"\s(?:—|–|―|--|-)\s*[^—–―]{1,60}$");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![
        &QUOTE, &MARKS, &ITEM, &STAMP_FIRST, &TIME, &BRACKET, &CLOCK_BEFORE, &CLOCK_BEHIND, &BESIDE, &SENTENCE_END, &CALLOUT,
        &SPEAKER, &SIGNED,
    ]
}

/// The time a text gives for a quote.
#[derive(Clone, Copy)]
pub struct Said {
    pub from: f64,
    pub to: f64,
    /// `false`: it may be a time of the day.
    pub sure: bool,
}

pub struct Quote {
    pub line: usize,
    /// The words, in the ways they can be read: a block quote may start with a name and end with one.
    pub texts: Vec<String>,
    /// The lines of a block quote, each for itself: several people may speak in it.
    pub lines: Vec<String>,
    pub said: Option<Said>,
}

/// Lines that belong together, joined by a space.
#[derive(Default)]
struct Block {
    text: String,
    /// Where each line starts in `text`, and its number.
    lines: Vec<(usize, usize)>,
    /// A `>` block.
    marked: bool,
}

impl Block {
    fn add(&mut self, number: usize, line: &str) {
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.lines.push((self.text.len(), number));
        self.text.push_str(line);
    }

    /// Start and end of the lines that hold the places `from` to `to`.
    fn around(&self, from: usize, to: usize) -> (usize, usize) {
        let start = self.lines.iter().rev().find(|l| l.0 <= from).map_or(0, |l| l.0);
        let end = self.lines.iter().find(|l| l.0 >= to).map_or(self.text.len(), |l| l.0);
        (start, end)
    }

    fn number(&self, at: usize) -> usize {
        self.lines.iter().rev().find(|l| l.0 <= at).map_or(1, |l| l.1)
    }
}

fn blocks(body: &str) -> Result<Vec<Block>, QErr> {
    let (marks, item, stamp) = (re(&MARKS)?, re(&ITEM)?, re(&STAMP_FIRST)?);
    let mut out: Vec<Block> = Vec::new();
    let mut open = false;
    for (i, line) in body.lines().enumerate() {
        let marked = marks.match_start(line).map(|m| m.end());
        let line = line.get(marked.unwrap_or(0)..).unwrap_or("").trim();
        if line.is_empty() {
            open = false;
            continue;
        }
        let single = line.starts_with(['#', '|']);
        let starts = item.is_match(line) || marked.is_some() && stamp.is_match(line);
        if !open || starts || out.last().is_none_or(|b| b.marked != marked.is_some()) {
            out.push(Block { marked: marked.is_some(), ..Block::default() });
        }
        if let Some(b) = out.last_mut() {
            b.add(i + 1, line);
        }
        // a heading and a row of a table end with their line
        open = !single;
    }
    Ok(out)
}

struct Stamp {
    from: usize,
    to: usize,
    said: Said,
    /// Counts only right beside the quote.
    beside: bool,
}

/// The times of a text outside `quotes`. `length`: the end of the recording; a clock time is mostly later than that.
fn stamps(t: &str, quotes: &[(usize, usize)], length: f64) -> Result<Vec<Stamp>, QErr> {
    let (time, before, behind) = (re(&TIME)?, re(&CLOCK_BEFORE)?, re(&CLOCK_BEHIND)?);
    let brackets: Vec<(usize, usize)> = re(&BRACKET)?.find_iter(t).iter().map(|m| (m.start(), m.end())).collect();
    let secs = |s: &str| read::seconds(&s.replace('：', ":"));
    let mut out = Vec::new();
    for m in time.find_iter(t) {
        let (a, b) = (m.start(), m.end());
        if quotes.iter().any(|(x, y)| a >= *x && a < *y) {
            continue;
        }
        let first = m.group_str(1).replace('：', ":");
        let parts: Vec<&str> = first.split(':').collect();
        // 06:00 to 23:59 without seconds, or with them after a clock word
        let day = parts.first().and_then(|h| h.parse::<u32>().ok()).is_some_and(|h| (6..24).contains(&h)) && parts.len() == 2;
        let bracket = brackets.iter().find(|(x, y)| a >= *x && b <= *y);
        let (lead, tail) = (t.get(..a).unwrap_or(""), t.get(b..).unwrap_or(""));
        let mut clock = before.is_match(lead) || behind.match_start(tail).is_some();
        if let Some((x, _)) = bracket.filter(|_| day) {
            // "cuộc họp (14:00)"
            clock |= before.is_match(t.get(..*x).unwrap_or(""));
        }
        if clock {
            continue;
        }
        // ("…", 00:20): the bracket holds the quote too
        let own = bracket.filter(|(x, y)| !quotes.iter().any(|(q, r)| q < y && x < r));
        let from = secs(m.group_str(1));
        let to = m.group(2).map_or(from, secs).max(from);
        let cell = text::rstrip(lead).ends_with('|') && text::lstrip(tail).starts_with('|');
        // without a bracket a time of the day looks the same: later than the recording it is one
        if bracket.is_none() && day && from > length {
            continue;
        }
        let leads = lead.chars().all(|c| !c.is_alphanumeric());
        let exact = bracket.is_some() || cell || parts.len() == 3;
        out.push(Stamp {
            from: own.map_or(a, |x| x.0),
            to: own.map_or(b, |x| x.1),
            said: Said { from, to, sure: exact },
            beside: !exact && !(leads || !day),
        });
    }
    Ok(out)
}

/// The time that belongs to the quote at `from..to`: the nearest one of its lines, first behind it, then before it.
fn time_of(b: &Block, from: usize, to: usize, quotes: &[(usize, usize)], stamps: &[Stamp]) -> Result<Option<Said>, QErr> {
    let (beside, end) = (re(&BESIDE)?, re(&SENTENCE_END)?);
    let (start, stop) = b.around(from, to);
    // up to the quote behind it, or back to the quote before it
    let next = quotes.iter().map(|q| q.0).filter(|q| *q >= to).min().unwrap_or(b.text.len());
    let last = quotes.iter().map(|q| q.1).filter(|q| *q <= from).max().unwrap_or(0);
    let gap = |s: &Stamp| if s.from >= to { b.text.get(to..s.from) } else { b.text.get(s.to..from) }.unwrap_or("");
    let fits = |s: &&Stamp| {
        let near = beside.is_match(gap(s));
        let same = s.from >= start && s.to <= stop;
        near || same && !s.beside && !end.is_match(gap(s))
    };
    let behind = stamps.iter().filter(fits).find(|t| t.from >= to && t.from < next);
    let before = stamps.iter().filter(fits).filter(|t| t.to <= from && t.from >= last).last();
    // `[01:20] "a" [02:10] "b"`: the times stand first when the line starts with one
    let first = stamps.iter().find(|t| t.from >= start).is_some_and(|t| quotes.iter().find(|q| q.0 >= start).is_some_and(|q| t.from < q.0));
    let pick = if first { before.or(behind) } else { behind.or(before) };
    Ok(pick.map(|t| Said { sure: t.said.sure || beside.is_match(gap(t)), ..t.said }))
}

/// A block quote: its words with and without the name in front and the name behind.
fn readings(t: &str, stamps: &[Stamp]) -> Result<Vec<String>, QErr> {
    let mut bare = t.to_owned();
    for s in stamps.iter().rev() {
        bare.replace_range(s.from..s.to, " ");
    }
    let bare = text::strip(&bare).to_owned();
    let mut out = vec![bare.clone()];
    let mut add = |x: &str| {
        let x = text::strip(x).to_owned();
        if !x.is_empty() && !out.contains(&x) {
            out.push(x);
        }
    };
    let (speaker, signed) = (re(&SPEAKER)?, re(&SIGNED)?);
    let named = speaker.match_start(&bare).and_then(|m| bare.get(m.end()..)).unwrap_or(&bare);
    add(named);
    for x in [&bare, named] {
        if let Some(m) = signed.search(x) {
            add(x.get(..m.start()).unwrap_or(""));
        }
    }
    Ok(out)
}

/// The quotes of a text. `long`: is it more than a term in quotation marks?
pub fn quotes(body: &str, length: f64, long: impl Fn(&str) -> bool) -> Result<Vec<Quote>, QErr> {
    let (quote, callout) = (re(&QUOTE)?, re(&CALLOUT)?);
    let mut out = Vec::new();
    for b in blocks(body)? {
        let found: Vec<(usize, usize, &str)> = quote
            .find_iter(&b.text)
            .iter()
            .filter_map(|m| (1..=8).find_map(|g| m.group(g)).map(|q| (m.start(), m.end(), q)))
            .collect();
        let inside: usize = found.iter().filter(|f| long(f.2)).map(|f| f.1 - f.0).sum();
        if b.marked && inside * 2 < b.text.len() {
            if callout.is_match(&b.text) {
                continue;
            }
            let all = stamps(&b.text, &[], length)?;
            let mut lines = Vec::new();
            for (k, (from, _)) in b.lines.iter().enumerate().filter(|_| b.lines.len() > 1) {
                let to = b.lines.get(k + 1).map_or(b.text.len(), |n| n.0);
                let line = b.text.get(*from..to).unwrap_or("");
                lines.push(readings(line, &stamps(line, &[], length)?)?.pop().unwrap_or_default());
            }
            // a time at the start or at the end of the block is the one of the quote
            let edge = |s: &Stamp| [b.text.get(..s.from), b.text.get(s.to..)].iter().any(|x| x.is_some_and(|x| !x.chars().any(char::is_alphanumeric)));
            let said = all.iter().find(|s| edge(s) || !s.beside).map(|s| Said { sure: s.said.sure || edge(s), ..s.said });
            out.push(Quote { line: b.number(0), texts: readings(&b.text, &all)?, lines, said });
            continue;
        }
        let spans: Vec<(usize, usize)> = found.iter().map(|h| (h.0, h.1)).collect();
        let all = stamps(&b.text, &spans, length)?;
        for (from, to, q) in found {
            let said = time_of(&b, from, to, &spans, &all)?;
            out.push(Quote { line: b.number(from), texts: vec![q.to_owned()], lines: Vec::new(), said });
        }
    }
    Ok(out)
}
