//! The forms of a transcript that `transcript-check` reads, told apart by their content: JSON of whisper.cpp
//! (`transcription`) and of openai-whisper, faster-whisper and WhisperX (`segments`), SRT, WebVTT, the lines of
//! whisper.cpp (`[00:00.000 --> 00:05.000] text`) and of sherpa-onnx (`0.318 -- 6.865: text`), and plain
//! `[mm:ss] Name: text`, and the table that openai-whisper writes (`start`, `end`, `text` with tabs, in milliseconds).
//! Also the speaker turns of a diarization file (sherpa-onnx or RTTM). A text whose time cannot be read is kept apart
//! (`Lost`), never dropped.

use super::re;
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::flags::I;
use qlib::{re_static, text};
use std::path::Path;

/// Ten hours of word-level JSON stay below this.
const MAX_BYTES: u64 = 256 * 1024 * 1024;

pub const ONE_PER_TURN: &str = "sherpa-onnx, one text for each turn";
const EMPTY: &str = "the file is empty: an engine can fail on every segment and still end with exit code 0; read what it printed";

// without a fraction of a second only when nothing else stands on the line
re_static!(CUE, r"^\s*(\d+(?::\d+){1,2}(?:[.,]\d+)?)\s*-->\s*(\d+(?::\d+){1,2}(?:[.,]\d+|(?=\s*$)))(.*)$");
// `align:start position:0%`, `X1:40 Y1:20`: where a cue stands on the picture
re_static!(SETTING, r"^[A-Za-z][A-Za-z0-9]*:[\w.,%-]+$");
// something with an arrow and digits, but no cue
re_static!(BAD_CUE, r"^[\s\d:.,]*\d[\s\d:.,]*(?:[-–—=]+\s*[>→]|[-–—=]*→|--+)[\s\d:.,]*$");
// the same between two cues, where no text is expected: `00:0x:04 --> 00:00:08`, `nan --> nan`
re_static!(BAD_TIMES, r"^(?!.*[^\W\d_]{5})(?=.*(?:\d|nan|null|none))[^\n]{0,60}(?:[-–—=]+\s*>|→|--)", I);
re_static!(VTT_NOTE, r"^(?:WEBVTT|NOTE|STYLE|REGION|X-TIMESTAMP-MAP)(?![^\s=:])");
// lines of a form with both times where one of them is broken: `[00:05 --> ] text`, `nan -- 6.8: text`, `[00:05] text`
re_static!(BAD_LINE, r"^\s*(?:\[[^\]]*[-–—=]+\s*>[^\]]*\]|\[\s*\d+:\d\d[^\]]*\]|(?:-?[\d.,:]+|nan|inf|none|null)\s+--+\s+(?:-?[\d.,:]+|nan|inf|none|null):)\s*(.*)$", I);
// `[--:--]` is what the compact transcript writes; `[00:75]`, `[??:12]` are nobody's time
re_static!(BAD_STAMP, r"^\s*[\[(［（【]\s*[\d?_x-]{1,3}(?:[:：][\d?_x-]{1,3}){1,2}(?:[.,]\d+)?\s*[\])］）】]\s*(.*)$");
re_static!(TSV_HEAD, r"^start\tend\ttext\s*$", I);
re_static!(WHISPER_LINE, r"^\s*\[(\d+(?::\d+){1,2}[.,]\d+)\s*-->\s*(\d+(?::\d+){1,2}[.,]\d+)\]\s*(.*)$");
re_static!(SHERPA_LINE, r"^\s*(\d+\.\d+)\s+--\s+(\d+\.\d+):\s*(.*)$");
re_static!(PLAIN, r"^\s*[\[(［（【]?(\d{1,3}(?:[:：][0-5]\d){1,2}(?:[.,]\d+)?)(?:\s*(?:-|–|—|~|〜|～|-->)\s*(\d{1,3}(?:[:：][0-5]\d){1,2}(?:[.,]\d+)?))?[\])］）】]?\s*(.*)$");
re_static!(NAME, r"^([^\s:：\[\](){}][^:：\[\](){}]{0,39}?)\s*[:：]\s*(.*)$");
re_static!(LABEL, r"^\s*[\[(]?((?:speaker|spk)[ _]?\d+|\(speaker [^)]*\))[\])]?\s*[:：]?\s*(.*)$", I);
re_static!(VOICE, r"^<v(?:\.[^\s>]*)?\s+([^>]+)>");
re_static!(TAG, r"</?[A-Za-z][^<>]*>|</>|<\d[\d:.]*>");
// what the compact transcript puts after a turn to be listened to
re_static!(MARK, r"\s*\[\? [A-Z0-9 ]+\]\s*$");
re_static!(TURN, r"^\s*(\d+\.\d+)\s+--\s+(\d+\.\d+)\s+(\S+)");
re_static!(RTTM, r"^SPEAKER\s+\S+\s+\S+\s+(\d+(?:\.\d+)?)\s+(\d+(?:\.\d+)?)\s+\S+\s+\S+\s+(\S+)");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&CUE, &SETTING, &BAD_CUE, &BAD_TIMES, &VTT_NOTE, &BAD_LINE, &BAD_STAMP, &TSV_HEAD, &WHISPER_LINE, &SHERPA_LINE, &PLAIN, &NAME, &LABEL, &VOICE, &TAG, &MARK, &TURN, &RTTM]
}

/// What the engine says about its own certainty; each value only where the form has it.
#[derive(Default, Clone, Copy)]
pub struct Trust {
    /// Mean probability of the tokens or words.
    pub p: Option<f64>,
    pub logprob: Option<f64>,
    pub no_speech: Option<f64>,
    pub compression: Option<f64>,
}

#[derive(Clone)]
pub struct Segment {
    pub start: f64,
    /// `None` in a form that has only start times.
    pub end: Option<f64>,
    pub text: String,
    pub speaker: Option<String>,
    pub trust: Trust,
}

/// A text of the file without a time that can be read.
pub struct Lost {
    /// It stands before this segment.
    pub before: usize,
    pub text: String,
    pub speaker: Option<String>,
    /// `false`: a line above the first time, which may be a heading.
    pub segment: bool,
}

#[derive(Default)]
pub struct Parts {
    segments: Vec<Segment>,
    lost: Vec<Lost>,
}

impl Parts {
    fn lose(&mut self, text: &str, speaker: Option<String>, segment: bool) {
        if text.chars().any(char::is_alphanumeric) {
            self.lost.push(Lost { before: self.segments.len(), text: text.to_owned(), speaker, segment });
        }
    }

    /// A segment, or a lost text when it has no start.
    fn add(&mut self, start: Option<f64>, s: Segment) {
        match start {
            Some(start) if !s.text.is_empty() => self.segments.push(Segment { start, ..s }),
            Some(_) => {}
            None => self.lose(&s.text, s.speaker, true),
        }
    }
}

pub struct Transcript {
    pub form: &'static str,
    pub segments: Vec<Segment>,
    pub lost: Vec<Lost>,
    /// Speaker turns for which the engine wrote no text.
    pub silent: Vec<Turn>,
}

impl Transcript {
    fn new(form: &'static str, parts: Parts) -> Transcript {
        Transcript { form, segments: parts.segments, lost: parts.lost, silent: vec![] }
    }

    /// The last time the transcript names.
    pub fn last(&self) -> f64 {
        self.segments.iter().map(|s| s.end.unwrap_or(s.start)).fold(0.0, f64::max)
    }

    /// The time of the segment before a lost text.
    pub fn after(&self, l: &Lost) -> Option<f64> {
        l.before.checked_sub(1).and_then(|i| self.segments.get(i)).map(|s| s.start)
    }

    pub fn labelled(&self) -> bool {
        self.segments.iter().any(|s| s.speaker.is_some())
    }
}

pub fn seconds(stamp: &str) -> f64 {
    let s = stamp.replace(',', ".").replace('：', ":");
    s.split(':').fold(0.0, |sum, part| sum * 60.0 + text::py_float(part).unwrap_or(0.0))
}

fn bytes(path: &str) -> Result<Vec<u8>, QErr> {
    let info = std::fs::metadata(path).map_err(|e| QErr::failed(e.to_string()))?;
    if !info.is_file() {
        return Err(QErr::failed("not a file"));
    }
    if info.len() > MAX_BYTES {
        return Err(QErr::failed("more than 256 MiB: not a transcript"));
    }
    qlib::fs::read_bytes(Path::new(path))
}

/// The text of a file. whisper.cpp cuts a Vietnamese or Japanese letter in two when it writes the tokens of `-ojf`:
/// such a file is UTF-8 with broken spots, not a file in an old Japanese encoding.
pub fn text_of(path: &str) -> Result<String, QErr> {
    let raw = bytes(path)?;
    if raw.is_empty() {
        return Err(QErr::failed(EMPTY));
    }
    if raw.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') && std::str::from_utf8(&raw).is_err() {
        return Ok(String::from_utf8_lossy(&raw).into_owned());
    }
    let (t, _) = qlib::enc::decode_any(&raw).ok_or_else(|| QErr::failed(crate::source::UNKNOWN))?;
    Ok(qlib::fs::universal_newlines(&t))
}

fn f(v: &Value, key: &str) -> Option<f64> {
    let x = v.get(key)?;
    x.as_f64().or_else(|| x.as_str().and_then(text::py_float)).filter(|x| x.is_finite())
}

/// A time of a JSON field: seconds, or a stamp such as `00:01:02.500`.
fn time(v: &Value, key: &str) -> Option<f64> {
    f(v, key).or_else(|| v.get(key)?.as_str().and_then(clock)).filter(|x| *x >= 0.0)
}

/// `00:01:02,500`, and nothing that only looks like it.
fn clock(stamp: &str) -> Option<f64> {
    let parts: Vec<&str> = text::strip(stamp).split(':').collect();
    let digits = |p: &&str| p.starts_with(|c: char| c.is_ascii_digit()) && p.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
    ((2..=3).contains(&parts.len()) && parts.iter().all(digits)).then(|| seconds(text::strip(stamp)))
}

fn mean(all: impl Iterator<Item = f64>) -> Option<f64> {
    let (n, sum) = all.fold((0u32, 0.0), |(n, s), x| (n + 1, s + x));
    (n > 0).then(|| sum / f64::from(n))
}

fn clean(t: &str) -> String {
    text::split_ws(&text::nfc(t)).join(" ")
}

/// `transcription` of whisper.cpp (`-oj`, `-ojf`).
fn whisper_cpp(list: &[Value]) -> Parts {
    let mut out = Parts::default();
    for v in list {
        let at = |k: &str| {
            let ms = v.get("offsets").and_then(|o| f(o, k)).map(|x| x / 1000.0).filter(|x| *x >= 0.0);
            ms.or_else(|| v.get("timestamps").and_then(|t| time(t, k)))
        };
        let tokens = v.get("tokens").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        // `[_BEG_]` and the time tokens say nothing about a word
        let spoken = tokens.iter().filter(|t| {
            let s = t.get("text").and_then(Value::as_str).unwrap_or("");
            !s.starts_with("[_") && s.chars().any(|c| c.is_alphanumeric() || c == '\u{fffd}')
        });
        let segment = Segment {
            start: 0.0,
            end: at("to"),
            text: clean(v.get("text").and_then(Value::as_str).unwrap_or("")),
            speaker: v.get("speaker").and_then(Value::as_str).map(str::to_owned),
            trust: Trust { p: mean(spoken.filter_map(|t| f(t, "p"))), ..Trust::default() },
        };
        out.add(at("from"), segment);
    }
    out
}

/// `segments` of openai-whisper, faster-whisper and WhisperX, or a bare list of such objects.
fn segments(list: &[Value]) -> Parts {
    let mut out = Parts::default();
    for v in list {
        let words = v.get("words").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let p = mean(words.iter().filter_map(|w| f(w, "probability").or_else(|| f(w, "score"))));
        let segment = Segment {
            start: 0.0,
            end: time(v, "end"),
            text: clean(v.get("text").and_then(Value::as_str).unwrap_or("")),
            speaker: v.get("speaker").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned),
            trust: Trust {
                p,
                logprob: f(v, "avg_logprob"),
                no_speech: f(v, "no_speech_prob"),
                compression: f(v, "compression_ratio"),
            },
        };
        out.add(time(v, "start"), segment);
    }
    out
}

fn from_json(t: &str) -> Result<Transcript, QErr> {
    // Python writes NaN, which is not JSON
    let data = pyjson::loads(t).or_else(|_| {
        let odd = [": NaN", ":NaN", ": Infinity", ":Infinity", ": -Infinity", ":-Infinity"];
        pyjson::loads(&odd.iter().fold(t.to_owned(), |t, x| t.replace(x, ": null")))
    });
    let data = match data {
        Ok(v) => v,
        Err(e) => {
            // one object per line
            let rows: Result<Vec<Value>, QErr> =
                t.lines().filter(|l| !text::strip(l).is_empty()).map(pyjson::loads).collect();
            Value::Array(rows.map_err(|_| QErr::failed(format!("not valid JSON ({}): cut off?", e.msg)))?)
        }
    };
    // `sherpa-onnx-offline a.wav b.wav`: one line for each file, without times and without the names of the files
    let rows = data.as_array().map_or_else(|| std::slice::from_ref(&data), Vec::as_slice);
    let bare = |v: &Value| v.get("text").is_some_and(Value::is_string) && ["start", "segments", "transcription"].iter().all(|k| v.get(k).is_none());
    if !rows.is_empty() && rows.iter().all(bare) {
        let text = |v: &Value| clean(v.get("text").and_then(Value::as_str).unwrap_or(""));
        let segment = |v| Segment { start: 0.0, end: None, text: text(v), speaker: None, trust: Trust::default() };
        return Ok(Transcript { form: ONE_PER_TURN, segments: rows.iter().map(segment).collect(), lost: vec![], silent: vec![] });
    }
    if let Some(list) = data.get("transcription").and_then(Value::as_array) {
        return Ok(Transcript::new("whisper.cpp JSON", whisper_cpp(list)));
    }
    let list = data.get("segments").and_then(Value::as_array).or(data.as_array());
    let Some(list) = list else {
        return Err(QErr::failed("JSON without `transcription` (whisper.cpp) or `segments` (whisper, WhisperX)"));
    };
    Ok(Transcript::new("whisper JSON", segments(list)))
}

/// The label that WhisperX and others write before the text of a cue.
fn label(t: &str) -> Result<(Option<String>, String), QErr> {
    Ok(match re(&LABEL)?.match_start(t) {
        Some(m) => (Some(m.group_str(1).to_owned()), m.group_str(2).to_owned()),
        None => (None, t.to_owned()),
    })
}

fn cues(t: &str) -> Result<Parts, QErr> {
    let (cue, setting, voice, tag) = (re(&CUE)?, re(&SETTING)?, re(&VOICE)?, re(&TAG)?);
    let lines: Vec<&str> = t.lines().collect();
    let read = |raw: &str| -> Result<(Option<String>, String), QErr> {
        let named = voice.match_start(raw).map(|v| text::strip(v.group_str(1)).to_owned());
        let plain = tag.sub("", raw, 0)?.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">");
        let (found, body) = label(&clean(&plain.replace("&amp;", "&")))?;
        Ok((named.or(found), body))
    };
    let place = |out: &mut Parts, texts: Vec<(bool, String)>| -> Result<(), QErr> {
        for (broken, t) in texts {
            let (speaker, body) = read(&t)?;
            match out.segments.last_mut().filter(|_| !broken) {
                // a blank line inside a cue
                Some(s) => s.text = clean(&format!("{} {body}", s.text)),
                None => out.lose(&body, speaker, broken),
            }
        }
        Ok(())
    };
    let web = t.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace()).starts_with("WEBVTT");
    let mut out = Parts::default();
    let mut stray: Vec<&str> = Vec::new(); // lines since the last cue that belong to none
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        i += 1;
        let Some(m) = cue.match_start(line) else {
            stray.push(line);
            continue;
        };
        place(&mut out, stray_texts(&std::mem::take(&mut stray), web)?)?;
        let mut body: Vec<&str> = Vec::new();
        // text on the line of the times
        if !text::split_ws(m.group_str(3)).iter().all(|w| setting.is_match(w)) {
            body.push(m.group_str(3));
        }
        while let Some(l) = lines.get(i).filter(|l| !text::strip(l).is_empty() && cue.match_start(l).is_none()) {
            body.push(l);
            i += 1;
        }
        // the number of the next cue, when no blank line stands before it
        let numbered = body.last().is_some_and(|l| text::strip(l).chars().all(|c| c.is_ascii_digit()));
        if numbered && lines.get(i).is_some_and(|l| cue.match_start(l).is_some()) {
            body.pop();
        }
        // the next cue is broken and no blank line stands before it
        let bad = re(&BAD_CUE)?;
        let mut kept = body.len();
        if let Some(at) = body.iter().position(|l| bad.is_match(l)) {
            let own = |l: &&str| text::strip(l).chars().all(|c| c.is_ascii_digit());
            kept = if at > 0 && body.get(at - 1).is_some_and(own) { at - 1 } else { at };
        }
        stray = body.split_off(kept);
        let (speaker, body) = read(&body.join(" "))?;
        let (start, end) = (seconds(m.group_str(1)), Some(seconds(m.group_str(2))));
        out.add(Some(start), Segment { start, end, text: body, speaker, trust: Trust::default() });
    }
    place(&mut out, stray_texts(&stray, false)?)?;
    Ok(out)
}

/// The texts among the lines between two cues (no number, no name of the next cue, no note of WebVTT), and whether a
/// broken time stands before each.
fn stray_texts(lines: &[&str], name_follows: bool) -> Result<Vec<(bool, String)>, QErr> {
    let (bad, note) = (re(&BAD_TIMES)?, re(&VTT_NOTE)?);
    let blank = |l: &&str| text::strip(l.trim_start_matches('\u{feff}')).is_empty();
    let blocks: Vec<&[&str]> = lines.split(blank).filter(|b| !b.is_empty()).collect();
    let mut out = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if block.first().is_some_and(|l| note.match_start(l.trim_start_matches('\u{feff}')).is_some()) {
            continue;
        }
        // a line of its own that touches a cue of WebVTT is the name of the cue
        if name_follows && i + 1 == blocks.len() && block.len() == 1 && !lines.last().is_none_or(blank) {
            continue;
        }
        let mut texts: Vec<(bool, String)> = vec![(false, String::new())];
        for l in *block {
            let number = text::strip(l).chars().all(|c| c.is_ascii_digit());
            if bad.is_match(l) {
                texts.push((true, String::new()));
            } else if !number
                && let Some((_, last)) = texts.last_mut()
            {
                last.push_str(l);
                last.push(' ');
            }
        }
        out.extend(texts.into_iter().filter(|t| !text::strip(&t.1).is_empty()));
    }
    Ok(out)
}

/// Lines with both times: whisper.cpp on the screen, sherpa-onnx. Other lines are messages of the program.
fn timed_lines(t: &str, form: &'static qlib::re::StaticRe) -> Result<Parts, QErr> {
    let (form, bad) = (re(form)?, re(&BAD_LINE)?);
    let mut out = Parts::default();
    for line in t.lines() {
        let Some(m) = form.match_start(line) else {
            if let Some(b) = bad.match_start(line) {
                let (speaker, body) = label(&clean(b.group_str(1)))?;
                out.lose(&body, speaker, true);
            }
            continue;
        };
        let (speaker, body) = label(&clean(m.group_str(3)))?;
        let (start, end) = (seconds(m.group_str(1)), Some(seconds(m.group_str(2))));
        out.add(Some(start), Segment { start, end, text: body, speaker, trust: Trust::default() });
    }
    Ok(out)
}

/// The table of openai-whisper: milliseconds, and a tab in the text is a space.
fn table(t: &str) -> Parts {
    let mut out = Parts::default();
    for line in t.lines().skip(1).filter(|l| !text::strip(l).is_empty()) {
        let cells: Vec<&str> = line.splitn(3, '\t').collect();
        let ms = |i: usize| cells.get(i).copied().and_then(text::py_float).filter(|x| x.is_finite() && *x >= 0.0).map(|x| x / 1000.0);
        let text = clean(cells.get(2).copied().unwrap_or(line));
        out.add(ms(0).filter(|_| cells.len() == 3), Segment { start: 0.0, end: ms(1), text, speaker: None, trust: Trust::default() });
    }
    out
}

fn plain(t: &str) -> Result<Parts, QErr> {
    enum At {
        Segment(usize),
        Lost(usize),
    }
    let (line_re, bad, name, mark) = (re(&PLAIN)?, re(&BAD_STAMP)?, re(&NAME)?, re(&MARK)?);
    let mut out = Parts::default();
    let mut last: Option<At> = None;
    for line in t.lines().filter(|l| !l.starts_with('#')) {
        let line = mark.sub("", line, 0)?;
        if let Some(m) = line_re.match_start(&line) {
            last = Some(At::Segment(out.segments.len()));
            out.segments.push(Segment {
                start: seconds(m.group_str(1)),
                end: m.group(2).map(seconds),
                text: clean(m.group_str(3)),
                speaker: None,
                trust: Trust::default(),
            });
            continue;
        }
        let body = clean(bad.match_start(&line).map_or(line.as_str(), |b| b.group_str(1)));
        let old = if bad.match_start(&line).is_some() { None } else { last.as_ref() };
        let into = match old {
            Some(At::Segment(i)) => out.segments.get_mut(*i).map(|s| &mut s.text),
            Some(At::Lost(i)) => out.lost.get_mut(*i).map(|s| &mut s.text),
            None => None,
        };
        match into {
            Some(text) => *text = clean(&format!("{text} {body}")),
            None if body.chars().any(char::is_alphanumeric) => {
                let segment = bad.match_start(&line).is_some();
                out.lost.push(Lost { before: out.segments.len(), text: body, speaker: None, segment });
                last = Some(At::Lost(out.lost.len() - 1));
            }
            None => {}
        }
    }
    // "Kết luận: …" is a name only where names stand before most lines, or where the same one comes again
    let split = |t: &String| name.match_start(t).map(|m| (text::strip(m.group_str(1)).to_owned(), m.group_str(2).to_owned()));
    let mut rows: Vec<(&mut Option<String>, &mut String)> = out.segments.iter_mut().map(|s| (&mut s.speaker, &mut s.text)).collect();
    rows.extend(out.lost.iter_mut().filter(|l| l.segment).map(|l| (&mut l.speaker, &mut l.text)));
    let named: Vec<Option<(String, String)>> = rows.iter().map(|r| split(r.1)).collect();
    let most = named.iter().flatten().count() * 10 >= rows.len() * 8;
    for ((speaker, text), found) in rows.into_iter().zip(&named) {
        let Some((who, rest)) = found else { continue };
        let again = named.iter().flatten().filter(|(n, _)| n == who).count() > 1;
        if (most || again) && text::split_ws(who).len() <= 5 {
            (*speaker, *text) = (Some(who.clone()), rest.clone());
        }
    }
    Ok(out)
}

fn any_line(t: &str, form: &'static qlib::re::StaticRe) -> Result<bool, QErr> {
    let form = re(form)?;
    Ok(t.lines().any(|l| form.match_start(l).is_some()))
}

pub fn parse(t: &str) -> Result<Transcript, QErr> {
    let head = t.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace());
    if head.is_empty() {
        return Err(QErr::failed(EMPTY));
    }
    let json = head.starts_with('{') || head.starts_with("[{") || head.starts_with("[\n") || head.starts_with("[]");
    let mut found = if json {
        from_json(head)?
    } else if any_line(head.lines().next().unwrap_or(""), &TSV_HEAD)? {
        Transcript::new("whisper TSV", table(head))
    } else if any_line(t, &WHISPER_LINE)? {
        Transcript::new("whisper.cpp text", timed_lines(t, &WHISPER_LINE)?)
    } else if any_line(t, &CUE)? {
        Transcript::new(if head.starts_with("WEBVTT") { "WebVTT" } else { "SRT" }, cues(t)?)
    } else if any_line(t, &SHERPA_LINE)? {
        Transcript::new("sherpa-onnx text", timed_lines(t, &SHERPA_LINE)?)
    } else {
        Transcript::new("plain", plain(t)?)
    };
    if found.form == "plain" {
        // a time without a text says nothing, and the place of a lost text is counted without it
        let empty: Vec<usize> = (0..found.segments.len()).filter(|i| found.segments.get(*i).is_some_and(|s| s.text.is_empty())).collect();
        for l in &mut found.lost {
            l.before -= empty.iter().filter(|i| **i < l.before).count();
        }
        found.segments.retain(|s| !s.text.is_empty());
    }
    if found.segments.is_empty() {
        let lost = found.lost.iter().filter(|l| l.segment).count();
        if lost > 0 {
            return Err(QErr::failed(format!("none of the {lost} text(s) has a time that can be read")));
        }
        return Err(QErr::failed(
            "no line with a time and a text: not SRT, VTT, TSV, whisper JSON, sherpa-onnx output or `[mm:ss] Name: text`, or the engine wrote nothing",
        ));
    }
    Ok(found)
}

/// An engine that writes capital letters only: into small letters with a capital at the start of each text. Nothing else
/// is changed, so names have a small letter as well. Was it such a transcript?
pub fn small_letters(t: &mut Transcript) -> bool {
    let all = || t.segments.iter().flat_map(|s| s.text.chars());
    if all().any(char::is_lowercase) || all().filter(|c| c.is_uppercase()).count() < 20 {
        return false;
    }
    for text in t.segments.iter_mut().map(|s| &mut s.text).chain(t.lost.iter_mut().map(|l| &mut l.text)) {
        let small = text.to_lowercase();
        let mut rest = small.chars();
        *text = rest.next().map_or_else(String::new, |c| c.to_uppercase().chain(rest).collect());
    }
    true
}

/// `turns`: the stretches the recording was cut into, for an output that has no times of its own.
pub fn load(path: &str, turns: Option<&[Turn]>) -> Result<Transcript, QErr> {
    let mut t = parse(&text_of(path)?)?;
    if t.form != ONE_PER_TURN {
        return Ok(t);
    }
    let Some(turns) = turns else {
        return Err(QErr::failed("texts without times: name the speaker turns that the recording was cut into with --diar"));
    };
    if turns.len() != t.segments.len() {
        return Err(QErr::failed(format!(
            "{} texts for {} speaker turns: the engine skipped a file, or it is not the same cut",
            t.segments.len(),
            turns.len()
        )));
    }
    for (s, turn) in std::mem::take(&mut t.segments).into_iter().zip(turns) {
        if s.text.is_empty() {
            t.silent.push(turn.clone());
        } else {
            t.segments.push(Segment { start: turn.start, end: Some(turn.end), speaker: Some(turn.speaker.clone()), ..s });
        }
    }
    if t.segments.is_empty() {
        return Err(QErr::failed(EMPTY));
    }
    Ok(t)
}

/// One stretch of one voice.
#[derive(Clone)]
pub struct Turn {
    pub start: f64,
    pub end: f64,
    pub speaker: String,
}

pub fn turns(path: &str) -> Result<Vec<Turn>, QErr> {
    let t = text_of(path)?;
    let (turn, rttm) = (re(&TURN)?, re(&RTTM)?);
    let mut out = Vec::new();
    for line in t.lines() {
        if let Some(m) = turn.match_start(line) {
            let (start, end) = (seconds(m.group_str(1)), seconds(m.group_str(2)));
            out.push(Turn { start, end, speaker: m.group_str(3).to_owned() });
        } else if let Some(m) = rttm.match_start(line) {
            let start = seconds(m.group_str(1));
            out.push(Turn { start, end: start + seconds(m.group_str(2)), speaker: m.group_str(3).to_owned() });
        }
    }
    if out.is_empty() {
        return Err(QErr::failed("no speaker turn (`0.318 -- 6.865 speaker_00` or RTTM)"));
    }
    Ok(out)
}
