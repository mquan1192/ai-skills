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
use read::{Segment, Transcript};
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
/// First words of every file this command writes; such a file may be written again.
const MARK: &str = "# q write transcript-check";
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
        Opt::append("name").help("speaker_00=Lan, once a person has confirmed it"),
        Opt::value("glossary").help("names and terms: one per line, or a glossary table"),
        Opt::value("log").help("what the engine printed while it worked"),
        Opt::value("out").help("write the compact transcript, one line per turn"),
        Opt::value("full").help("write every finding and every place to hear again"),
        Opt::flag("force").help("replace an --out or --full file that this command did not write"),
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

/// Write a file that an option names. It never replaces an input, nor a file of somebody else.
fn write(path: &str, content: &str, inputs: &[&str], force: bool) -> Result<(), QErr> {
    let target = Path::new(path);
    if target.exists() {
        let real = qlib::fs::realpath(target);
        if inputs.iter().any(|i| qlib::fs::realpath(Path::new(i)) == real) {
            return Err(QErr::usage(format!("{path} is an input of this command: name another file")));
        }
        let own = std::fs::read(target).is_ok_and(|b| b.starts_with(MARK.as_bytes()));
        if !own && !force {
            return Err(QErr::usage(format!("{path} exists and was not written by this command: another name, or --force")));
        }
    }
    qlib::fs::write_text_lf(target, content)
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
    let mut lines: Vec<(f64, Option<&str>, String, f64)> = Vec::new(); // start, speaker, text, end
    for s in &t.segments {
        let end = s.end.unwrap_or(s.start);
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
    let name = Path::new(source).file_name().map_or_else(|| source.into(), |n| n.to_string_lossy());
    let mut all = format!(
        "{MARK}: {name}, {}. Machine transcript, not checked by a person; [? TCnn] = listen again.\n",
        stamp(length)
    );
    for (i, (start, who, body, _)) in lines.iter().enumerate() {
        let until = lines.get(i + 1).map_or(f64::INFINITY, |l| l.0);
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
    all
}

/// `speaker_00=Lan`; a label that is not in the transcript is an error, or a wrong name would go unseen.
fn rename(segments: &mut [Segment], mixed: &mut [(f64, String, String)], names: &[String]) -> Result<(), QErr> {
    let mut pairs = Vec::new();
    for n in names {
        let Some((label, name)) = n.split_once('=').filter(|(a, b)| !a.is_empty() && !text::strip(b).is_empty()) else {
            return Err(QErr::usage(format!("argument --name: LABEL=NAME expected, got '{n}'")));
        };
        if !segments.iter().any(|s| s.speaker.as_deref() == Some(label)) && !mixed.iter().any(|(_, a, b)| a == label || b == label) {
            return Err(QErr::usage(format!("argument --name: no speaker '{label}' in the transcript")));
        }
        pairs.push((label.to_owned(), text::strip(name).to_owned()));
    }
    for s in segments {
        if let Some((_, name)) = pairs.iter().find(|(l, _)| s.speaker.as_ref() == Some(l)) {
            s.speaker = Some(name.clone());
        }
    }
    for who in mixed.iter_mut().flat_map(|(_, a, b)| [a, b]) {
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
    for kind in ["names", "never heard", "numbers"] {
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
    let langs: Vec<String> = a
        .value("lang")
        .unwrap_or("")
        .split([',', ' ', '+'])
        .filter(|l| !l.is_empty())
        .map(|l| l.split(['-', '_']).next().unwrap_or(l).to_lowercase())
        .map(|l| if l == "jp" { "ja".to_owned() } else { l })
        .collect();
    if let Some(bad) = langs.iter().find(|l| !matches!(l.len(), 2 | 3) || !l.chars().all(|c| c.is_ascii_lowercase())) {
        return Err(QErr::usage(format!("argument --lang: '{bad}' is no language code (vi, ja, en)")));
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
    rename(&mut t.segments, &mut mixed, a.values("name"))?;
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
    let items = listen::list(&t.segments, &names)?;

    let inputs: Vec<&str> =
        [Some(file), a.value("audio"), a.value("diar"), a.value("log"), a.value("glossary")].into_iter().flatten().collect();
    let mut wrote = Vec::new();
    if let Some(path) = a.value("out") {
        let body = compact(&t, &found, file, length.unwrap_or_else(|| t.last()));
        write(path, &body, &inputs, a.flag("force"))?;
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
        let lines = [vec![format!("{MARK}: {file}"), head.clone()], finding_lines(&found, true), listen_lines(&items, true)].concat();
        write(path, &format!("{}\n{NOTE}\n", lines.join("\n")), &inputs, a.flag("force"))?;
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
            "listen" => Value::Array(
                items.iter().map(|i| obj! {"kind" => i.kind, "at" => number(Some(i.at)), "what" => i.what.as_str()}).collect()
            )
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&head);
        let lines = [finding_lines(&found, a.flag("all")), listen_lines(&items, a.flag("all")), wrote];
        for l in lines.concat() {
            out::line(&l);
        }
        for l in note.iter().map(String::as_str).chain([NOTE]) {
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
