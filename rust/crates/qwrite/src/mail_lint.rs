//! Port of plugins/q-write/skills/mail/scripts/mail_lint.py.
//!
//! Check a business mail or chat message before it is sent. Read only; nothing is sent or written.
//! Rules M01…M12 as in the Python script; M03 also reads every `<…>` of a template, JAK001 is the keigo
//! list of module `ja`, M13 (module `weekday`) the weekday beside a date. Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.

use crate::ja;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::StaticRe;
use qlib::{obj, out, re_static, text, time};

mod weekday;

re_static!(FENCE, r"^\s{0,3}(```+|~~~+)");
re_static!(SUBJECT, r"^\s*(subject|tiêu đề|件名)\s*[:：]\s*(.*)$", I);
re_static!(
    PLACEHOLDER,
    r"\[(?:name|tên[^\]]*|名前|氏名|会社名|date|ngày)\]|<(?:name|tên)>|\{\{[^}]*\}\}|\bXXX+\b|\bTODO\b|〇〇|○○",
    I
);
// `<氏名>`, `<nội dung>`, `<Purpose and ask: one or two sentences>`. Not `a <b`, `List<T>` or `<3`.
re_static!(ANGLE, r"(?<![0-9A-Za-z_<])<([^\s\d<>=!?/\-](?:[^<>\n]{0,80}[^\s<>])?)>");
re_static!(
    NOT_BLANK,
    concat!(
        r"@|:(?!\s|$)|^\S*[/\\]\S*$",
        r"|^(?:a|b|i|u|s|p|em|strong|br|hr|div|span|ul|ol|li|dl|dt|dd|table|thead|tbody|tfoot|tr|td|th|h[1-6]|img",
        r"|code|pre|blockquote|font|small|big|sub|sup|center|html|head|body|style|script|meta|kbd|del|ins|mark)",
        r"(?:\s+[\w:-]+\s*=.*)?\s*/?$",
        r"|^(?:enter|return|esc|tab|space|del|delete|backspace|shift|ctrl|alt|cmd|win|f\d{1,2})(?:\s?\+.*)?$"
    ),
    I
);
re_static!(INLINE_CODE, r"`[^`]*`");
re_static!(GREET_JA, r"様|さん|各位|殿|お世話になって|お疲れ様");
re_static!(GREET_VI, r"^(kính gửi|chào|thân gửi|gửi|dear|hi)\b|\b(anh|chị|em|quý)\b", I);
re_static!(GREET_EN, r"^(hi|hello|dear|good (morning|afternoon|evening)|hey)\b", I);
re_static!(CLOSE_JA, r"よろしくお願い|宜しくお願い|以上(です|となります)?。?$|ご確認(の程|を)?お願い");
re_static!(CLOSE_VI, r"trân trọng|kính thư|cảm ơn|cám ơn|thân mến|thân ái|xin cảm ơn", I);
re_static!(CLOSE_EN, r"\b(regards|thanks|thank you|best|sincerely|cheers)\b", I);
re_static!(ATTACH, r"添付|đính kèm|\battach(ed|ment|ments)?\b", I);
re_static!(EXCLAIM, r"[!！]");
re_static!(CHANGE, r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])");
re_static!(
    COMPARE,
    r"so với|vs\.?|versus|compared|than|比|前月|前週|前年|前回|từ \S+ lên|từ \S+ xuống|from \S+ to",
    I
);
re_static!(DESU, r"(です|ます|でした|ました|ません|ください)[。.!！?？]?\s*$");
re_static!(DEARU, r"(である|だ|であった|だった|ない|した)[。.]\s*$");
re_static!(CEREMONY, r"何卒|申し上げ|させていただ");
re_static!(DATE, r"(?<![\d/.\-])(\d{1,2})/(\d{1,2})(?![\d/])");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut all: Vec<&'static StaticRe> = vec![
        &FENCE, &SUBJECT, &PLACEHOLDER, &ANGLE, &NOT_BLANK, &INLINE_CODE, &GREET_JA, &GREET_VI, &GREET_EN, &CLOSE_JA, &CLOSE_VI, &CLOSE_EN, &ATTACH,
        &EXCLAIM, &CHANGE, &COMPARE, &DESU, &DEARU, &CEREMONY, &DATE,
    ];
    all.extend(weekday::statics());
    all
}

const SPEC: Spec = Spec::new(
    "q write mail-lint",
    &[
        Opt::value("lang").choices(&["vi", "ja", "en"]),
        Opt::value("kind").choices(&["mail", "chat"]),
        Opt::value("now").help("the day the mail is written, for dates without a year (default: today)"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

struct Finding {
    level: &'static str,
    rule: &'static str,
    line: usize,
    message: String,
}

fn re(s: &StaticRe) -> Result<&qlib::re::Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

fn search(s: &StaticRe, t: &str) -> Result<bool, QErr> {
    Ok(re(s)?.search(t).is_some())
}

fn read(path: &str) -> Result<String, QErr> {
    let s = crate::source::read_named(path)?;
    Ok(text::nfc(&s).replace("\r\n", "\n").replace('\r', "\n"))
}

fn lines_of(t: &str) -> Result<Vec<(usize, &str)>, QErr> {
    let fence_re = re(&FENCE)?;
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    for (i, line) in t.split('\n').enumerate() {
        if let Some(m) = fence_re.match_start(line) {
            let c = m.group_str(1).chars().next();
            fence = if fence == c { None } else { fence.or(c) };
            continue;
        }
        if fence.is_none() {
            out.push((i + 1, line));
        }
    }
    Ok(out)
}

/// `re.split(r"(?<=[。！？])", line)`: pieces that end after each of those marks.
fn ja_parts(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (b, c) in line.char_indices() {
        if matches!(c, '。' | '！' | '？') {
            let end = b + c.len_utf8();
            parts.push(line.get(start..end).unwrap_or(""));
            start = end;
        }
    }
    parts.push(line.get(start..).unwrap_or(""));
    parts
}

/// The template blanks still in a line, from left to right.
fn blanks(line: &str) -> Result<Vec<String>, QErr> {
    let known = re(&PLACEHOLDER)?.find_iter(line);
    let mut out: Vec<(usize, String)> = known.iter().map(|m| (m.start(), m.as_str().to_owned())).collect();
    // `git push <branch>` in inline code explains a command; blank it without moving the rest
    let plain = re(&INLINE_CODE)?.sub_fn(line, 0, |m| " ".repeat(m.as_str().len()));
    for m in re(&ANGLE)?.find_iter(&plain) {
        let seen = known.iter().any(|k| k.start() < m.end() && m.start() < k.end());
        if !seen && !re(&NOT_BLANK)?.is_match(m.group_str(1)) {
            out.push((m.start(), m.as_str().to_owned()));
        }
    }
    out.sort_by_key(|x| x.0);
    Ok(out.into_iter().map(|x| x.1).collect())
}

/// A line of a signature: a name, a department, a phone number, an address. Not a sentence, not a list item.
fn of_signature(line: &str) -> bool {
    let line = text::strip(line);
    let sentence = line.ends_with(['。', '！', '？', '!', '?']) || line.ends_with('.') && line.split_whitespace().count() > 5;
    text::len(line) <= 60 && !sentence && !line.starts_with(['・', '•', '*']) && !line.starts_with("- ")
}

/// The most lines a signature has here.
const SIGNATURE: usize = 12;

/// `today` = year and month.
fn check(t: &str, lang: &str, kind: &str, today: (i64, i64)) -> Result<Vec<Finding>, QErr> {
    let mut found = Vec::new();
    let mut add = |level, rule, line, message: String| found.push(Finding { level, rule, line, message });
    let (greeting, closing, subject_max) = match lang {
        "ja" => (&GREET_JA, &CLOSE_JA, 40),
        "vi" => (&GREET_VI, &CLOSE_VI, 80),
        _ => (&GREET_EN, &CLOSE_EN, 70),
    };
    let lines = lines_of(t)?;
    let filled: Vec<(usize, &str)> = lines.into_iter().filter(|(_, l)| !text::strip(l).is_empty()).collect();
    let subject_re = re(&SUBJECT)?;
    let subject = filled
        .iter()
        .take(3)
        .find_map(|(no, l)| subject_re.match_start(l).map(|m| (*no, m.group_str(2))));
    let body: Vec<(usize, &str)> =
        filled.iter().filter(|(no, _)| subject.is_none_or(|s| s.0 != *no)).copied().collect();
    if kind == "mail" {
        match subject {
            None => add("FAIL", "M01", 0, "no subject line (Subject: / Tiêu đề: / 件名:)".to_owned()),
            Some((no, s)) => {
                let n = text::len(text::strip(s));
                if n > subject_max {
                    add(
                        "CHECK",
                        "M02",
                        no,
                        format!("subject is {n} characters (limit {subject_max}): name the topic and the ask"),
                    );
                }
            }
        }
        let mut greeted = false;
        for (_, l) in body.iter().take(3) {
            if search(greeting, text::strip(l))? {
                greeted = true;
                break;
            }
        }
        if !greeted {
            let no = body.first().map_or(0, |b| b.0);
            add("CHECK", "M04", no, "no greeting or addressee in the first lines".to_owned());
        }
        // from the end: the last four lines, then on through the signature
        let mut closed = false;
        let mut signature = true;
        let own = body.iter().rev().filter(|(_, l)| !text::strip(l).starts_with('>'));
        for (i, (_, l)) in own.take(SIGNATURE + 1).enumerate() {
            if i >= 4 && !signature {
                break;
            }
            if search(closing, text::strip(l))? {
                closed = true;
                break;
            }
            signature = signature && of_signature(l);
        }
        if !closed {
            let no = body.last().map_or(0, |b| b.0);
            add("CHECK", "M05", no, "no closing line".to_owned());
        }
    }
    let (mut desu, mut dearu, mut ceremony) = (0usize, 0usize, 0usize);
    for (no, line) in &filled {
        let no = *no;
        for left in blanks(line)? {
            add("FAIL", "M03", no, format!("placeholder left: {left}"));
        }
        if search(&ATTACH, line)? {
            add("CHECK", "M06", no, "an attachment is mentioned: is the file attached?".to_owned());
        }
        if search(&EXCLAIM, line)? {
            add("CHECK", "M07", no, "exclamation mark: state it plainly".to_owned());
        }
        if let Some(m) = re(&CHANGE)?.find_iter(line).into_iter().next()
            && !search(&COMPARE, line)?
        {
            add("CHECK", "M08", no, format!("change {}: say what it is compared with", text::strip(m.as_str())));
        }
        for m in re(&DATE)?.find_iter(line) {
            let a = text::py_int(m.group_str(1)).unwrap_or(0);
            let b = text::py_int(m.group_str(2)).unwrap_or(0);
            if (1..=12).contains(&a) && (1..=12).contains(&b) && a != b {
                add(
                    "CHECK",
                    "M12",
                    no,
                    format!("date {} can be read two ways: write the month in words or add the year", m.as_str()),
                );
            }
        }
        if !text::strip(line).starts_with('>') {
            for message in weekday::wrong(line, lang, today)? {
                add("CHECK", "M13", no, message);
            }
        }
        if lang == "ja" {
            for part in ja_parts(line) {
                if search(&DESU, part)? {
                    desu += 1;
                } else if search(&DEARU, part)? {
                    dearu += 1;
                }
            }
            ceremony += re(&CEREMONY)?.find_iter(line).len();
            // a line quoted from the received mail is not ours to correct
            if !text::strip(line).starts_with('>') {
                for (words, why) in ja::keigo(line)? {
                    add("CHECK", "JAK001", no, format!("{words}: {why}"));
                }
            }
        }
    }
    if lang == "ja" && desu >= 2 && dearu >= 2 {
        add("CHECK", "M09", 0, format!("です・ます ({desu}) and である ({dearu}) mixed: use one"));
    }
    if lang == "ja" && kind == "chat" && ceremony >= 2 {
        add(
            "CHECK",
            "M10",
            0,
            format!("chat with {ceremony} ceremonial phrases (何卒, 申し上げ, させていただ): plain です・ます is enough"),
        );
    }
    if kind == "chat" {
        let size: usize = filled.iter().map(|(_, l)| text::len(l)).sum();
        if filled.len() > 15 || size > 600 {
            add(
                "CHECK",
                "M11",
                0,
                format!("chat of {} lines, {size} characters: a mail or a file may fit better", filled.len()),
            );
        }
    }
    Ok(found)
}

/// `q write mail-lint …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let Some(lang) = a.value("lang") else {
        return Err(QErr::usage("q write mail-lint: the following arguments are required: --lang"));
    };
    let kind = a.value("kind").unwrap_or("mail");
    let file = a.pos("file").unwrap_or("");
    let day = time::Clock::from_arg(a.value("now"))?.today_iso();
    let part = |from, to| text::slice(&day, from, Some(to)).parse().unwrap_or(0);
    let today = (part(0, 4), part(5, 7));
    let found = match read(file).and_then(|t| check(&t, lang, kind, today)) {
        Ok(f) => f,
        Err(e) => {
            out::err_line(&format!("mail_lint: cannot read: {}", e.msg));
            return Ok(2);
        }
    };
    let fails = found.iter().filter(|f| f.level == "FAIL").count();
    let checks = found.len() - fails;
    if a.flag("json") {
        let list: Vec<Value> = found
            .iter()
            .map(|f| obj! {"level" => f.level, "rule" => f.rule, "line" => f.line, "message" => f.message.as_str()})
            .collect();
        let v = obj! {"fail" => fails, "check" => checks, "findings" => Value::Array(list)};
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(1)));
    } else {
        out::line(&format!(
            "mail_lint: {}, {fails} FAIL, {checks} CHECK",
            if fails > 0 { "FAIL" } else { "OK" }
        ));
        for f in &found {
            let at = if f.line > 0 { format!(" line {}", f.line) } else { String::new() };
            out::line(&format!("{} {}{at}: {}", f.level, f.rule, f.message));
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
    fn placeholder_is_fail_and_subject_missing() {
        let f = check("Kính gửi anh,\n[Tên] xem giúp.\nTrân trọng\n", "vi", "mail", (2026, 12)).unwrap();
        let rules: Vec<&str> = f.iter().map(|x| x.rule).collect();
        assert_eq!(rules, vec!["M01", "M03"]);
    }
}
