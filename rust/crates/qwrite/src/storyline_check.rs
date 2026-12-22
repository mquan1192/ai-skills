//! Port of plugins/q-write/skills/present/scripts/storyline_check.py @7a50ff071cb8 (RS-11).
//!
//! Check a storyline file of the present skill (format: references/storyline-file.md). Rules S01…S14 as in the
//! Python script. Reads the one file, writes nothing, no network.
//! Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::StaticRe;
use qlib::{num, obj, out, re_static, text};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_BULLETS: usize = 6;
const LABEL_OK_ROLES: &[&str] = &["title", "agenda", "divider", "appendix", "qa"];
const NO_NOTES_ROLES: &[&str] = &["title", "divider"];
/// `sorted(ROLES)`.
const ROLES: &[&str] = &["agenda", "appendix", "closing", "divider", "qa", "title"];
const LABELS_EN: &[&str] = &[
    "overview", "agenda", "background", "introduction", "summary", "conclusion", "conclusions", "results",
    "findings", "next steps", "q&a", "questions", "appendix", "market overview", "key points", "status",
    "thank you", "schedule", "issues", "risks", "outline", "contents", "discussion",
];
const LABELS_VI: &[&str] = &[
    "tổng quan", "giới thiệu", "bối cảnh", "nội dung", "kết quả", "kết luận", "tóm tắt", "chương trình", "phụ lục",
    "hỏi đáp", "cảm ơn", "xin cảm ơn", "các bước tiếp theo", "hiện trạng", "vấn đề", "các ý chính", "lịch",
    "lịch trình", "rủi ro", "mục lục", "thảo luận",
];
const LABELS_JA: &[&str] = &[
    "概要", "背景", "目次", "アジェンダ", "はじめに", "まとめ", "結果", "結論", "今後の予定", "課題", "現状",
    "質疑応答", "ご清聴ありがとうございました", "付録", "スケジュール", "リスク", "ポイント", "議題",
];

re_static!(
    METHOD_LABEL,
    r"^\s*(situation|complication|question|answer|scqa|governing thought|key line|tình huống|vấn đề phát sinh|câu hỏi|trả lời|状況|複雑化|疑問|答え)\s*[:：]",
    I
);
re_static!(SCQA_WORD, r"\bSCQA\b");
re_static!(PLACEHOLDER, r"\bTODO\b|\bTBD\b|\bXXX\b|\?\?\?|○○|\[\.\.\.\]|\[…\]|lorem ipsum", I);
re_static!(SLIDE, r"^##\s+(?:(\d+)[.)]\s*)?(.*?)\s*$");
re_static!(KEY, r"^(Lang|Minutes|Audience|Message|Role|Visual|Source|Notes)\s*:\s*(.*)$", I);
re_static!(DIGIT, r"\d");
re_static!(CHANGE, r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])");
re_static!(
    COMPARE,
    r"so với|vs\.?|versus|compared|than|from \S+ to|từ \S+ (?:lên|xuống)|比|前月|前週|前年|前回|tháng trước|tuần trước|năm trước|kỳ trước|last (?:month|week|year|quarter)|baseline",
    I
);
re_static!(JA_CHAR, r"[぀-ヿ一-鿿]");
re_static!(VI_CHAR, "[ăâđêôơưạ-ỹ]", I);
re_static!(JA_SKIP, r"[\s、。，．・「」『』（）()\[\]【】:：!！?？]");
re_static!(TRAIL, r"[\s.:：。!！?？]+$");
re_static!(BULLET, r"^[-*]\s+");
re_static!(SUB_BULLET, r"^\s+[-*]\s+");
re_static!(MINUTES, r"^\d+(\.\d+)?$");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &METHOD_LABEL, &SCQA_WORD, &PLACEHOLDER, &SLIDE, &KEY, &DIGIT, &CHANGE, &COMPARE, &JA_CHAR, &VI_CHAR,
        &JA_SKIP, &TRAIL, &BULLET, &SUB_BULLET, &MINUTES,
    ]
}

const SPEC: Spec = Spec::new(
    "storyline_check.py",
    &[
        Opt::value("lang").choices(&["auto", "vi", "en", "ja"]),
        Opt::value("minutes"),
        Opt::flag("no-notes"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

fn rate(lang: &str) -> usize {
    match lang {
        "ja" => 300,
        "vi" => 150,
        _ => 130,
    }
}

fn headline_max(lang: &str) -> usize {
    match lang {
        "ja" => 40,
        "vi" => 25,
        _ => 15,
    }
}

struct Slide {
    num: Option<i64>,
    headline: String,
    bullets: usize,
    body: Vec<String>,
    notes: Vec<String>,
    role: String,
    source: bool,
}

struct Item {
    level: &'static str,
    rule: &'static str,
    slide: i64,
    message: String,
}

struct Report {
    lang: String,
    slides: usize,
    estimate: f64,
    minutes: Option<f64>,
    items: Vec<Item>,
}

fn re(s: &StaticRe) -> Result<&qlib::re::Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// Python `%g` (precision 6).
fn fmt_g(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() { "nan".into() } else if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let sci = format!("{x:.5e}");
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s.to_owned() }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mant), exp.abs())
    } else {
        let prec = usize::try_from(5 - exp).unwrap_or(0);
        trim(&format!("{x:.prec$}"))
    }
}

fn detect_lang(t: &str) -> Result<&'static str, QErr> {
    if re(&JA_CHAR)?.findall(t).len() >= 10 {
        return Ok("ja");
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count().max(1);
    let vi = re(&VI_CHAR)?.findall(t).len();
    #[allow(clippy::cast_precision_loss)]
    let ratio = vi as f64 / letters as f64;
    Ok(if ratio >= 0.03 { "vi" } else { "en" })
}

/// Words (EN, VI syllables) or characters without spaces and punctuation (JA).
fn size(t: &str, lang: &str) -> Result<usize, QErr> {
    if lang == "ja" {
        return Ok(text::len(&re(&JA_SKIP)?.sub_fn(t, 0, |_| String::new())));
    }
    Ok(text::split_ws(t).len())
}

fn norm(t: &str) -> Result<String, QErr> {
    let t = text::strip(&text::nfc(t)).to_lowercase();
    Ok(re(&TRAIL)?.sub_fn(&t, 0, |_| String::new()))
}

fn parse(t: &str) -> Result<(BTreeMap<String, String>, Vec<Slide>), QErr> {
    let (slide_re, key_re, bullet_re, sub_re) = (re(&SLIDE)?, re(&KEY)?, re(&BULLET)?, re(&SUB_BULLET)?);
    let mut header = BTreeMap::new();
    let mut slides: Vec<Slide> = Vec::new();
    let mut notes_field = false;
    for raw in text::splitlines(t, false) {
        let line = text::rstrip(raw);
        if let Some(m) = slide_re.match_start(line)
            && !line.starts_with("###")
        {
            let num = m.group(1).and_then(text::py_int);
            slides.push(Slide {
                num,
                headline: m.group_str(2).to_owned(),
                bullets: 0,
                body: Vec::new(),
                notes: Vec::new(),
                role: String::new(),
                source: false,
            });
            notes_field = false;
            continue;
        }
        if let Some(k) = key_re.match_start(line) {
            let key = k.group_str(1).to_lowercase();
            let value = text::strip(k.group_str(2));
            let Some(cur) = slides.last_mut() else {
                header.insert(key, value.to_owned());
                continue;
            };
            notes_field = false;
            match key.as_str() {
                "notes" => {
                    notes_field = true;
                    if !value.is_empty() {
                        cur.notes.push(value.to_owned());
                    }
                }
                "role" => cur.role = value.to_lowercase(),
                "source" => cur.source = !value.is_empty(),
                _ => {}
            }
            continue;
        }
        let Some(cur) = slides.last_mut() else {
            continue;
        };
        let stripped = text::strip(line);
        if notes_field {
            if !stripped.is_empty() {
                cur.notes.push(stripped.to_owned());
            }
            continue;
        }
        if bullet_re.match_start(line).is_some() {
            cur.bullets += 1;
            cur.body.push(text::strip(text::slice(line, 2, None)).to_owned());
        } else if sub_re.match_start(line).is_some() {
            cur.body.push(text::strip(text::slice(stripped, 2, None)).to_owned());
        } else if !stripped.is_empty() {
            cur.body.push(stripped.to_owned());
        }
    }
    Ok((header, slides))
}

fn check(t: &str, lang: &str, minutes: Option<f64>, need_notes: bool) -> Result<Report, QErr> {
    let (header, slides) = parse(t)?;
    let hl = header.get("lang").map(|s| s.to_lowercase()).unwrap_or_default();
    let lang: String = if lang != "auto" {
        lang.to_owned()
    } else if matches!(hl.as_str(), "en" | "vi" | "ja") {
        hl
    } else {
        detect_lang(t)?.to_owned()
    };
    let lang = lang.as_str();
    let mut minutes = minutes;
    if minutes.is_none()
        && let Some(h) = header.get("minutes")
        && re(&MINUTES)?.match_start(h).is_some()
    {
        minutes = text::py_float(h);
    }
    let mut items = Vec::new();
    let mut add = |level, rule, slide, message: String| items.push(Item { level, rule, slide, message });
    if slides.is_empty() {
        add("FAIL", "S01", 0, "no slide found: each slide starts with '## <n>. <headline>'".to_owned());
    }
    let extra = match lang {
        "vi" => LABELS_VI,
        "ja" => LABELS_JA,
        _ => LABELS_EN,
    };
    let (digit, placeholder, method, scqa) = (re(&DIGIT)?, re(&PLACEHOLDER)?, re(&METHOD_LABEL)?, re(&SCQA_WORD)?);
    let (change, compare) = (re(&CHANGE)?, re(&COMPARE)?);
    let mut seen: BTreeMap<String, i64> = BTreeMap::new();
    let mut spoken = 0usize;
    for (idx0, s) in slides.iter().enumerate() {
        let idx = i64::try_from(idx0 + 1).unwrap_or(i64::MAX);
        let n = s.num.unwrap_or(idx);
        let head = s.headline.as_str();
        let role = s.role.as_str();
        if !role.is_empty() && !ROLES.contains(&role) {
            add("CHECK", "S13", n, format!("unknown Role '{role}' (use {})", ROLES.join(", ")));
        }
        if s.num != Some(idx) {
            let shown = s.num.map_or_else(|| "missing".to_owned(), |v| v.to_string());
            add("CHECK", "S10", n, format!("slide number {shown} at position {idx}: number slides 1, 2, 3 … in order"));
        }
        if head.is_empty() {
            add("FAIL", "S02", n, "no headline".to_owned());
        } else {
            let key = norm(head)?;
            let hsize = size(head, lang)?;
            let short = hsize <= (if lang == "ja" { 6 } else { 2 }) && !digit.is_match(head);
            let label = LABELS_EN.contains(&key.as_str()) || extra.contains(&key.as_str());
            if !LABEL_OK_ROLES.contains(&role) && (label || short) {
                add("CHECK", "S03", n, format!("headline '{head}' is a topic label: state the slide's conclusion"));
            }
            let limit = headline_max(lang);
            if hsize > limit {
                add(
                    "CHECK",
                    "S04",
                    n,
                    format!(
                        "headline has {hsize} {} (limit {limit}): two claims or context that belongs in the notes",
                        if lang == "ja" { "characters" } else { "words" }
                    ),
                );
            }
            if let Some(first) = seen.get(&key) {
                add("CHECK", "S11", n, format!("same headline as slide {first}"));
            }
            seen.entry(key).or_insert(n);
        }
        if need_notes && !NO_NOTES_ROLES.contains(&role) && s.notes.is_empty() {
            add("FAIL", "S05", n, "no speaker notes (Notes:)".to_owned());
        }
        if s.bullets > MAX_BULLETS {
            add(
                "CHECK",
                "S06",
                n,
                format!("{} bullets (at most {MAX_BULLETS}): move detail to the notes or split the slide", s.bullets),
            );
        }
        let shown: Vec<&str> = std::iter::once(head).chain(s.body.iter().map(String::as_str)).collect();
        for part in shown.iter().copied().chain(s.notes.iter().map(String::as_str)) {
            if let Some(m) = placeholder.search(part) {
                add("FAIL", "S07", n, format!("placeholder left: '{}'", m.as_str()));
                break;
            }
        }
        for part in &shown {
            if method.match_start(part).is_some() || scqa.is_match(part) {
                add("CHECK", "S09", n, format!("method label on the slide: '{}'", text::slice(part, 0, Some(40))));
                break;
            }
        }
        if !s.source && shown.iter().any(|p| digit.is_match(p)) && !LABEL_OK_ROLES.contains(&role) {
            add("CHECK", "S12", n, "the slide has a number but no Source: line".to_owned());
        }
        for part in &shown {
            if let Some(hit) = change.search(part)
                && !compare.is_match(part)
            {
                add(
                    "CHECK",
                    "S14",
                    n,
                    format!(
                        "change '{}' without a comparison point: say what it is compared with",
                        text::strip(hit.as_str())
                    ),
                );
                break;
            }
        }
        for p in &s.notes {
            spoken += size(p, lang)?;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let est = spoken as f64 / rate(lang) as f64;
    if let Some(m) = minutes
        && m != 0.0
        && est > m
    {
        add(
            "CHECK",
            "S08",
            0,
            format!(
                "notes take about {est:.1} min at {} {}/min; the slot is {} min",
                rate(lang),
                if lang == "ja" { "characters" } else { "words" },
                fmt_g(m)
            ),
        );
    }
    Ok(Report { lang: lang.to_owned(), slides: slides.len(), estimate: est, minutes, items })
}

fn read(path: &str) -> Result<String, QErr> {
    let b = qlib::fs::read_bytes(Path::new(path))?;
    let s = qlib::fs::decode(b)?;
    let s = s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s);
    Ok(qlib::fs::universal_newlines(&s))
}

/// `q write storyline-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let lang = a.value("lang").unwrap_or("auto");
    let minutes = match a.value("minutes") {
        None => None,
        Some(v) => match text::py_float(v) {
            Some(x) => Some(x),
            None => {
                return Err(QErr::usage(format!(
                    "storyline_check.py: argument --minutes: invalid float value: '{v}'"
                )));
            }
        },
    };
    let file = a.pos("file").unwrap_or("");
    let t = match read(file) {
        Ok(t) => t,
        Err(e) => {
            out::err_line(&format!("storyline_check: cannot read {file}: {}", e.msg));
            return Ok(2);
        }
    };
    let r = check(&t, lang, minutes, !a.flag("no-notes"))?;
    let fails = r.items.iter().filter(|i| i.level == "FAIL").count();
    let checks = r.items.iter().filter(|i| i.level == "CHECK").count();
    if a.flag("json") {
        let list: Vec<Value> = r
            .items
            .iter()
            .map(|i| obj! {"level" => i.level, "rule" => i.rule, "slide" => i.slide, "message" => i.message.as_str()})
            .collect();
        let v = obj! {
            "lang" => r.lang.as_str(),
            "slides" => r.slides,
            "minutes_estimate" => num::round_n(r.estimate, 1),
            "minutes" => r.minutes.map_or(Value::Null, Value::from),
            "fail" => fails,
            "check" => checks,
            "items" => Value::Array(list)
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        let slot = match r.minutes {
            Some(m) if m != 0.0 => format!(", slot {} min", fmt_g(m)),
            _ => String::new(),
        };
        out::line(&format!(
            "storyline_check: {} slide(s), {fails} FAIL, {checks} CHECK, notes about {:.1} min (lang {}){slot}",
            r.slides,
            num::round_n(r.estimate, 1),
            r.lang
        ));
        for i in &r.items {
            let at = if i.slide == 0 { "file".to_owned() } else { format!("slide {}", i.slide) };
            out::line(&format!("{} {} {at}: {}", i.level, i.rule, i.message));
        }
    }
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
    }

    #[test]
    fn label_headline_and_missing_notes() {
        let r = check("Lang: en\n\n## 1. Overview\n- a point\n", "auto", None, true).unwrap();
        let rules: Vec<&str> = r.items.iter().map(|x| x.rule).collect();
        assert_eq!(rules, vec!["S03", "S05"]);
        assert_eq!(fmt_g(5.0), "5");
        assert_eq!(fmt_g(2.5), "2.5");
    }
}
