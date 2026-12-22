//! Port of plugins/q-video/skills/script/scripts/q video storyboard-check @a75a22bf85ff (RS-15).
//!
//! Read-only check of a video storyboard written in Markdown. Findings `FAIL|CHECK S<nn> line <n>: <message>`.
//! Exit 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input.

use super::{Emit, Finding, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{out, re_static, text};

/// `(key, aliases)`: the field names of the storyboard in four languages.
const FIELDS: &[(&str, &[&str])] = &[
    ("target", &["target length", "target", "thời lượng mục tiêu", "目標尺"]),
    ("language", &["language", "lang", "ngôn ngữ", "言語"]),
    ("duration", &["duration", "length", "thời lượng", "尺", "長さ"]),
    ("narration", &["narration", "voice-over", "voiceover", "lời dẫn", "lời thoại", "ナレーション"]),
    ("onscreen", &["on-screen text", "on-screen", "on screen", "chữ trên màn hình", "テロップ", "画面テキスト"]),
    ("visual", &["visual", "hình ảnh", "映像"]),
];
const NO_NARRATION: &[&str] = &["no narration", "none", "không lời", "không có lời dẫn", "なし", "無し", "-", "n/a"];
const TOLERANCE_FAIL: f64 = 0.10;
const TOLERANCE_CHECK: f64 = 0.05;

re_static!(SCENE_RX, r"^#{1,6}\s*(?:scene|cảnh|canh|シーン)\s*(\d+)", I); // no `\b`: 「シーン1導入」 has no word end
re_static!(TIME_COLON, r"^(\d+):(\d{1,2})(?::(\d{1,2}))?(\.\d+)?$");
re_static!(TIME_SECS, r"^(\d+(?:\.\d+)?)\s*(?:s|sec|secs|seconds?|giây|秒)?$");
re_static!(FIELD_LEAD, r"^[\s>*\-]+");
re_static!(FIELD_RX, r"^\**([^:：*]{1,40}?)\**\s*[:：]\**\s*(.*)$");
re_static!(EN_WORD, r"[^\W_]+(?:['’-][^\W_]+)*");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&SCENE_RX, &TIME_COLON, &TIME_SECS, &FIELD_LEAD, &FIELD_RX, &EN_WORD]
}

const SPEC: Spec = Spec::new(
    "q video storyboard-check",
    &[Opt::value("lang").choices(&["en", "ja", "vi"]), Opt::value("target"), Opt::flag("json"), Opt::value("out"), Opt::flag("force").help("overwrite an existing --out file"), Opt::value("limit").int()],
    &[Pos::one("file")],
);

/// Estimated speaking speed: English words, Vietnamese syllables, Japanese characters per minute.
fn speed(lang: &str) -> f64 {
    match lang {
        "ja" => 300.0,
        "vi" => 160.0,
        _ => 150.0,
    }
}

fn unit(lang: &str) -> &'static str {
    match lang {
        "ja" => "characters",
        "vi" => "syllables",
        _ => "words",
    }
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

fn alias(key: &str) -> Option<&'static str> {
    FIELDS.iter().find(|(_, names)| names.contains(&key)).map(|(k, _)| *k)
}

/// Seconds from `8`, `8s`, `8.5 s`, `0:08`, `1:05`, `8 giây`, `8秒`; `None` when not a time.
fn parse_time(s: &str) -> Result<Option<f64>, QErr> {
    let t = text::strip(s).to_lowercase();
    if let Some(m) = re(&TIME_COLON)?.search(&t) {
        let a = text::py_int(m.group_str(1)).unwrap_or(0);
        let b = text::py_int(m.group_str(2)).unwrap_or(0);
        let secs = match m.group(3) {
            Some(c) => a * 3600 + b * 60 + text::py_int(c).unwrap_or(0),
            None => a * 60 + b,
        };
        return Ok(Some(secs as f64 + text::py_float(m.group_str(4)).unwrap_or(0.0)));
    }
    Ok(re(&TIME_SECS)?.search(&t).and_then(|m| text::py_float(m.group_str(1))))
}

/// `(field, value)` when the line is `Key: value` with a known key.
fn split_field(line: &str) -> Result<Option<(&'static str, String)>, QErr> {
    let lead = re(&FIELD_LEAD)?.search(line).map_or(0, |m| m.end());
    let body = line.get(lead..).unwrap_or(line);
    let Some(m) = re(&FIELD_RX)?.match_start(body) else {
        return Ok(None);
    };
    let key = text::strip(m.group_str(1)).to_lowercase();
    Ok(alias(&key).map(|f| (f, text::strip(m.group_str(2)).to_owned())))
}

#[derive(Default)]
struct Scene {
    no: i64,
    line: usize,
    duration: Option<f64>,
    duration_text: Option<String>,
    narration: Option<String>,
    narration_line: usize,
    onscreen: Option<String>,
}

#[derive(Default)]
struct Head {
    target: Option<f64>,
    /// The text after `Target:` when it is not a time.
    bad_target: Option<String>,
    language: Option<String>,
    target_line: usize,
}

fn parse(src: &str) -> Result<(Head, Vec<Scene>), QErr> {
    let mut head = Head::default();
    let mut scenes: Vec<Scene> = Vec::new();
    let mut last: Option<&'static str> = None;
    for (k, raw) in text::splitlines(src, false).into_iter().enumerate() {
        let n = k + 1;
        if let Some(m) = re(&SCENE_RX)?.match_start(text::strip(raw)) {
            scenes.push(Scene { no: text::py_int(m.group_str(1)).unwrap_or(0), line: n, ..Scene::default() });
            last = None;
            continue;
        }
        let Some((field, value)) = split_field(raw)? else {
            if !text::strip(raw).is_empty() && !text::lstrip(raw).starts_with('#') {
                if let (Some(l), Some(cur)) = (last, scenes.last_mut()) {
                    let slot = if l == "narration" { &mut cur.narration } else { &mut cur.onscreen };
                    let joined = format!("{} {}", slot.as_deref().unwrap_or(""), text::strip(raw));
                    *slot = Some(text::strip(&joined).to_owned());
                }
            } else if text::strip(raw).is_empty() {
                last = None;
            }
            continue;
        };
        let Some(cur) = scenes.last_mut() else {
            if field == "target" {
                head.target = parse_time(&value)?;
                head.bad_target = if head.target.is_none() { Some(value) } else { None };
                head.target_line = n;
            } else if field == "language" {
                head.language = Some(text::slice(&value.to_lowercase(), 0, Some(2)).to_owned());
            }
            continue;
        };
        last = if field == "narration" || field == "onscreen" { Some(field) } else { None };
        match field {
            "duration" => {
                cur.duration = parse_time(&value)?;
                cur.duration_text = Some(value);
            }
            "narration" => {
                cur.narration = Some(value);
                cur.narration_line = n;
            }
            "onscreen" => cur.onscreen = Some(value),
            _ => {}
        }
    }
    Ok((head, scenes))
}

/// Estimated speaking time in seconds (an estimate, not a measurement).
fn narration_seconds(s: &str, lang: &str) -> Result<f64, QErr> {
    let units = match lang {
        "ja" => s.chars().filter(|c| !text::is_space(*c)).count(),
        "vi" => text::split_ws(s).len(),
        _ => re(&EN_WORD)?.find_iter(s).len(),
    };
    Ok(units as f64 * 60.0 / speed(lang))
}

fn check(head: &Head, scenes: &[Scene], lang: &str, target: Option<f64>) -> Result<Vec<Finding>, QErr> {
    let mut out: Vec<Finding> = Vec::new();
    if let Some(bad) = head.bad_target.as_deref().filter(|_| target.is_none()) {
        out.push(Finding::new(
            "FAIL",
            "S02",
            head.target_line,
            format!(
                "unreadable target {}, the total length was not checked; write 'Target: 60s' or '1:00'",
                text::repr(bad)
            ),
        ));
    }
    if scenes.is_empty() {
        out.push(Finding::new("FAIL", "S04", 1, "no scene found; start each scene with a heading such as '## Scene 1'".to_owned()));
        return Ok(out);
    }
    for (i, sc) in scenes.iter().enumerate() {
        let expected = i + 1;
        if usize::try_from(sc.no).ok() != Some(expected) {
            out.push(Finding::new(
                "FAIL",
                "S01",
                sc.line,
                format!("scene number is {}, expected {expected}; number the scenes 1, 2, 3 ... without gaps", sc.no),
            ));
        }
        match sc.duration {
            None => {
                let what = match sc.duration_text.as_deref().filter(|t| !t.is_empty()) {
                    Some(t) => format!("unreadable duration {}", text::repr(t)),
                    None => "no Duration line".to_owned(),
                };
                out.push(Finding::new(
                    "FAIL",
                    "S02",
                    sc.line,
                    format!("scene {}: {what}; write 'Duration: 8s' or '0:08'", sc.no),
                ));
            }
            Some(d) if d <= 0.0 => out.push(Finding::new(
                "FAIL",
                "S02",
                sc.line,
                format!("scene {}: duration must be more than 0", sc.no),
            )),
            Some(_) => {}
        }
        match sc.narration.as_deref().filter(|n| !text::strip(n).is_empty()) {
            None => out.push(Finding::new(
                "FAIL",
                "S03",
                sc.line,
                format!("scene {}: no Narration line; write the text or 'Narration: no narration'", sc.no),
            )),
            Some(narr) => {
                let dur = sc.duration.unwrap_or(0.0);
                let low = text::strip(narr).to_lowercase();
                if dur != 0.0 && !NO_NARRATION.contains(&low.trim_end_matches('.')) {
                    let need = narration_seconds(narr, lang)?;
                    if need > dur * 1.10 {
                        out.push(Finding::new(
                            "CHECK",
                            "S06",
                            sc.narration_line,
                            format!(
                                "scene {}: the narration needs about {need:.1} s at {} {}/min (estimate), the scene lasts {dur:.1} s",
                                sc.no,
                                speed(lang),
                                unit(lang)
                            ),
                        ));
                    }
                }
            }
        }
    }
    let total: f64 = scenes.iter().filter_map(|s| s.duration).filter(|d| *d != 0.0).fold(0.0, |a, b| a + b);
    if let Some(t) = target.filter(|t| *t != 0.0) {
        let gap = (total - t).abs() / t;
        let at = if head.target_line == 0 { 1 } else { head.target_line };
        if gap > TOLERANCE_FAIL {
            out.push(Finding::new(
                "FAIL",
                "S05",
                at,
                format!("total {total:.1} s differs from the target {t:.1} s by {:.0} %; change a scene or the target", gap * 100.0),
            ));
        } else if gap > TOLERANCE_CHECK {
            out.push(Finding::new(
                "CHECK",
                "S05",
                at,
                format!("total {total:.1} s is {:.0} % away from the target {t:.1} s", gap * 100.0),
            ));
        }
    }
    Ok(out)
}

/// `q video storyboard-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let limit = a.int("limit").unwrap_or(30);
    let target_arg = match a.value("target") {
        None => None,
        Some(v) => match text::py_float(v) {
            Some(x) => Some(x),
            None => {
                return Err(QErr::usage(format!("q video storyboard-check: argument --target: invalid float value: '{v}'")));
            }
        },
    };
    let src = match read_utf8_sig(file) {
        Ok(s) => s,
        Err(name) => {
            out::line(&format!("storyboard_check: cannot read {file} ({name}); give an existing UTF-8 text file"));
            return Ok(2);
        }
    };
    let (head, scenes) = parse(&src)?;
    let lang = a
        .value("lang")
        .map(str::to_owned)
        .or_else(|| head.language.clone().filter(|l| matches!(l.as_str(), "en" | "ja" | "vi")))
        .unwrap_or_else(|| "en".to_owned());
    let target = target_arg.filter(|t| *t != 0.0).or(head.target);
    let total: f64 = scenes.iter().filter_map(|s| s.duration).filter(|d| *d != 0.0).fold(0.0, |a, b| a + b);
    let summary = format!(
        "{} scene(s), {total:.1} s total{}, language {lang}",
        scenes.len(),
        target.filter(|t| *t != 0.0).map_or_else(String::new, |t| format!(", target {t:.1} s"))
    );
    let findings = check(&head, &scenes, &lang, target)?;
    let e = Emit {
        tool: "storyboard_check",
        summary,
        with_check: true,
        out_file: a.value("out").filter(|s| !s.is_empty()),
        force: a.flag("force"),
        json: a.flag("json"),
        limit,
        full_list: format!("q video storyboard-check {file} --out report.txt"),
    };
    Ok(super::emit(&e, findings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("8s").unwrap(), Some(8.0));
        assert_eq!(parse_time("0:08").unwrap(), Some(8.0));
        assert_eq!(parse_time("1:05:03").unwrap(), Some(3903.0));
        assert_eq!(parse_time("8.5 giây").unwrap(), Some(8.5));
        assert_eq!(parse_time("0:08.5").unwrap(), Some(8.5));
        assert_eq!(parse_time("1:00:01.25").unwrap(), Some(3601.25));
        assert_eq!(parse_time("soon").unwrap(), None);
    }

    #[test]
    fn unreadable_target_fails() {
        let src = "Language: vi\nTarget: 1 phút\n\n## Cảnh 1\nDuration: 8s\nNarration: Xin chào các bạn\n";
        let (head, scenes) = parse(src).unwrap();
        let codes = |target| {
            check(&head, &scenes, "vi", target)
                .unwrap()
                .iter()
                .map(|x| format!("{}@{}", x.code, x.line))
                .collect::<Vec<_>>()
        };
        assert_eq!(codes(head.target), vec!["S02@2"]);
        assert_eq!(codes(Some(8.0)), Vec::<String>::new(), "--target replaces the line");
    }

    #[test]
    fn japanese_heading_without_a_space() {
        let (_, scenes) = parse("## シーン1導入\n尺: 8秒\n## シーン12：まとめ\n尺: 8秒\n").unwrap();
        assert_eq!(scenes.iter().map(|s| s.no).collect::<Vec<_>>(), vec![1, 12]);
    }

    #[test]
    fn scene_without_narration_fails() {
        let src = "Language: en\nTarget: 10s\n\n## Scene 1\nDuration: 8s\nVisual: x\n\n## Scene 3\nDuration: 2s\nNarration: Hello there\n";
        let (head, scenes) = parse(src).unwrap();
        let f = check(&head, &scenes, "en", head.target).unwrap();
        let codes: Vec<&str> = f.iter().map(|x| x.code).collect();
        assert_eq!(codes, vec!["S03", "S01"]);
    }
}
