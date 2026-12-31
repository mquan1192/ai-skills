//! The forms of a transcript that `transcript-check` reads, told apart by their content: JSON of whisper.cpp
//! (`transcription`) and of openai-whisper, faster-whisper and WhisperX (`segments`), SRT, WebVTT, the lines of
//! whisper.cpp (`[00:00.000 --> 00:05.000] text`) and of sherpa-onnx (`0.318 -- 6.865: text`), and plain
//! `[mm:ss] Name: text`. Also the speaker turns of a diarization file (sherpa-onnx or RTTM).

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

re_static!(CUE, r"^\s*(\d+(?::\d+){1,2}[.,]\d+)\s*-->\s*(\d+(?::\d+){1,2}[.,]\d+)");
re_static!(WHISPER_LINE, r"^\s*\[(\d+(?::\d+){1,2}[.,]\d+)\s*-->\s*(\d+(?::\d+){1,2}[.,]\d+)\]\s*(.*)$");
re_static!(SHERPA_LINE, r"^\s*(\d+\.\d+)\s+--\s+(\d+\.\d+):\s*(.*)$");
re_static!(PLAIN, r"^\s*[\[(]?(\d{1,3}(?::[0-5]\d){1,2}(?:[.,]\d+)?)(?:\s*(?:-|–|—|~|-->)\s*(\d{1,3}(?::[0-5]\d){1,2}(?:[.,]\d+)?))?[\])]?\s*(.*)$");
re_static!(NAME, r"^([^\s:：\[\](){}][^:：\[\](){}]{0,39}?)\s*[:：]\s*(.*)$");
re_static!(LABEL, r"^\s*[\[(]?((?:speaker|spk)[ _]?\d+|\(speaker [^)]*\))[\])]?\s*[:：]?\s*(.*)$", I);
re_static!(VOICE, r"^<v(?:\.[^\s>]*)?\s+([^>]+)>");
re_static!(TAG, r"</?[A-Za-z][^<>]*>|</>|<\d[\d:.]*>");
// what the compact transcript puts after a turn to be listened to
re_static!(MARK, r"\s*\[\? [A-Z0-9 ]+\]\s*$");
re_static!(TURN, r"^\s*(\d+\.\d+)\s+--\s+(\d+\.\d+)\s+(\S+)");
re_static!(RTTM, r"^SPEAKER\s+\S+\s+\S+\s+(\d+(?:\.\d+)?)\s+(\d+(?:\.\d+)?)\s+\S+\s+\S+\s+(\S+)");

pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&CUE, &WHISPER_LINE, &SHERPA_LINE, &PLAIN, &NAME, &LABEL, &VOICE, &TAG, &MARK, &TURN, &RTTM]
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

pub struct Transcript {
    pub form: &'static str,
    pub segments: Vec<Segment>,
    /// Speaker turns for which the engine wrote no text.
    pub silent: Vec<Turn>,
}

impl Transcript {
    /// The last time the transcript names.
    pub fn last(&self) -> f64 {
        self.segments.iter().map(|s| s.end.unwrap_or(s.start)).fold(0.0, f64::max)
    }

    pub fn labelled(&self) -> bool {
        self.segments.iter().any(|s| s.speaker.is_some())
    }
}

pub fn seconds(stamp: &str) -> f64 {
    let s = stamp.replace(',', ".");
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

fn mean(all: impl Iterator<Item = f64>) -> Option<f64> {
    let (n, sum) = all.fold((0u32, 0.0), |(n, s), x| (n + 1, s + x));
    (n > 0).then(|| sum / f64::from(n))
}

fn clean(t: &str) -> String {
    text::split_ws(&text::nfc(t)).join(" ")
}

/// `transcription` of whisper.cpp (`-oj`, `-ojf`).
fn whisper_cpp(list: &[Value]) -> Vec<Segment> {
    let one = |v: &Value| {
        let time = |k: &str| {
            let ms = v.get("offsets").and_then(|o| f(o, k)).map(|x| x / 1000.0);
            ms.or_else(|| v.get("timestamps").and_then(|t| t.get(k)).and_then(Value::as_str).map(seconds))
        };
        let tokens = v.get("tokens").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        // `[_BEG_]` and the time tokens say nothing about a word
        let spoken = tokens.iter().filter(|t| {
            let s = t.get("text").and_then(Value::as_str).unwrap_or("");
            !s.starts_with("[_") && s.chars().any(|c| c.is_alphanumeric() || c == '\u{fffd}')
        });
        Some(Segment {
            start: time("from")?,
            end: time("to"),
            text: clean(v.get("text").and_then(Value::as_str)?),
            speaker: v.get("speaker").and_then(Value::as_str).map(str::to_owned),
            trust: Trust { p: mean(spoken.filter_map(|t| f(t, "p"))), ..Trust::default() },
        })
    };
    list.iter().filter_map(one).collect()
}

/// `segments` of openai-whisper, faster-whisper and WhisperX, or a bare list of such objects.
fn segments(list: &[Value]) -> Vec<Segment> {
    let one = |v: &Value| {
        let words = v.get("words").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let p = mean(words.iter().filter_map(|w| f(w, "probability").or_else(|| f(w, "score"))));
        Some(Segment {
            start: f(v, "start")?,
            end: f(v, "end"),
            text: clean(v.get("text").and_then(Value::as_str)?),
            speaker: v.get("speaker").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned),
            trust: Trust {
                p,
                logprob: f(v, "avg_logprob"),
                no_speech: f(v, "no_speech_prob"),
                compression: f(v, "compression_ratio"),
            },
        })
    };
    list.iter().filter_map(one).collect()
}

fn from_json(t: &str) -> Result<Transcript, QErr> {
    // Python writes NaN, which is not JSON
    let data = pyjson::loads(t).or_else(|_| pyjson::loads(&t.replace(": NaN", ": null")));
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
        return Ok(Transcript { form: ONE_PER_TURN, segments: rows.iter().map(segment).collect(), silent: vec![] });
    }
    if let Some(list) = data.get("transcription").and_then(Value::as_array) {
        return Ok(Transcript { form: "whisper.cpp JSON", segments: whisper_cpp(list), silent: vec![] });
    }
    let list = data.get("segments").and_then(Value::as_array).or(data.as_array());
    let Some(list) = list else {
        return Err(QErr::failed("JSON without `transcription` (whisper.cpp) or `segments` (whisper, WhisperX)"));
    };
    Ok(Transcript { form: "whisper JSON", segments: segments(list), silent: vec![] })
}

/// The label that WhisperX and others write before the text of a cue.
fn label(t: &str) -> Result<(Option<String>, String), QErr> {
    Ok(match re(&LABEL)?.match_start(t) {
        Some(m) => (Some(m.group_str(1).to_owned()), m.group_str(2).to_owned()),
        None => (None, t.to_owned()),
    })
}

fn cues(t: &str) -> Result<Vec<Segment>, QErr> {
    let (cue, voice, tag) = (re(&CUE)?, re(&VOICE)?, re(&TAG)?);
    let lines: Vec<&str> = t.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        i += 1;
        let Some(m) = cue.match_start(line) else { continue };
        let mut body: Vec<&str> = Vec::new();
        while let Some(l) = lines.get(i).filter(|l| !text::strip(l).is_empty() && cue.match_start(l).is_none()) {
            body.push(l);
            i += 1;
        }
        // the number of the next cue, when no blank line stands before it
        let numbered = body.last().is_some_and(|l| text::strip(l).chars().all(|c| c.is_ascii_digit()));
        if numbered && lines.get(i).is_some_and(|l| cue.match_start(l).is_some()) {
            body.pop();
        }
        let raw = body.join(" ");
        let named = voice.match_start(&raw).map(|v| text::strip(v.group_str(1)).to_owned());
        let plain = tag.sub("", &raw, 0)?.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">");
        let (found, body) = label(&clean(&plain.replace("&amp;", "&")))?;
        out.push(Segment {
            start: seconds(m.group_str(1)),
            end: Some(seconds(m.group_str(2))),
            text: body,
            speaker: named.or(found),
            trust: Trust::default(),
        });
    }
    Ok(out)
}

/// Lines with both times: whisper.cpp on the screen, sherpa-onnx.
fn timed_lines(t: &str, form: &'static qlib::re::StaticRe) -> Result<Vec<Segment>, QErr> {
    let form = re(form)?;
    let mut out = Vec::new();
    for line in t.lines() {
        let Some(m) = form.match_start(line) else { continue };
        let (speaker, body) = label(&clean(m.group_str(3)))?;
        let (start, end) = (seconds(m.group_str(1)), Some(seconds(m.group_str(2))));
        out.push(Segment { start, end, text: body, speaker, trust: Trust::default() });
    }
    Ok(out)
}

fn plain(t: &str) -> Result<Vec<Segment>, QErr> {
    let (line_re, name, mark) = (re(&PLAIN)?, re(&NAME)?, re(&MARK)?);
    let mut out: Vec<Segment> = Vec::new();
    for line in t.lines().filter(|l| !l.starts_with('#')) {
        let line = mark.sub("", line, 0)?;
        match line_re.match_start(&line) {
            Some(m) => out.push(Segment {
                start: seconds(m.group_str(1)),
                end: m.group(2).map(seconds),
                text: clean(m.group_str(3)),
                speaker: None,
                trust: Trust::default(),
            }),
            None => {
                if let Some(last) = out.last_mut() {
                    last.text = clean(&format!("{} {line}", last.text));
                }
            }
        }
    }
    // "Kết luận: …" is a name only where names stand before most lines, or where the same one comes again
    let split = |s: &Segment| {
        name.match_start(&s.text).map(|m| (text::strip(m.group_str(1)).to_owned(), m.group_str(2).to_owned()))
    };
    let named: Vec<Option<(String, String)>> = out.iter().map(split).collect();
    let most = named.iter().flatten().count() * 10 >= out.len() * 8;
    for (i, s) in out.iter_mut().enumerate() {
        let Some(Some((who, rest))) = named.get(i) else { continue };
        let again = named.iter().flatten().filter(|(n, _)| n == who).count() > 1;
        if (most || again) && text::split_ws(who).len() <= 5 {
            (s.speaker, s.text) = (Some(who.clone()), rest.clone());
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
    } else if any_line(t, &WHISPER_LINE)? {
        Transcript { form: "whisper.cpp text", segments: timed_lines(t, &WHISPER_LINE)?, silent: vec![] }
    } else if any_line(t, &CUE)? {
        let form = if head.starts_with("WEBVTT") { "WebVTT" } else { "SRT" };
        Transcript { form, segments: cues(t)?, silent: vec![] }
    } else if any_line(t, &SHERPA_LINE)? {
        Transcript { form: "sherpa-onnx text", segments: timed_lines(t, &SHERPA_LINE)?, silent: vec![] }
    } else {
        Transcript { form: "plain", segments: plain(t)?, silent: vec![] }
    };
    if found.form != ONE_PER_TURN {
        found.segments.retain(|s| !s.text.is_empty());
    }
    if found.segments.is_empty() {
        return Err(QErr::failed(
            "no line with a time and a text: not SRT, VTT, whisper JSON, sherpa-onnx output or `[mm:ss] Name: text`, or the engine wrote nothing",
        ));
    }
    Ok(found)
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
