//! Port of plugins/q-code/skills/debug/scripts/log_tags.py @6ef13ea1ee43 (RS-12).
//!
//! Lists the lines that still carry a `[DBG-<label>]` tag. Read-only unless `--full FILE`. Walk and report
//! are shared with `shortcuts`.

use crate::shortcuts::{Lister, Stats, fill, head, walk_texts};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{Map, Value};
use qlib::re::StaticRe;
use qlib::{re_static, text};
use std::collections::{BTreeSet, HashSet};

re_static!(TAG, r"\[DBG-([A-Za-z0-9_.-]{1,32})\]");
// T-2: Python's `$` also matches before a final newline, and a label can end with one.
re_static!(LABEL_OK, r"^[A-Za-z0-9_.-]{1,32}$", qlib::re::flags::PY_DOLLAR);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&TAG, &LABEL_OK]
}

const SPEC: Spec = Spec::new(
    "q code log-tags",
    &[
        Opt::value("label"),
        Opt::append("exclude"),
        Opt::flag("json"),
        Opt::value("full"),
        Opt::value("ui").choices(&["en", "vi"]),
    ],
    &[Pos::many("PATHS")],
);

/// `q code log-tags …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let ls = Lister::new("log_tags", &a, argv);
    let mut paths = a.pos_all("PATHS").to_vec();
    if paths.is_empty() {
        paths.push(".".into());
    }
    let only = a.value("label");
    if let Some(l) = only.filter(|l| !LABEL_OK.get().is_some_and(|r| r.match_start(l).is_some())) {
        return Ok(ls.fail(
            "--label {label} is not a valid label (rule: 1-32 characters of A-Z a-z 0-9 _ . -). Fix: use a label such as H2",
            "--label {label} không phải nhãn hợp lệ (quy tắc: 1-32 ký tự A-Z a-z 0-9 _ . -). Sửa: dùng nhãn như H2",
            &[("label", l)],
        ));
    }
    if let Some(code) = ls.check_paths(&paths) {
        return Ok(code);
    }
    let mut stats = Stats::default();
    // (path, line, first label, text)
    let mut found: Vec<(String, usize, String, String)> = Vec::new();
    walk_texts(&paths, a.values("exclude"), &mut stats, |rel, body| {
        let Some(tag) = TAG.get() else { return };
        for (k, line) in body.split('\n').enumerate() {
            if !line.contains("[DBG-") {
                continue;
            }
            let first = tag.find_iter(line).iter().map(|m| m.group_str(1)).find(|x| only.is_none_or(|o| o == *x));
            if let Some(label) = first {
                found.push((rel.to_owned(), k + 1, label.to_owned(), head(text::strip(line), 120).to_owned()));
            }
        }
    });
    let labels: BTreeSet<&str> = found.iter().map(|f| f.2.as_str()).collect();
    let files: HashSet<&str> = found.iter().map(|f| f.0.as_str()).collect();
    let label_list: Vec<&str> = labels.iter().copied().collect();
    let scanned = stats.scanned.to_string();
    let summary = if found.is_empty() {
        let skipped = if stats.skipped > 0 {
            fill(ls.pick(", {k} skipped", ", bỏ qua {k}"), &[("k", &stats.skipped.to_string())])
        } else {
            String::new()
        };
        fill(
            ls.pick(
                "log_tags: PASS; 0 tagged line(s) in {scanned} file(s) scanned{skipped}",
                "log_tags: ĐẠT; 0 dòng có thẻ trong {scanned} file đã quét{skipped}",
            ),
            &[("scanned", &scanned), ("skipped", &skipped)],
        )
    } else {
        fill(
            ls.pick(
                "log_tags: FAIL; {lines} tagged line(s) in {files} file(s); labels {labels}; {scanned} file(s) scanned, {skipped} skipped",
                "log_tags: KHÔNG ĐẠT; {lines} dòng có thẻ trong {files} file; nhãn {labels}; đã quét {scanned} file, bỏ qua {skipped}",
            ),
            &[
                ("lines", &found.len().to_string()),
                ("files", &files.len().to_string()),
                ("labels", &label_list.join(", ")),
                ("scanned", &scanned),
                ("skipped", &stats.skipped.to_string()),
            ],
        )
    };
    let item_lines: Vec<String> =
        found.iter().map(|f| format!("{}:{}: [DBG-{}] {}", f.0, f.1, f.2, f.3)).collect();
    let mut head_lines = vec![summary.clone()];
    if !found.is_empty() {
        head_lines.push(ls.pick(
            "Rule: no [DBG-<label>] tag stays when the work is done. Fix: remove these lines before reporting done, or keep one on purpose and say why in the report",
            "Quy tắc: không để thẻ [DBG-<label>] khi báo xong việc. Sửa: xoá các dòng này trước khi báo xong, hoặc giữ một dòng có chủ ý và nêu lý do trong báo cáo",
        ).to_owned());
    }
    let mut report = Map::new();
    report.insert("summary".into(), Value::from(summary));
    report.insert("result".into(), Value::from(if found.is_empty() { "PASS" } else { "FAIL" }));
    report.insert(
        "counts".into(),
        qlib::obj! {
            "tagged_lines" => found.len(), "files_with_tags" => files.len(),
            "scanned" => stats.scanned, "skipped" => stats.skipped
        },
    );
    report.insert("labels".into(), Value::from(label_list));
    report.insert(
        "items".into(),
        Value::Array(
            found
                .iter()
                .map(|f| qlib::obj! {"path" => f.0.as_str(), "line" => f.1, "label" => f.2.as_str(), "text" => f.3.as_str()})
                .collect(),
        ),
    );
    Ok(match ls.emit(head_lines, &item_lines, report, |l| head(l, 300)) {
        Ok(()) => i32::from(!found.is_empty()),
        Err(code) => code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }
}
