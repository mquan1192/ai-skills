//! Port of plugins/q-research/skills/brief/scripts/brief_check.py @a75a22bf85ff.
//!
//! Check the shape of a decision brief (a Markdown file): the conclusion first, evidence / risks / next-step /
//! sources sections, every `[S#]` citation has a source row, the body is short, no text looks like a secret.
//! Rules BC01 to BC13. Exit 0 = no error (with `--strict`: no warning either), 1 = an error, 2 = unreadable file.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, re_static, text};
use std::io::Read;

const VERSION: &str = "1.0.0";
const MAX_BYTES: usize = 1024 * 1024;
const SCREEN_LINES: usize = 40;

re_static!(
    K_CONCLUSION,
    concat!(
        r"conclusion|bottom line|answer|recommendation|\bsummary\b(?! of)|^(?:the )?decision$|kết luận|khuyến nghị|trả lời",
        r"|^(?!.*tiếp theo).*đề xuất|tóm tắt(?!\s+(?:rủi ro|nguồn|bằng chứng))|phương án (?:được )?chọn|結論|提案|回答|要点|要旨|推奨"
    ),
    I
);
re_static!(
    K_EVIDENCE,
    r"evidence|findings|rationale|^why\b|^(?:vì|tại) sao\b|^(?:なぜ|何故)|what we found|bằng chứng|căn cứ|phát hiện|dữ kiện|cơ sở(?!\s+(?:hạ tầng|dữ liệu))|lý do|根拠|調査結果|理由|事実|裏付け",
    I
);
re_static!(K_RISKS, r"risks?|caveats?|rủi ro|lưu ý|リスク|懸念", I);
re_static!(
    K_UNVERIFIED,
    concat!(
        r"not verified|unverified|not (?:yet )?check(?:ed)?\b|unchecked|open (?:points?|questions?)|\bgaps\b",
        r"|chưa (?:được )?(?:xác minh|kiểm|xác nhận|rõ)|điểm mở|câu hỏi mở|未確認|未検証|未解決|不明点|確認できていない|確認していない"
    ),
    I
);
re_static!(
    K_NEXT,
    concat!(
        r"next steps?|\bactions?\b|bước (?:tiếp|kế tiếp|tới)|việc (?:tiếp theo|cần làm)",
        r"|次のステップ|次の一手|次のアクション|次の手順|今後の(?:進め方|対応|予定)|進め方"
    ),
    I
);
re_static!(
    K_SOURCES,
    r"\bsources?|references?|nguồn(?!\s+(?:lực|vốn|nhân|rủi))|tài liệu tham khảo|出典|参考|情報源",
    I
);
re_static!(HEADING_RX, r"^(#{1,6})\s+(.*?)\s*#*\s*$");
re_static!(CITE_RX, r"\[(S\d+(?:\s*[,;]\s*S\d+)*)\]");
re_static!(DEF_RX, r"^[\s|>*\-]*\[?(S\d+)\]?(?=\s*[|:.\-–)]|\s|$)");
re_static!(BULLET_RX, r"^\s*(?:[-*+]|\d+[.)])\s+\S");
re_static!(LABEL_RX, r"assumption|inference|giả định|suy luận|仮定|推測", I);
re_static!(
    DATE_RX,
    r"\b\d{4}[-/.]\d{1,2}(?:[-/.]\d{1,2})?\b|\b\d{1,2}[-/.]\d{1,2}[-/.]\d{4}\b|\b(?:19|20)\d{2}\b|undated|n\.d\.|không rõ ngày|日付なし",
    I
);
re_static!(S_PRIVATE_KEY, r"-----BEGIN [A-Z ]*PRIVATE KEY-----");
re_static!(S_CLOUD_KEY, concat!(edge!(), r"AKIA[0-9A-Z]{16}", end!()));
re_static!(S_TOKEN, concat!(edge!(), r"(?:ghp|gho|ghs|xox[bap])[_-][A-Za-z0-9-]{20,}"));
re_static!(S_GITHUB_PAT, concat!(edge!(), r"github_pat_[A-Za-z0-9_]{20,}"));
re_static!(S_API_KEY, concat!(edge!(), r"sk-[A-Za-z0-9_-]{20,}"));
re_static!(
    S_PASSWORD,
    concat!(r#"(?i)"#, edge!(), r#"(?:password|passwd|secret|api[_-]?key|token)\s*[:=]\s*["']?(?!\[MASKED\]|<|\*|x{3,}|your|example|changeme)[^\s"']{8,}"#)
);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &K_CONCLUSION,
        &K_EVIDENCE,
        &K_RISKS,
        &K_UNVERIFIED,
        &K_NEXT,
        &K_SOURCES,
        &HEADING_RX,
        &CITE_RX,
        &DEF_RX,
        &BULLET_RX,
        &LABEL_RX,
        &DATE_RX,
        &S_PRIVATE_KEY,
        &S_CLOUD_KEY,
        &S_TOKEN,
        &S_GITHUB_PAT,
        &S_API_KEY,
        &S_PASSWORD,
    ]
}

/// The section kinds in the order `classify` prefers them.
fn kinds() -> [(&'static str, &'static StaticRe); 6] {
    [
        ("conclusion", &K_CONCLUSION),
        ("evidence", &K_EVIDENCE),
        ("risks", &K_RISKS),
        ("unverified", &K_UNVERIFIED),
        ("next", &K_NEXT),
        ("sources", &K_SOURCES),
    ]
}

/// `(label, pattern)` of the secret shapes.
fn secrets() -> [(&'static str, &'static StaticRe); 6] {
    [
        ("private key header", &S_PRIVATE_KEY),
        ("cloud key id", &S_CLOUD_KEY),
        ("token prefix", &S_TOKEN),
        ("token prefix", &S_GITHUB_PAT),
        ("api key prefix", &S_API_KEY),
        ("assigned password", &S_PASSWORD),
    ]
}

const SPEC: Spec = Spec::new(
    "q research brief-check",
    &[Opt::flag("json"), Opt::flag("strict"), Opt::value("max-words").int()],
    &[Pos::one("file")],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

struct Section {
    title: String,
    kind: Option<&'static str>,
    start: usize,
    lines: Vec<(usize, String)>,
}

struct Item {
    code: &'static str,
    level: &'static str,
    line: usize,
    message: String,
}

/// The kind whose word leads the title: "Bằng chứng cho đề xuất" is evidence, "Kết luận và rủi ro" the conclusion. In
/// Japanese the word after の leads: 提案の根拠 is evidence.
fn classify(title: &str) -> Result<Option<&'static str>, QErr> {
    let lead = |t: &str| -> Result<Option<&'static str>, QErr> {
        let mut best: Option<(usize, &'static str)> = None;
        for (kind, rx) in kinds() {
            if let Some(m) = re(rx)?.search(t)
                && best.is_none_or(|b| m.end() < b.0)
            {
                best = Some((m.end(), kind));
            }
        }
        Ok(best.map(|b| b.1))
    };
    if let Some((_, head)) = title.rsplit_once('の')
        && let Some(kind) = lead(head)?
    {
        return Ok(Some(kind));
    }
    lead(title)
}

fn parse(src: &str) -> Result<Vec<Section>, QErr> {
    let heading = re(&HEADING_RX)?;
    let mut sections: Vec<Section> = Vec::new();
    let mut open = false;
    for (k, line) in src.split('\n').enumerate() {
        let number = k + 1;
        let m = heading.search(line);
        match m {
            Some(m) if text::len(m.group_str(1)) == 2 => {
                let title = m.group_str(2).to_owned();
                sections.push(Section { kind: classify(&title)?, title, start: number, lines: Vec::new() });
                open = true;
            }
            Some(m) if text::len(m.group_str(1)) == 1 => open = false,
            _ => {
                if open && let Some(cur) = sections.last_mut() {
                    cur.lines.push((number, line.to_owned()));
                }
            }
        }
    }
    Ok(sections)
}

fn is_cjk(c: char) -> bool {
    ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{3400}'..='\u{9fff}').contains(&c)
}

fn count_words(s: &str) -> usize {
    let blanked: String = s.chars().map(|c| if is_cjk(c) { ' ' } else { c }).collect();
    text::split_ws(&blanked).len() + s.chars().filter(|c| is_cjk(*c)).count() / 2
}

struct Stats {
    words: usize,
    sources: usize,
    citations: usize,
    sections: usize,
}

fn first_of(sections: &[Section], kind: &str) -> Option<usize> {
    sections.iter().position(|s| s.kind == Some(kind))
}

/// Insert keeping the first position; `replace` = a later value replaces the earlier one (dict assignment).
fn upsert(list: &mut Vec<(String, usize)>, key: &str, value: usize, replace: bool) {
    match list.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => {
            if replace {
                slot.1 = value;
            }
        }
        None => list.push((key.to_owned(), value)),
    }
}

fn check(src: &str, max_words: i64) -> Result<(Vec<Item>, Stats), QErr> {
    let mut items: Vec<Item> = Vec::new();
    let sections = parse(src)?;
    let mut sources: Vec<(String, usize)> = Vec::new();
    let mut cited: Vec<(String, usize)> = Vec::new();
    if let Some(first) = sections.first() {
        if first.kind != Some("conclusion") {
            items.push(Item {
                code: "BC02",
                level: "ERROR",
                line: first.start,
                message: format!(
                    "the first section is '{}'; the conclusion must come first",
                    text::slice(&first.title, 0, Some(40))
                ),
            });
        }
        for (code, kind, name) in [
            ("BC03", "evidence", "evidence"),
            ("BC04", "risks", "risks"),
            ("BC05", "next", "next step"),
            ("BC06", "sources", "sources"),
        ] {
            if first_of(&sections, kind).is_none() {
                items.push(Item { code, level: "ERROR", line: 1, message: format!("no {name} section") });
            }
        }
        if first_of(&sections, "unverified").is_none() {
            items.push(Item {
                code: "BC10",
                level: "WARN",
                line: 1,
                message: "no 'not verified' section; say what was not checked, or that nothing was left out".to_owned(),
            });
        }
    } else {
        items.push(Item {
            code: "BC01",
            level: "ERROR",
            line: 1,
            message: "no '##' sections; write the brief with the sections of references/brief-format.md".to_owned(),
        });
    }
    let src_idx = first_of(&sections, "sources");
    if let Some(sec) = src_idx.and_then(|i| sections.get(i)) {
        for (number, line) in &sec.lines {
            if let Some(m) = re(&DEF_RX)?.match_start(line) {
                let sid = m.group_str(1);
                upsert(&mut sources, sid, *number, true);
                if re(&DATE_RX)?.search(line).is_none() {
                    items.push(Item {
                        code: "BC13",
                        level: "WARN",
                        line: *number,
                        message: format!("source {sid} has no date; write the date or 'undated'"),
                    });
                }
            }
        }
    }
    for (i, s) in sections.iter().enumerate() {
        if Some(i) == src_idx {
            continue;
        }
        for (number, line) in &s.lines {
            for m in re(&CITE_RX)?.find_iter(line) {
                for sid in m.group_str(1).split([',', ';']).map(text::strip) {
                    upsert(&mut cited, sid, *number, false);
                }
            }
        }
    }
    let mut cited_sorted = cited.clone();
    cited_sorted.sort_by_key(|kv| kv.1);
    for (sid, number) in &cited_sorted {
        if !sources.iter().any(|(k, _)| k == sid) {
            items.push(Item {
                code: "BC07",
                level: "ERROR",
                line: *number,
                message: format!("citation [{sid}] has no row in the sources section"),
            });
        }
    }
    let mut sources_sorted = sources.clone();
    sources_sorted.sort_by_key(|kv| kv.1);
    for (sid, number) in &sources_sorted {
        if !cited.iter().any(|(k, _)| k == sid) {
            items.push(Item { code: "BC08", level: "WARN", line: *number, message: format!("source {sid} is never cited") });
        }
    }
    if let Some(ev) = first_of(&sections, "evidence").and_then(|i| sections.get(i)) {
        for (number, line) in &ev.lines {
            if re(&BULLET_RX)?.is_match(line) && !re(&CITE_RX)?.is_match(line) && !re(&LABEL_RX)?.is_match(line) {
                items.push(Item {
                    code: "BC09",
                    level: "WARN",
                    line: *number,
                    message: "evidence point has no [S#] citation and no Assumption label".to_owned(),
                });
            }
        }
    }
    let body: Vec<&str> = sections
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != src_idx)
        .flat_map(|(_, s)| s.lines.iter().map(|(_, l)| l.as_str()))
        .collect();
    let words = count_words(&body.join("\n"));
    if i64::try_from(words).unwrap_or(i64::MAX) > max_words {
        items.push(Item {
            code: "BC11",
            level: "WARN",
            line: 1,
            message: format!("body has {words} words; the limit is {max_words}"),
        });
    }
    for (k, line) in src.split('\n').enumerate() {
        for (label, rx) in secrets() {
            if re(rx)?.is_match(line) {
                items.push(Item {
                    code: "BC12",
                    level: "ERROR",
                    line: k + 1,
                    message: format!("looks like a secret ({label}); the value is not shown; remove it and rotate it"),
                });
                break;
            }
        }
    }
    items.sort_by_key(|i| (i.level != "ERROR", i.line, i.code));
    let stats = Stats { words, sources: sources.len(), citations: cited.len(), sections: sections.len() };
    Ok((items, stats))
}

/// Why `bytes.decode("utf-8")` fails, in the words of Python's `UnicodeDecodeError`.
fn decode_error_text(b: &[u8]) -> Option<String> {
    let e = std::str::from_utf8(b).err()?;
    let pos = e.valid_up_to();
    let (len, reason) = match e.error_len() {
        None => (b.len() - pos, "unexpected end of data"),
        Some(n) => {
            let lead = b.get(pos).copied().unwrap_or(0);
            let r = if (0x80..=0xC1).contains(&lead) || lead >= 0xF5 { "invalid start byte" } else { "invalid continuation byte" };
            (n, r)
        }
    };
    Some(if len > 1 {
        format!("'utf-8' codec can't decode bytes in position {pos}-{}: {reason}", pos + len - 1)
    } else {
        format!("'utf-8' codec can't decode byte 0x{:02x} in position {pos}: {reason}", b.get(pos).copied().unwrap_or(0))
    })
}

/// `open(path, "rb").read(MAX+1)` then `decode("utf-8-sig").replace("\r\n", "\n")`; `Err` = the text of the
/// Python exception.
fn read_brief(path: &str) -> Result<String, String> {
    if std::path::Path::new(path).is_file() && path.to_lowercase().ends_with(".docx") {
        return Err(format!(
            "a Word file, not Markdown; check the .md file it was made from (q review doc-scan {path} --text shows its text)"
        ));
    }
    let f = std::fs::File::open(path).map_err(|e| crate::video::os_error_text(&e, path))?;
    let mut raw = Vec::new();
    f.take(MAX_BYTES as u64 + 1).read_to_end(&mut raw).map_err(|e| crate::video::os_error_text(&e, path))?;
    if raw.len() > MAX_BYTES {
        return Err("file is larger than 1 MiB".to_owned());
    }
    let body = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    if let Some(msg) = decode_error_text(body) {
        return Err(msg);
    }
    Ok(String::from_utf8_lossy(body).replace("\r\n", "\n"))
}

fn finding_json(i: &Item) -> Value {
    obj! {"code" => i.code, "level" => i.level, "line" => i.line, "message" => i.message.as_str()}
}

/// `q research brief-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let max_words = a.int("max-words").unwrap_or(450);
    let src = match read_brief(file) {
        Ok(s) => s,
        Err(msg) => {
            out::err_line(&format!("brief_check: cannot read {file}: {msg}"));
            return Ok(2);
        }
    };
    let (items, stats) = check(&src, max_words)?;
    let errors = items.iter().filter(|i| i.level == "ERROR").count();
    let warns = items.iter().filter(|i| i.level == "WARN").count();
    let bad = errors > 0 || (a.flag("strict") && warns > 0);
    let verdict = if bad { "FAIL" } else { "OK" };
    let summary = format!(
        "brief_check: {verdict} ({errors} error(s), {warns} warning(s); {} words, {} source(s), {} citation(s))",
        stats.words, stats.sources, stats.citations
    );
    if a.flag("json") {
        let v = obj! {
            "tool" => "brief_check",
            "version" => VERSION,
            "result" => verdict,
            "summary" => summary.as_str(),
            "stats" => obj! {
                "words" => stats.words, "sources" => stats.sources, "citations" => stats.citations,
                "sections" => stats.sections
            },
            "findings" => Value::Array(items.iter().map(finding_json).collect())
        };
        out::text(&(pyjson::dumps(&v, Opts::utf8().indent(1)) + "\n"));
    } else {
        let mut lines: Vec<String> =
            items.iter().map(|i| format!("{} {} line {}: {}", i.level, i.code, i.line, i.message)).collect();
        let room = SCREEN_LINES - 1;
        if lines.len() > room {
            let more = lines.len() - room + 1;
            lines.truncate(room - 1);
            lines.push(format!("... {more} more finding(s); use --json"));
        }
        let mut all = vec![summary];
        all.extend(lines);
        out::text(&(all.join("\n") + "\n"));
    }
    Ok(i32::from(bad))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "# Brief\n\n## Conclusion\nDo it. [S1]\n\n## Evidence\n- a point [S1]\n\n## Risks\n- none\n\n## Not verified\nnothing\n\n## Next steps\n- go\n\n## Sources\n[S1] Report, 2026-12-01\n";

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn good_brief_passes() {
        let (items, stats) = check(GOOD, 450).unwrap();
        assert!(items.is_empty(), "{:?}", items.iter().map(|i| i.code).collect::<Vec<_>>());
        assert_eq!((stats.sources, stats.citations, stats.sections), (1, 1, 6));
    }

    #[test]
    fn vietnamese_and_japanese_proposal_is_a_conclusion() {
        for title in ["Đề xuất", "ĐỀ XUẤT cho quý 3", "提案"] {
            assert_eq!(classify(title).unwrap(), Some("conclusion"), "{title}");
            let (items, _) = check(&GOOD.replace("Conclusion", title), 450).unwrap();
            assert!(items.is_empty(), "{title}");
        }
        for title in ["Bước tiếp theo", "Đề xuất bước tiếp theo", "Bước tiếp theo đề xuất"] {
            assert_eq!(classify(title).unwrap(), Some("next"), "{title}");
        }
    }

    #[test]
    fn natural_headings_are_known() {
        for (kind, titles) in [
            (
                "conclusion",
                "Tóm tắt và khuyến nghị|Phương án chọn|Kết luận và rủi ro|Recommendation|Executive summary|Decision|要点|結論と根拠|提案|調査の結論",
            ),
            (
                "evidence",
                "Bằng chứng cho đề xuất|Dữ kiện|Căn cứ|Lý do chọn|Why|Why this option|Vì sao|Vì sao chọn phương án này|VÌ SAO đề xuất B|Tại sao|なぜ|なぜA案か|なぜこの案なのか|提案の根拠|結論の理由|調査結果|根拠",
            ),
            ("risks", "Rủi ro|Tóm tắt rủi ro|Nguồn rủi ro|Summary of risks|Transaction risks|リスクと対策|懸念点"),
            (
                "unverified",
                "Điều chưa kiểm|Chưa kiểm chứng|Chưa xác minh|What we did not check|Not checked|Open questions|未確認事項|確認できていないこと|未検証",
            ),
            (
                "next",
                "Bước kế tiếp|Việc cần làm|Bước tiếp theo|Next step|Action items|今後の進め方|次のアクション|次のステップ|今後の対応",
            ),
            ("sources", "Nguồn|Nguồn tham khảo|Sources|References|情報源|参考資料|出典"),
        ] {
            for title in titles.split('|') {
                assert_eq!(classify(title).unwrap(), Some(kind), "{title}");
            }
        }
        // no part of a brief
        for title in ["Bối cảnh", "Vì sáng tạo", "Cơ sở dữ liệu", "Nguồn lực", "Background", "Resources", "Decision criteria", "Transactions", "背景", "費用", "次の会議"] {
            assert_eq!(classify(title).unwrap(), None, "{title}");
        }
        // the conclusion must still come first
        let (items, _) = check(&GOOD.replace("## Conclusion", "## Background\nx\n\n## Conclusion"), 450).unwrap();
        assert_eq!(items.iter().map(|i| i.code).collect::<Vec<_>>(), vec!["BC02"]);
    }

    #[test]
    fn a_word_file_is_named_as_such() {
        let d = qlib::fs::temp_dir("bc_").unwrap();
        let path = d.join("brief.docx");
        std::fs::write(&path, b"PK\x03\x04").unwrap();
        let why = read_brief(&path.to_string_lossy()).unwrap_err();
        assert!(why.contains("Word file") && why.contains("q review doc-scan"), "{why}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn fine_grained_github_token_is_a_secret() {
        let token = format!("github{}{}", "_pat_", "a1B2".repeat(8));
        let (items, _) = check(&format!("{GOOD}\nkey {token}\n"), 450).unwrap();
        assert_eq!(items.iter().map(|i| i.code).collect::<Vec<_>>(), vec!["BC12"]);
        assert!(items.iter().all(|i| !i.message.contains(&token)));
    }

    #[test]
    fn broken_brief_reports_rules() {
        let bad = "## Evidence\n- point without cite\n- cites [S9]\n\n## Sources\n[S1] undated\n";
        let (items, _) = check(bad, 450).unwrap();
        let codes: Vec<&str> = items.iter().map(|i| i.code).collect();
        assert_eq!(codes, vec!["BC02", "BC04", "BC05", "BC07", "BC10", "BC09", "BC08"]);
    }

    #[test]
    fn decode_error_words() {
        assert_eq!(decode_error_text(b"ok"), None);
        assert_eq!(
            decode_error_text(&[0xff, b'a']).as_deref(),
            Some("'utf-8' codec can't decode byte 0xff in position 0: invalid start byte")
        );
        assert_eq!(
            decode_error_text(&[b'a', 0xe2, 0x82]).as_deref(),
            Some("'utf-8' codec can't decode bytes in position 1-2: unexpected end of data")
        );
    }

    #[test]
    fn words_count_cjk_by_two() {
        assert_eq!(count_words("one two 日本語です"), 2 + 5 / 2);
    }
}
