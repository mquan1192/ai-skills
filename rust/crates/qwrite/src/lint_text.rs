//! Port of plugins/q-write/skills/edit/scripts/lint_text.py @4b1ae3b7d1ca (RS-11).
//!
//! Machine checks for style slips that are hard to see by eye (writing-style skill). Hints only; the writer
//! decides. Writes nothing, except `--fix-nfc` (the file) and `--full FILE` (a new JSON report).
//! Rules NFC001, TONE001, PRON001, DASH001, AIW001, BOLD001, LEN001, STEP001…STEP004 as in the Python script;
//! for Japanese also JAW001, JAW002, JAK001 and JAS001 (WR-12, module `ja`).
//! Exit code: 0 = no error; 1 = an error (or a warning with --strict); 2 = usage error.

use crate::ja;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, re_static, text};
use std::collections::BTreeSet;
use std::path::Path;

const AI_EN: &[&str] = &[
    r"\bdelve[sd]?\b", r"\bdelving\b", r"\btapestry\b", r"\btestament to\b", r"\bpivotal\b",
    r"\bseamless(?:ly)?\b", r"\bshowcas(?:e|es|ed|ing)\b", r"\bunderscor(?:e|es|ed|ing)\b",
    r"\bit'?s not (?:just|only|merely)\b", r"\bnot just\b[^.]{0,80}\bbut\b", r"\blet'?s dive in\b",
    r"\bhere'?s the thing\b", r"\bi hope this helps\b", r"\bgreat question\b", r"\bin today'?s fast-paced\b",
    r"\bplays? a (?:key|crucial|pivotal|vital) role\b", r"\bevolving landscape\b", r"\bserves as a\b",
];
const AI_VI: &[&str] = &[
    r"không chỉ\b[^.]{0,80}\bmà còn\b", r"không phải(?: là)?\b[^.]{0,80}\bmà là\b",
    r"đóng vai trò (?:là|như|quan trọng|then chốt)", r"bước ngoặt", r"nâng tầm", r"hành trình\b",
    r"có thể thấy rằng", r"điều đáng lưu ý là", r"hãy cùng (?:tìm hiểu|khám phá)",
    r"hy vọng (?:thông tin|bài viết) này", r"câu hỏi (?:rất )?hay(?=\s*[!.,]|\s*$)", r"trong thời đại (?:số|công nghệ)",
    r"mở ra (?:một )?kỷ nguyên",
];
const AI_JA: &[&str] = &[
    r"(?:これ|それ|問題|本質|鍵)は[^。]{0,30}ではなく", r"本質的に", r"重要な役割を果たし", r"お役に立てれば幸いです",
    r"見ていきましょう", r"結論から言うと", r"一見[^。]{0,40}実は", r"示唆している",
];

re_static!(
    TONE_OLD,
    r"(?<![0-9A-Za-zÀ-ỹ])[^\W\d_]*?(?:[òóỏõọ][ae]|[ùúủũụ]y)(?![0-9A-Za-zÀ-ỹ])",
    I
);
re_static!(
    TONE_NEW,
    r"(?<![0-9A-Za-zÀ-ỹ])[^\W\d_]*?(?:o[àáảãạèéẻẽẹ]|(?<!q)u[ỳýỷỹỵ])(?![0-9A-Za-zÀ-ỹ])",
    I
);
const OUTPUT_CAP: usize = 30000;

re_static!(DASH, r"\s[—―–]\s|\S[—―]\S|\s--\s");
re_static!(TABLE_RULE, r"^\s*\|?[\s:|-]+\|?\s*$");
re_static!(FENCE, r"^\s{0,3}(`{3,}|~{3,})");
re_static!(HTML_COMMENT, r"<!--.*?-->");
re_static!(BOLD_LABEL, r"^\s*(?:[-*+]|\d+[.)])\s+\*\*[^*]{1,60}?(?:[:：]\*\*|\*\*[:：])\s");
re_static!(NUMBERED, r"^\s*\d+[.)]\s");
re_static!(SENT_SPLIT, r"(?<=[.!?])\s+");
re_static!(QUY_KHACH, r"\bQuý khách\b");
re_static!(BAN, r"\bbạn\b", I);
re_static!(NUM_PREFIX, r"^\s*\d+[.)]\s+(?:\*\*|__)?");
re_static!(LINK_TEXT, r"\[([^\]]{1,40})\]\([^)]*\)");
re_static!(INLINE_CODE, r"`[^`]*`");
re_static!(NON_WORD, r"[^\w/]");

re_static!(
    TWO_EN,
    r"\b(?:and(?: then)?|then)\s+(?:run|open|click|select|set|type|enter|press|copy|paste|save|close|restart|add|remove|delete|install|choose|go)\b",
    I
);
re_static!(
    TWO_VI,
    r"(?:,|\s)\s*(?:rồi|sau đó|và|xong)\s+(?:chạy|mở|bấm|nhấn|chọn|đặt|gõ|nhập|chép|dán|lưu|đóng|khởi động|thêm|bỏ|xóa|xoá|cài|vào)\b",
    I
);
re_static!(
    TWO_JA,
    r"(?:開き|開いて|選択し|選択して|入力し|入力して|実行し|実行して|クリックし|クリックして|押し|押して|保存し|保存して)、",
    I
);
re_static!(FIRST_EN, r"^(?:if|when|unless|in|on|at|after|before|once|from|under|for|to)\b", I);
re_static!(FIRST_VI, r"^(?:nếu|khi|trong|tại|ở|sau|trước|với|để|từ|trên)\b", I);
re_static!(LATE_EN, r"\s(?:if|when|unless)\s", I);
re_static!(LATE_VI, r"\snếu\s|(?<!\btrước)(?<!\bsau)\skhi\s", I);
re_static!(PHRASE_EN, r"\bclick here\b|\bsee (?:above|below)\b", I);
re_static!(PHRASE_VI, r"bấm vào đây|nhấn vào đây|xem (?:ở|phía) (?:trên|dưới)\b", I);
re_static!(PHRASE_JA, r"こちらをクリック|ここをクリック", I);
re_static!(SCREEN_EN, r"\b(?:on|to|at) the (?:top |bottom )?(?:right|left)\b|\b(?:right|left)-hand\b", I);
re_static!(
    SCREEN_VI,
    r"\b(?:bên|phía|góc) (?:phải|trái)\b|\bgóc (?:trên|dưới) (?:cùng )?(?:bên )?(?:phải|trái)\b",
    I
);
re_static!(SCREEN_JA, r"(?:右側|左側|右上|左上|右下|左下)の", I);

const VAGUE_LINK: &[&str] = &[
    "here", "click here", "this link", "link", "read more", "this page", "more", "đây", "tại đây", "ở đây",
    "bấm vào đây", "nhấn vào đây", "link này", "liên kết này", "xem thêm", "こちら", "ここ", "このリンク",
    "こちらをクリック",
];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &TONE_OLD, &TONE_NEW, &DASH, &TABLE_RULE, &FENCE, &HTML_COMMENT, &BOLD_LABEL, &NUMBERED, &SENT_SPLIT,
        &QUY_KHACH, &BAN, &NUM_PREFIX, &LINK_TEXT, &INLINE_CODE, &NON_WORD, &TWO_EN, &TWO_VI, &TWO_JA, &FIRST_EN,
        &FIRST_VI, &LATE_EN, &LATE_VI, &PHRASE_EN, &PHRASE_VI, &PHRASE_JA, &SCREEN_EN, &SCREEN_VI, &SCREEN_JA,
    ]
}

const SPEC: Spec = Spec::new(
    "q write lint-text",
    &[
        Opt::value("lang").choices(&["vi", "ja", "en"]),
        Opt::flag("plain"),
        Opt::value("max-words").int(),
        Opt::value("max-words-proc").int(),
        Opt::flag("steps"),
        Opt::flag("json"),
        Opt::flag("strict"),
        Opt::flag("fix-nfc"),
        Opt::value("limit").int(),
        Opt::value("full"),
    ],
    &[Pos::one_or_more("files")],
);

struct Finding {
    line: usize,
    code: &'static str,
    level: &'static str,
    message: String,
}

fn re(s: &StaticRe) -> Result<&Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// (line number, line without inline code and HTML comments) for the prose lines.
fn strip_code(lines: &[&str]) -> Result<Vec<(usize, String)>, QErr> {
    let (fence_re, comment, code) = (re(&FENCE)?, re(&HTML_COMMENT)?, re(&INLINE_CODE)?);
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    let (mut indented, mut prev_blank) = (false, true);
    for (i, line) in lines.iter().enumerate() {
        let m = fence_re.match_start(line);
        if let Some(f) = &fence {
            if let Some(m) = &m {
                let g = m.group_str(1);
                let fc = f.chars().next().unwrap_or('`');
                let rest = line.trim_matches(|c: char| c == fc || c == ' ' || c == '\t' || c == '\r');
                if g.starts_with(fc) && g.len() >= f.len() && rest.is_empty() {
                    fence = None;
                }
            }
            continue;
        }
        if let Some(m) = m {
            fence = Some(m.group_str(1).to_owned());
            continue;
        }
        let blank = text::strip(line).is_empty();
        if (line.starts_with("    ") || line.starts_with('\t')) && !blank && (prev_blank || indented) {
            indented = true;
            continue;
        }
        if !blank {
            indented = false;
        }
        prev_blank = blank;
        let l = comment.sub_fn(line, 0, |_| " ".to_owned());
        out.push((i + 1, code.sub_fn(&l, 0, |_| " ".to_owned())));
    }
    Ok(out)
}

fn word(tok: &str) -> Result<String, QErr> {
    Ok(re(&NON_WORD)?.sub_fn(tok, 0, |_| String::new()))
}

/// Long dashes used as joiners; number ranges and pairs of names / short words around " – " are skipped.
fn dash_count(line: &str) -> Result<usize, QErr> {
    if re(&TABLE_RULE)?.match_start(line).is_some() {
        return Ok(0);
    }
    let mut n = 0;
    for m in re(&DASH)?.find_iter(line) {
        let s = m.as_str();
        if s.contains('–') {
            let first = s.chars().next().map_or(0, char::len_utf8);
            let last = s.chars().next_back().map_or(0, char::len_utf8);
            let before = text::split_ws(line.get(..m.start() + first).unwrap_or(""));
            let after = text::split_ws(line.get(m.end() - last..).unwrap_or(""));
            let a = before.last().map(|t| word(t)).transpose()?.unwrap_or_default();
            let b = after.first().map(|t| word(t)).transpose()?.unwrap_or_default();
            if let (Some(ca), Some(cb)) = (a.chars().next(), b.chars().next()) {
                let short = |w: &str| text::len(w.split('/').next().unwrap_or("")) <= 3;
                if (ca.is_numeric() && cb.is_numeric()) || (ca.is_uppercase() && cb.is_uppercase()) || (short(&a) && short(&b))
                {
                    continue;
                }
            }
        }
        n += 1;
    }
    Ok(n)
}

fn check_steps(prose: &[(usize, String)], lang: &str, found: &mut Vec<Finding>) -> Result<(), QErr> {
    let (two, first, late, phrase, screen) = match lang {
        "en" => (&TWO_EN, Some(&FIRST_EN), Some(&LATE_EN), &PHRASE_EN, &SCREEN_EN),
        "vi" => (&TWO_VI, Some(&FIRST_VI), Some(&LATE_VI), &PHRASE_VI, &SCREEN_VI),
        _ => (&TWO_JA, None, None, &PHRASE_JA, &SCREEN_JA),
    };
    let (two, phrase, screen) = (re(two)?, re(phrase)?, re(screen)?);
    let (numbered, prefix, link) = (re(&NUMBERED)?, re(&NUM_PREFIX)?, re(&LINK_TEXT)?);
    let mut add = |line, code, message: String| found.push(Finding { line, code, level: "warn", message });
    for (i, line) in prose {
        let i = *i;
        if numbered.match_start(line).is_some() {
            let body = prefix.sub_fn(line, 1, |_| String::new());
            let body = text::strip(&body);
            if let Some(m) = two.search(body) {
                let shown = m.as_str().trim_matches(|c| c == ' ' || c == ',');
                add(i, "STEP001", format!("bước có hai hành động (\"{shown}\") — mỗi bước một hành động"));
            }
            if let (Some(f), Some(l)) = (first, late)
                && re(f)?.match_start(body).is_none()
                && re(l)?.is_match(body)
            {
                add(i, "STEP002", "điều kiện đứng sau hành động — đưa điều kiện / nơi làm lên đầu bước".to_owned());
            }
        }
        for m in link.find_iter(line) {
            let label = text::strip(m.group_str(1));
            let key = label.to_lowercase();
            if VAGUE_LINK.contains(&key.trim_end_matches('.')) {
                add(i, "STEP003", format!("chữ liên kết \"{label}\" không nói nơi đến — ghi tên trang / mục"));
            }
        }
        if let Some(m) = phrase.search(line) {
            add(i, "STEP003", format!("\"{}\" — ghi tên mục hoặc trang người đọc cần xem", m.as_str()));
        }
        if let Some(m) = screen.search(line) {
            add(i, "STEP004", format!("\"{}\" chỉ đúng trên màn hình — gọi phần tử bằng tên của nó", m.as_str()));
        }
    }
    Ok(())
}

fn slip_message(s: &ja::Slip) -> String {
    let more = if s.lines > 1 { format!(" ({} dòng)", s.lines) } else { String::new() };
    let w = &s.sample;
    match s.what {
        ja::Kind::HalfKana => format!("kana nửa khổ \"{w}\"{more} — viết kana toàn khổ"),
        ja::Kind::MixedDigits => format!("chữ số toàn khổ \"{w}\"{more} lẫn với chữ số nửa khổ — dùng một khổ"),
        ja::Kind::MixedLatin => format!("chữ Latin toàn khổ \"{w}\"{more} lẫn với chữ nửa khổ — dùng một khổ"),
        ja::Kind::HalfParen => {
            format!("ngoặc nửa khổ cạnh chữ Nhật \"{w}\"{more} — dùng （）, trừ khi quy ước file dùng ()")
        }
        ja::Kind::MixedComma => format!("trộn 「、」 và 「{w}」{more} — dùng một loại dấu phẩy"),
        ja::Kind::MixedStop => format!("trộn 「。」 và 「{w}」{more} — dùng một loại dấu chấm"),
        ja::Kind::ZeroWidth => format!("ký tự không nhìn thấy {w}{more} — xóa đi"),
        ja::Kind::Unpaired => format!("ngoặc 「{w}」 không có cặp trong đoạn{more} — thêm hoặc bỏ dấu ngoặc"),
    }
}

/// JAW001, JAW002, JAK001, JAS001 (WR-12).
fn check_ja(prose: &[(usize, String)], found: &mut Vec<Finding>) -> Result<(), QErr> {
    let mut add = |line, code, message: String| found.push(Finding { line, code, level: "warn", message });
    for (code, slips) in [("JAW001", ja::widths(prose)?), ("JAW002", ja::punctuation(prose)?)] {
        for s in &slips {
            add(s.line, code, slip_message(s));
        }
    }
    for (i, line) in prose {
        for (words, why) in ja::keigo(line)? {
            add(*i, "JAK001", format!("\"{words}\" — {why}"));
        }
    }
    if let Some(m) = ja::mixed_style(prose)? {
        add(
            m.first_desu.min(m.first_dearu),
            "JAS001",
            format!(
                "trộn です・ます ({}) và である ({}) trong câu thân bài (dòng {} / {}) — dùng một văn thể",
                m.desu, m.dearu, m.first_desu, m.first_dearu
            ),
        );
    }
    Ok(())
}

struct Cfg {
    plain: bool,
    max_words: usize,
    max_words_proc: usize,
    steps: bool,
}

#[allow(clippy::too_many_lines)]
fn check(t: &str, lang: &str, cfg: &Cfg) -> Result<Vec<Finding>, QErr> {
    let mut found = Vec::new();
    let nfc = text::nfc(t);
    if nfc != t
        && let Some(i) = text::splitlines(t, false).iter().position(|l| text::nfc(l) != *l)
    {
        found.push(Finding {
            line: i + 1,
            code: "NFC001",
            level: "error",
            message: "không ở dạng Unicode NFC (dùng --fix-nfc để chuẩn hóa)".to_owned(),
        });
    }
    let all = text::splitlines(&nfc, false);
    let prose = strip_code(&all)?;
    let mut add = |line, code, level, message: String| found.push(Finding { line, code, level, message });

    if lang == "vi" {
        let (mut old, mut new) = (Vec::new(), Vec::new());
        for (i, line) in &prose {
            old.extend(re(&TONE_OLD)?.find_iter(line).iter().map(|m| (*i, m.as_str().to_owned())));
            new.extend(re(&TONE_NEW)?.find_iter(line).iter().map(|m| (*i, m.as_str().to_owned())));
        }
        if let (Some(o), Some(n)) = (old.first(), new.first()) {
            let words = |v: &[(usize, String)]| -> String {
                let s: BTreeSet<&str> = v.iter().map(|x| x.1.as_str()).collect();
                s.into_iter().take(4).collect::<Vec<_>>().join(", ")
            };
            add(
                n.0.max(o.0),
                "TONE001",
                "warn",
                format!(
                    "trộn kiểu dấu thanh: kiểu cũ {} và kiểu mới {} — chọn một kiểu cho cả văn bản",
                    words(&old),
                    words(&new)
                ),
            );
        }
        let qk = prose.iter().find(|(_, l)| re(&QUY_KHACH).is_ok_and(|r| r.is_match(l))).map(|x| x.0);
        let ban = prose.iter().find(|(_, l)| re(&BAN).is_ok_and(|r| r.is_match(l))).map(|x| x.0);
        if let (Some(a), Some(b)) = (qk, ban) {
            add(
                a.max(b),
                "PRON001",
                "warn",
                "trộn \"Quý khách\" và \"bạn\" — một cách xưng hô cho cả văn bản (vietnamese-register-address.md § 1)".to_owned(),
            );
        }
    }

    for (i, line) in &prose {
        let n = dash_count(line)?;
        if n > 0 {
            add(
                *i,
                "DASH001",
                "warn",
                format!(
                    "{n} gạch ngang dài làm dấu nối — thay bằng dấu chấm, phẩy, hai chấm hoặc ngoặc (giữ nếu giọng văn / quy ước file có dùng)"
                ),
            );
        }
    }

    let phrases: &[&str] = match lang {
        "en" => AI_EN,
        "vi" => AI_VI,
        _ => AI_JA,
    };
    for pat in phrases {
        let rx = Re::new(pat, I)?;
        for (i, line) in &prose {
            if let Some(m) = rx.search(line) {
                add(*i, "AIW001", "warn", format!("cụm hay gặp trong văn AI: \"{}\" — kiểm trong câu (ai-tells-a-b.md)", m.as_str()));
            }
        }
    }

    let bold = re(&BOLD_LABEL)?;
    let mut run: Vec<usize> = Vec::new();
    for (i, line) in prose.iter().map(|(i, l)| (*i, l.as_str())).chain(std::iter::once((0, ""))) {
        if bold.match_start(line).is_some() {
            run.push(i);
            continue;
        }
        if run.len() >= 3 {
            add(
                run.first().copied().unwrap_or(0),
                "BOLD001",
                "warn",
                format!("{} mục liền nhau mở bằng nhãn in đậm — nhãn không mang thông tin thì viết thành câu", run.len()),
            );
        }
        run.clear();
    }

    if cfg.plain && lang == "en" {
        let (numbered, split) = (re(&NUMBERED)?, re(&SENT_SPLIT)?);
        for (i, line) in &prose {
            let l = text::lstrip(line);
            if l.starts_with('#') || l.starts_with('|') {
                continue;
            }
            let limit = if numbered.match_start(line).is_some() { cfg.max_words_proc } else { cfg.max_words };
            for sent in split.split(line, 0) {
                let words = text::split_ws(sent).len();
                if words > limit {
                    add(*i, "LEN001", "info", format!("câu {words} từ (giới hạn {limit}) — tách câu"));
                }
            }
        }
    }
    if lang == "ja" {
        check_ja(&prose, &mut found)?;
    }
    if cfg.steps {
        check_steps(&prose, lang, &mut found)?;
    }
    found.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.code.cmp(b.code)));
    Ok(found)
}

fn to_json(f: &Finding) -> Value {
    obj! {"line" => f.line, "code" => f.code, "level" => f.level, "message" => f.message.as_str()}
}

fn report_json(report: &[(String, Vec<Finding>)], keep: Option<usize>) -> String {
    let mut m = pyjson::Map::new();
    for (p, v) in report {
        let list: Vec<Value> = v.iter().take(keep.unwrap_or(usize::MAX)).map(to_json).collect();
        m.insert(p.clone(), Value::Array(list));
    }
    pyjson::dumps(&Value::Object(m), Opts::utf8().indent(2))
}

fn as_usize(v: Option<i64>, default: usize) -> usize {
    v.map_or(default, |x| usize::try_from(x).unwrap_or(0))
}

/// `q write lint-text …`
#[allow(clippy::too_many_lines)]
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let Some(lang) = a.value("lang") else {
        return Err(QErr::usage("q write lint-text: the following arguments are required: --lang"));
    };
    let cfg = Cfg {
        plain: a.flag("plain"),
        max_words: as_usize(a.int("max-words"), 25),
        max_words_proc: as_usize(a.int("max-words-proc"), 20),
        steps: a.flag("steps"),
    };
    let strict = a.flag("strict");
    let limit = a.int("limit").unwrap_or(40);
    let full = a.value("full");
    if let Some(f) = full
        && Path::new(f).exists()
    {
        out::err_text(&format!("--full {f} đã có; chưa ghi gì. Sửa: đặt tên file mới\n"));
        return Ok(2);
    }
    let files = a.pos_all("files");
    let mut report: Vec<(String, Vec<Finding>)> = Vec::new();
    let mut worst = 0;
    for path in files {
        let (mut t, enc) = match crate::source::read(path) {
            Ok(x) => x,
            Err(e) => {
                out::err_text(&format!("Không đọc được {path}: {}\n", e.msg));
                return Ok(2);
            }
        };
        if a.flag("fix-nfc") && text::nfc(&t) != t && !enc.is_utf8() {
            // writing would change the encoding of the user's file
            out::err_text(&format!("{path}: file {}, --fix-nfc chỉ ghi file UTF-8; chưa ghi gì\n", enc.label()));
        } else if a.flag("fix-nfc") && text::nfc(&t) != t {
            t = text::nfc(&t);
            let mut bytes = if enc == qlib::enc::Enc::Utf8Bom { b"\xef\xbb\xbf".to_vec() } else { Vec::new() };
            bytes.extend_from_slice(t.as_bytes());
            qlib::fs::write_bytes(Path::new(path), &bytes)?;
        }
        let found = check(&t, lang, &cfg)?;
        if found.iter().any(|f| f.level == "error" || (strict && f.level == "warn")) {
            worst = 1;
        }
        match report.iter_mut().find(|(p, _)| p == path) {
            Some(slot) => slot.1 = found,
            None => report.push((path.clone(), found)),
        }
    }
    if let Some(f) = full {
        qlib::fs::write_text_native(Path::new(f), &report_json(&report, None))?;
    }
    let rest = format!("q write lint-text {} --lang {lang} --full lint.json", files.join(" "));
    let most = report.iter().map(|(_, v)| v.len()).max().unwrap_or(0);
    if a.flag("json") {
        let mut s = report_json(&report, None);
        let mut keep = most;
        while text::len(&s) > OUTPUT_CAP && keep > 0 {
            keep /= 2;
            s = report_json(&report, Some(keep));
        }
        out::line(&s);
        if keep < most {
            out::err_text(&format!("JSON đã cắt còn {keep} mục mỗi file. Xem hết: {}\n", full.unwrap_or(&rest)));
        }
    } else {
        let rows: Vec<(&str, &Finding)> =
            report.iter().flat_map(|(p, v)| v.iter().map(move |f| (p.as_str(), f))).collect();
        let count = |l: &str| rows.iter().filter(|(_, f)| f.level == l).count();
        let head = format!(
            "lint_text: {} gợi ý ({} lỗi, {} cảnh báo, {} thông tin) trong {} file",
            rows.len(),
            count("error"),
            count("warn"),
            count("info"),
            report.len()
        );
        let mut size = text::len(&head);
        let mut lines = vec![head];
        let mut shown = 0;
        let take = if limit <= 0 { rows.len() } else { usize::try_from(limit).unwrap_or(usize::MAX) };
        for (path, f) in rows.iter().take(take) {
            let line = format!("{path}:{}: {} {} {}", f.line, f.code, f.level, f.message);
            let n = text::len(&line);
            if size + n + 200 > OUTPUT_CAP {
                break;
            }
            lines.push(line);
            size += n + 1;
            shown += 1;
        }
        if shown < rows.len() {
            lines.push(format!("... còn {} dòng. Xem hết: {}", rows.len() - shown, full.unwrap_or(&rest)));
        }
        out::line(&lines.join("\n"));
    }
    Ok(worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&statics()).is_empty());
        for p in AI_EN.iter().chain(AI_VI).chain(AI_JA) {
            assert!(Re::new(p, I).is_ok(), "{p}");
        }
    }

    #[test]
    fn dash_and_bold_runs() {
        let cfg = Cfg { plain: false, max_words: 25, max_words_proc: 20, steps: false };
        let t = "Kết quả — tốt.\nTừ 5 – 10 ngày.\n- **A:** x\n- **B:** y\n- **C:** z\n";
        let f = check(t, "vi", &cfg).unwrap();
        let codes: Vec<&str> = f.iter().map(|x| x.code).collect();
        assert_eq!(codes, vec!["DASH001", "BOLD001"]);
    }
}
