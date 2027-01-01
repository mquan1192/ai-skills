//! `q write transcript-check`: what a program can tell about the output of a speech engine without understanding it.
//!
//! One transcript: loops, text over silence, holes, impossible pace, low confidence, times, scripts, speakers, and a
//! list of the numbers and names to hear again; `--out` writes a compact transcript, one line per turn. `batch`: which
//! recordings of a folder still have no usable transcript. `quotes`: are the quotes of a text in the transcript, at the
//! time they name? No check knows whether a sentence is what was said. Reads files, no network; writes only the files
//! that `--out`, `--full` and `--todo` name. Exit code: 0 = no FAIL, 1 = at least one FAIL (batch: work left),
//! 2 = usage error or a file that cannot be read.

mod batch;
mod checks;
mod listen;
mod media;
mod quotes;
mod read;

use checks::{Finding, Scope, is_cjk};
use media::Sound;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, text};
use read::Transcript;
use std::collections::BTreeMap;
use std::path::Path;

/// Lines of one rule before "and N more".
const MAX_LINES: usize = 5;
/// Lines of findings on the screen.
const MAX_FINDINGS: usize = 24;
/// Places of one kind in the list to hear again.
const MAX_PLACES: usize = 12;
/// A turn of the compact transcript gets a new line, hence a new time, after this many seconds.
const MAX_TURN: f64 = 45.0;
/// A pause that ends a turn.
const PAUSE: f64 = 10.0;
/// First words of every file this command writes; such a file may be written again as long as its first line still
/// holds the checksum of the rest.
const MARK: &str = "# q write transcript-check";
const SUM: &str = " sum=";
/// How a text without a readable time stands in the compact transcript.
const NO_TIME: &str = "[--:--]";
/// Texts of one finding.
const MAX_TEXTS: usize = 3;
const NOTE: &str =
    "NOTE no program can tell whether a sentence is what was said: play the places above, and the decisions, before you rely on them";

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    [read::statics(), checks::statics(), listen::statics(), quotes::statics()].concat()
}

const SPEC: Spec = Spec::new(
    "q write transcript-check",
    &[
        Opt::value("audio").help("the recording: a PCM 16 bit WAV is compared with the text, of another file only the length is read"),
        Opt::value("lang").help("languages spoken, for example vi,ja"),
        Opt::value("speakers").int().help("number of people who speak"),
        Opt::value("diar").help("speaker turns: `0.318 -- 6.865 speaker_00` or RTTM"),
        Opt::value("second").help("the same turns (--diar) from a second engine: numbers that differ are listed"),
        Opt::value("second-for").help("speakers whose text comes from --second, for example speaker_00,speaker_01"),
        Opt::append("name").help("speaker_00=Lan, once a person has confirmed it"),
        Opt::value("glossary").help("names and terms: one per line, or a glossary table"),
        Opt::value("log").help("what the engine printed while it worked"),
        Opt::value("out").help("write the compact transcript, one line per turn"),
        Opt::value("full").help("write every finding and every place to hear again"),
        Opt::flag("force").help("replace an --out or --full file that this command did not write, or that was changed since"),
        Opt::flag("all").help("no limit on the lines"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

pub(crate) fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn stamp(t: f64) -> String {
    let s = t.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// An input that cannot be read: a line on stderr, exit code 2.
pub(crate) fn unreadable(path: &str, e: &QErr) -> i32 {
    out::err_line(&format!("transcript_check: cannot read {path}: {}", e.msg));
    2
}

/// The same file, whatever way its path is written.
fn same_file(a: &str, b: &str) -> bool {
    let one = |p: &str| {
        let real = qlib::fs::normcase(&qlib::fs::realpath(Path::new(p)).to_string_lossy());
        // the usual file system of macOS knows no case either
        if cfg!(target_os = "macos") { real.to_lowercase() } else { real }
    };
    one(a) == one(b)
}

/// The first line of a file of this command, with the checksum of everything below it.
fn sealed(first: &str, rest: &str) -> String {
    format!("{first}{SUM}{}\n{rest}", checksum(first, rest))
}

fn checksum(first: &str, rest: &str) -> String {
    text::slice(&qlib::hash::sha256_hex(format!("{first}\n{rest}").as_bytes()), 0, Some(16)).to_owned()
}

/// Did this command write the file, and did nobody change it since? An editor that only turned the line ends counts as
/// no change.
fn untouched(b: &[u8]) -> bool {
    let Ok(t) = std::str::from_utf8(b) else { return false };
    let t = qlib::fs::universal_newlines(t.trim_start_matches('\u{feff}'));
    let Some((head, rest)) = t.split_once('\n').filter(|(h, _)| h.starts_with(MARK)) else { return false };
    head.rsplit_once(SUM).is_some_and(|(first, sum)| checksum(first, rest) == sum)
}

/// May the file that an option names be written? Never over an input or a recording, and over a file that somebody else
/// wrote or changed only with `force`.
fn may_write(path: &str, inputs: &[&str], force: bool) -> Result<(), QErr> {
    let target = Path::new(path);
    if batch::is_media(target) {
        return Err(QErr::usage(format!("{path} has the name of a recording: name another file")));
    }
    if !target.exists() {
        return Ok(());
    }
    if inputs.iter().any(|i| same_file(i, path)) {
        return Err(QErr::usage(format!("{path} is an input of this command: name another file")));
    }
    if force {
        return Ok(());
    }
    let old = std::fs::read(target).unwrap_or_default();
    if untouched(&old) {
        return Ok(());
    }
    let why = if old.starts_with(MARK.as_bytes()) {
        "was changed since this command wrote it: another name, or --force to lose the changes"
    } else {
        "exists and was not written by this command: another name, or --force"
    };
    Err(QErr::usage(format!("{path} {why}")))
}

fn write(path: &str, content: &str) -> Result<(), QErr> {
    qlib::fs::write_text_lf(Path::new(path), content)
}

fn join(a: &mut String, b: &str) {
    let tight = |c: Option<char>| c.is_some_and(|c| is_cjk(c) || "、。！？「」".contains(c));
    if !a.is_empty() && !(tight(a.chars().next_back()) && tight(b.chars().next())) {
        a.push(' ');
    }
    a.push_str(b);
}

/// One line per turn: `[mm:ss] Name: text`, with the codes of the findings about it at the end.
fn compact(t: &Transcript, found: &[Finding], source: &str, length: f64) -> String {
    let mut lines: Vec<(f64, Option<&str>, String, f64)> = Vec::new(); // start (NaN: not known), speaker, text, end
    let lost = |lines: &mut Vec<_>, at: usize| {
        let here = t.lost.iter().filter(|l| l.before == at);
        // a heading stays a line of its own that no program reads as speech
        lines.extend(here.map(|l| {
            let text = if l.segment { l.text.clone() } else { format!("# {}", l.text) };
            (f64::NAN, l.speaker.as_deref(), text, f64::NAN)
        }));
    };
    for (i, s) in t.segments.iter().enumerate() {
        lost(&mut lines, i);
        let end = s.end.unwrap_or(s.start);
        // no comparison with NaN is true: a turn never goes on over a text without a time
        match lines.last_mut() {
            Some((start, who, body, last))
                if *who == s.speaker.as_deref() && s.start - *last < PAUSE && end - *start < MAX_TURN && s.start >= *start =>
            {
                join(body, &s.text);
                *last = end;
            }
            _ => lines.push((s.start, s.speaker.as_deref(), s.text.clone(), end)),
        }
    }
    lost(&mut lines, t.segments.len());
    let name = Path::new(source).file_name().map_or_else(|| source.into(), |n| n.to_string_lossy());
    let first =
        format!("{MARK}: {name}, {}. Machine transcript, not checked by a person; [? TCnn] = listen again.", stamp(length));
    let mut all = String::new();
    for (i, (start, who, body, _)) in lines.iter().enumerate() {
        if start.is_nan() && body.starts_with("# ") {
            all.push_str(&format!("{body}\n"));
            continue;
        }
        if start.is_nan() {
            let who = who.map(|w| format!("{w}: ")).unwrap_or_default();
            all.push_str(&format!("{NO_TIME} {who}{body} [? TC07]\n"));
            continue;
        }
        let until = lines.iter().skip(i + 1).map(|l| l.0).find(|x| !x.is_nan()).unwrap_or(f64::INFINITY);
        let mut codes: Vec<&str> = Vec::new();
        for f in found.iter().filter(|f| f.at.is_some_and(|x| x >= *start && x < until) && f.code != "TC04") {
            if !codes.contains(&f.code) {
                codes.push(f.code);
            }
        }
        let who = who.map(|w| format!("{w}: ")).unwrap_or_default();
        let mark = if codes.is_empty() { String::new() } else { format!(" [? {}]", codes.join(" ")) };
        all.push_str(&format!("[{}] {who}{body}{mark}\n", stamp(*start)));
    }
    sealed(&first, &all)
}

/// Every text without a readable time, with the segment before it.
fn lost_lines(t: &Transcript) -> Vec<String> {
    let place = |l: &read::Lost| t.after(l).map_or_else(|| "at the start".to_owned(), |x| format!("after {}", stamp(x)));
    t.lost.iter().map(|l| format!("WITHOUT TIME {}: {}", place(l), l.text)).collect()
}

/// The second engine's text for the turns of `voices`, and every number the two engines do not agree on. A turn that the
/// first engine surely heard in another language stays: an engine that knows one language writes that language always.
fn second(t: &mut Transcript, other: &Transcript, voices: &[&str], path: &str) -> Result<(Vec<listen::Item>, String), QErr> {
    if let Some(v) = voices.iter().find(|v| !t.segments.iter().any(|s| s.speaker.as_deref() == Some(**v))) {
        return Err(QErr::usage(format!("argument --second-for: no speaker '{v}' in the transcript")));
    }
    let of = |x: &read::Segment| voices.is_empty() || x.speaker.as_deref().is_some_and(|w| voices.contains(&w));
    let writes = other.segments.iter().filter(|x| of(x)).flat_map(|x| checks::languages(&x.text));
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    writes.for_each(|l| *count.entry(l).or_default() += 1);
    // what the second engine writes; with no voice to replace it may know them all
    let usual = count.iter().max_by_key(|(_, n)| **n).map(|(l, _)| *l).filter(|_| !voices.is_empty());
    let (mut differ, mut taken, mut kept) = (Vec::new(), 0, Vec::new());
    for s in &mut t.segments {
        // both texts have the times of the same turns
        let Some(x) = other.segments.iter().find(|x| x.start.total_cmp(&s.start).is_eq() && x.end == s.end) else { continue };
        if !of(s) {
            continue;
        }
        let own = checks::languages(&s.text);
        let foreign = usual.is_some_and(|l| !own.is_empty() && !own.contains(&l));
        if !foreign && let Some(what) = listen::numbers_differ(&s.text, &x.text)? {
            differ.push(listen::Item { kind: "engines differ", at: s.start, what });
        }
        if foreign {
            kept.push(stamp(s.start));
        } else if !voices.is_empty() {
            s.text.clone_from(&x.text);
            taken += 1;
        }
    }
    let tail = if kept.is_empty() { String::new() } else { format!("; not taken, another language: {}", kept.join(", ")) };
    let note = if voices.is_empty() { format!("NOTE {path} only compared: --second-for names the speakers to take from it") } else { format!("NOTE {taken} turn(s) of {} from {path}{tail}", voices.join(", ")) };
    Ok((differ, note))
}

/// Which voice speaks what, by the turns that are surely of one language; `None` = one language, or no labels.
fn voices_line(t: &Transcript) -> Option<String> {
    let mut rows: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for s in &t.segments {
        let row = rows.entry(s.speaker.as_deref()?).or_default();
        let all = checks::languages(&s.text);
        *row.entry(if let [one] = all.as_slice() { one } else { "unsure" }).or_default() += 1;
    }
    let mut spoken: Vec<&str> = rows.values().flat_map(|r| r.keys().copied()).filter(|l| *l != "unsure").collect();
    spoken.sort_unstable();
    spoken.dedup();
    let row = |(who, r): (&&str, &BTreeMap<&str, usize>)| {
        let of: Vec<String> = ["vi", "ja", "en", "unsure"].iter().filter_map(|l| r.get(l).map(|n| format!("{l} {n}"))).collect();
        format!("{who} {}", of.join(", "))
    };
    (spoken.len() > 1).then(|| format!("VOICES {}", rows.iter().map(row).collect::<Vec<_>>().join(" · ")))
}

/// `speaker_00=Lan`; a label that is not in the transcript is an error, or a wrong name would go unseen.
fn rename(t: &mut Transcript, mixed: &mut [(f64, String, String)], names: &[String]) -> Result<(), QErr> {
    let mut labels: Vec<&mut String> = t.segments.iter_mut().filter_map(|s| s.speaker.as_mut()).collect();
    labels.extend(t.lost.iter_mut().filter_map(|l| l.speaker.as_mut()));
    labels.extend(mixed.iter_mut().flat_map(|(_, a, b)| [a, b]));
    let mut pairs = Vec::new();
    for n in names {
        let Some((label, name)) = n.split_once('=').filter(|(a, b)| !a.is_empty() && !text::strip(b).is_empty()) else {
            return Err(QErr::usage(format!("argument --name: LABEL=NAME expected, got '{n}'")));
        };
        if !labels.iter().any(|l| *l == label) {
            return Err(QErr::usage(format!("argument --name: no speaker '{label}' in the transcript")));
        }
        pairs.push((label.to_owned(), text::strip(name).to_owned()));
    }
    for who in labels {
        if let Some((_, name)) = pairs.iter().find(|(l, _)| who == l) {
            who.clone_from(name);
        }
    }
    Ok(())
}

fn finding_line(f: &Finding) -> String {
    let at = f.at.map(|x| format!(" [{}]", stamp(x))).unwrap_or_default();
    format!("{} {}{at} {}", f.level, f.code, f.message)
}

/// The lines of the findings, at most `MAX_LINES` of one rule and level, `MAX_FINDINGS` in all.
fn finding_lines(found: &[Finding], all: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut i = 0;
    while let Some(first) = found.get(i) {
        let same = found.iter().skip(i).take_while(|f| (f.level, f.code) == (first.level, first.code)).count();
        let show = if all { same } else { same.min(MAX_LINES) };
        lines.extend(found.iter().skip(i).take(show).map(finding_line));
        if same > show {
            let rest = found.iter().skip(i + show).take(same - show).filter_map(|f| f.at).map(stamp);
            let places: Vec<String> = rest.take(MAX_PLACES).collect();
            lines.push(format!("{} {} and {} more: {}", first.level, first.code, same - show, places.join(", ")));
        }
        i += same;
    }
    if !all && lines.len() > MAX_FINDINGS {
        let more = lines.len() - MAX_FINDINGS;
        lines.truncate(MAX_FINDINGS);
        lines.push(format!("and {more} more lines: --all, or --full FILE"));
    }
    lines
}

fn listen_lines(items: &[listen::Item], all: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for kind in ["engines differ", "names", "never heard", "numbers"] {
        let of: Vec<&listen::Item> = items.iter().filter(|i| i.kind == kind).collect();
        if of.is_empty() {
            continue;
        }
        let text = |i: &&listen::Item| if kind == "never heard" { i.what.clone() } else { i.line() };
        if all {
            lines.extend(of.iter().map(|i| format!("LISTEN {kind}: {}", text(i))));
            continue;
        }
        let shown: Vec<String> = of.iter().take(MAX_PLACES).map(text).collect();
        let more = of.len().saturating_sub(MAX_PLACES);
        let tail = if more > 0 { format!(" · and {more} more: --all, or --full FILE") } else { String::new() };
        lines.push(format!("LISTEN {kind} ({}): {}{tail}", of.len(), shown.join(" · ")));
    }
    lines
}

fn number(x: Option<f64>) -> Value {
    x.map_or(Value::Null, |x| Value::from((x * 100.0).round() / 100.0))
}

fn one(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let turns = match a.value("diar").map(|p| (p, read::turns(p))) {
        Some((_, Ok(turns))) => Some(turns),
        Some((p, Err(e))) => return Ok(unreadable(p, &e)),
        None => None,
    };
    let mut t = match read::load(file, turns.as_deref()) {
        Ok(t) => t,
        Err(e) => return Ok(unreadable(file, &e)),
    };
    let mut notes: Vec<String> = Vec::new();
    if read::small_letters(&mut t) {
        notes.push(format!("NOTE {file} has capital letters only: shown in small letters, names too"));
    }
    let wanted: Vec<&str> = a.value("second-for").unwrap_or("").split([',', ' ']).filter(|v| !v.is_empty()).collect();
    let mut differ = Vec::new();
    match a.value("second") {
        None if !wanted.is_empty() => return Err(QErr::usage("argument --second-for: needs --second FILE")),
        None => {}
        Some(path) => {
            if t.form != read::ONE_PER_TURN {
                return Err(QErr::usage("argument --second: needs --diar, and one text for each turn in both files"));
            }
            let mut other = match read::load(path, turns.as_deref()) {
                Ok(o) => o,
                Err(e) => return Ok(unreadable(path, &e)),
            };
            read::small_letters(&mut other);
            let note;
            (differ, note) = second(&mut t, &other, &wanted, path)?;
            notes.push(note);
        }
    }
    let langs: Vec<String> = a
        .value("lang")
        .unwrap_or("")
        .split([',', ' ', '+'])
        .filter(|l| !l.is_empty())
        .map(|l| l.split(['-', '_']).next().unwrap_or(l).to_lowercase())
        .map(|l| checks::language(&l).unwrap_or(l))
        .collect();
    if let Some(bad) = langs.iter().find(|l| checks::language(l).is_none()) {
        return Err(QErr::usage(format!("argument --lang: '{bad}' is no language code (vi, ja, en)")));
    }
    if let Some(n) = a.int("speakers").filter(|n| *n < 1) {
        return Err(QErr::usage(format!("argument --speakers: {n} is no number of people")));
    }
    let (mut sound, mut length, mut note) = (None, None, None);
    if let Some(path) = a.value("audio") {
        if !Path::new(path).is_file() {
            return Ok(unreadable(path, &QErr::failed("no such file")));
        }
        if path.to_lowercase().ends_with(".wav") {
            match Sound::read(path) {
                Ok(s) => (length, sound) = (Some(s.length()), Some(s)),
                Err(e) => return Ok(unreadable(path, &e)),
            }
        } else {
            length = media::length(Path::new(path));
            let what = if length.is_some() { "only its length was read" } else { "nothing was read from it" };
            note = Some(format!("NOTE {path} is no WAV: {what}, silence and lost speech were not checked"));
        }
    }
    let mut mixed = match &turns {
        Some(turns) if t.form != read::ONE_PER_TURN => checks::merge(&mut t, turns),
        _ => Vec::new(),
    };
    let log = match a.value("log").map(|p| (p, read::text_of(p))) {
        Some((_, Ok(t))) => Some(t),
        // an engine with nothing to say leaves an empty file
        Some((p, Err(_))) if std::fs::metadata(p).is_ok_and(|m| m.len() == 0) => None,
        Some((p, Err(e))) => return Ok(unreadable(p, &e)),
        None => None,
    };
    rename(&mut t, &mut mixed, a.values("name"))?;
    let names = match a.value("glossary").map(|p| (p, listen::names(p))) {
        Some((_, Ok(n))) => n,
        Some((p, Err(e))) => return Ok(unreadable(p, &e)),
        None => Vec::new(),
    };
    let speakers = a.int("speakers").and_then(|n| usize::try_from(n).ok());
    let scope = Scope { langs: &langs, speakers, sound: sound.as_ref(), length, log: log.as_deref(), mixed: &mixed, named: !a.values("name").is_empty() };
    let mut found = checks::run(&t, &scope)?;
    let order = |f: &Finding| (f.level != "FAIL", f.code);
    found.sort_by(|a, b| order(a).cmp(&order(b)).then(a.at.unwrap_or(-1.0).total_cmp(&b.at.unwrap_or(-1.0))));
    let items = [differ, listen::list(&t.segments, &names)?].concat();

    let inputs: Vec<&str> =
        [Some(file), a.value("audio"), a.value("diar"), a.value("log"), a.value("glossary"), a.value("second")].into_iter().flatten().collect();
    // both files are looked at before one is written
    for path in [a.value("out"), a.value("full")].into_iter().flatten() {
        may_write(path, &inputs, a.flag("force"))?;
    }
    if let (Some(x), Some(y)) = (a.value("out"), a.value("full"))
        && same_file(x, y)
    {
        return Err(QErr::usage(format!("--out and --full name the same file: {x}")));
    }
    let mut wrote = Vec::new();
    if let Some(path) = a.value("out") {
        let body = compact(&t, &found, file, length.unwrap_or_else(|| t.last()));
        write(path, &body)?;
        let before = text::len(&read::text_of(file)?);
        let after = text::len(&body);
        wrote.push(format!("WROTE {path}: {} turns, {after} characters (the input has {before})", body.lines().count() - 1));
    }
    let fails = found.iter().filter(|f| f.level == "FAIL").count();
    let checks = found.len() - fails;
    let mut voices: Vec<&str> = t.segments.iter().filter_map(|s| s.speaker.as_deref()).collect();
    voices.sort_unstable();
    voices.dedup();
    let who = if t.labelled() { format!("{} speaker(s)", voices.len()) } else { "no speaker labels".to_owned() };
    let head = format!(
        "transcript_check: {}, {} segments, {}, {who}; {fails} FAIL, {checks} CHECK",
        t.form,
        t.segments.len(),
        stamp(length.unwrap_or_else(|| t.last()))
    );
    if let Some(path) = a.value("full") {
        let lines = [vec![head.clone()], finding_lines(&found, true), lost_lines(&t), listen_lines(&items, true)].concat();
        write(path, &sealed(&format!("{MARK}: {file}"), &format!("{}\n{NOTE}\n", lines.join("\n"))))?;
        wrote.push(format!("WROTE {path}: {} finding(s), {} place(s) to hear again", found.len(), items.len()));
    }
    if a.flag("json") {
        let list = |f: &Finding| {
            obj! {"level" => f.level, "code" => f.code, "at" => number(f.at), "message" => f.message.as_str()}
        };
        let v = obj! {
            "form" => t.form,
            "segments" => t.segments.len(),
            "seconds" => number(Some(length.unwrap_or_else(|| t.last()))),
            "speakers" => Value::Array(voices.iter().map(|v| Value::from(*v)).collect()),
            "fail" => fails,
            "check" => checks,
            "findings" => Value::Array(found.iter().map(list).collect()),
            "without_time" => Value::Array(
                t.lost.iter().map(|l| obj! {"after" => number(t.after(l)), "text" => l.text.as_str()}).collect()
            ),
            "listen" => Value::Array(
                items.iter().map(|i| obj! {"kind" => i.kind, "at" => number(Some(i.at)), "what" => i.what.as_str()}).collect()
            )
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&head);
        let lost = if a.flag("all") { lost_lines(&t) } else { Vec::new() };
        let lines = [finding_lines(&found, a.flag("all")), lost, listen_lines(&items, a.flag("all")), wrote];
        for l in voices_line(&t).into_iter().chain(lines.concat()) {
            out::line(&l);
        }
        for l in notes.iter().chain(&note).map(String::as_str).chain([NOTE]) {
            out::line(l);
        }
    }
    Ok(i32::from(fails > 0))
}

/// `q write transcript-check [batch | quotes] …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    match argv.split_first() {
        Some((word, rest)) if word == "batch" => batch::main(rest),
        Some((word, rest)) if word == "quotes" => quotes::main(rest),
        _ => one(argv),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }
}
