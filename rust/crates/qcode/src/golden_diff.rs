//! Port of plugins/q-code/skills/port/scripts/golden_diff.py @9a4cd9fe8ac3 (RS-12).
//!
//! Runs two commands on the same input files and compares exit code and stdout. Dry run unless `--apply`.
//! Differs from the script on purpose: the outputs are compared as bytes. The script decoded them with `replace` first,
//! so two different texts in an old code page (cp932, cp1258) counted as equal.
//! `diff` is `difflib.unified_diff` (`SequenceMatcher` with `autojunk`), so the printed lines are Python's.

use crate::bench::json_error;
use crate::go_check::{cap, float_opt, lf, list_json, required, run_piped, spawn_error_text, usage_error};
use crate::shortcuts::{os_error_text, write_new};
use crate::lang_scan::readable;
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{glob, obj, out, text};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;

const SHOW_FILES: usize = 10;
const SHOW_LINES: usize = 12;

const PROG: &str = "q code golden-diff";
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("inputs"),
        Opt::value("cmd-a"),
        Opt::value("cmd-b"),
        Opt::value("glob"),
        Opt::value("mode").choices(&["arg", "stdin"]),
        Opt::flag("trim"),
        Opt::value("timeout"),
        Opt::value("report"),
        Opt::flag("json"),
        Opt::flag("apply"),
    ],
    &[],
);

// ---- shlex and difflib (TODO(qlib): move) ----

/// `shlex.split(s)` (POSIX mode, no comments).
fn shlex_split(s: &str) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            ' ' | '\t' | '\r' | '\n' => words.extend(word.take()),
            '\\' => word.get_or_insert_default().push(it.next().ok_or("No escaped character")?),
            '\'' => {
                let w = word.get_or_insert_default();
                loop {
                    match it.next().ok_or("No closing quotation")? {
                        '\'' => break,
                        x => w.push(x),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match it.next().ok_or("No closing quotation")? {
                        '"' => break,
                        '\\' => {
                            let x = it.next().ok_or("No escaped character")?;
                            if x != '"' && x != '\\' {
                                w.push('\\');
                            }
                            w.push(x);
                        }
                        x => w.push(x),
                    }
                }
            }
            x => word.get_or_insert_default().push(x),
        }
    }
    words.extend(word);
    Ok(words)
}

/// `(tag, i1, i2, j1, j2)`; tag `e`qual, `r`eplace, `d`elete, `i`nsert.
type Op = (char, usize, usize, usize, usize);

/// `SequenceMatcher(None, a, b).get_opcodes()`.
fn opcodes(a: &[&str], b: &[&str]) -> Vec<Op> {
    let mut b2j: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, line) in b.iter().enumerate() {
        b2j.entry(line).or_default().push(j);
    }
    if b.len() >= 200 {
        let ntest = b.len() / 100 + 1;
        b2j.retain(|_, v| v.len() <= ntest);
    }
    let longest = |alo: usize, ahi: usize, blo: usize, bhi: usize| {
        let (mut bi, mut bj, mut size) = (alo, blo, 0);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut new = HashMap::new();
            for &j in a.get(i).and_then(|x| b2j.get(x)).map_or(&[][..], Vec::as_slice) {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                let k = j.checked_sub(1).and_then(|p| j2len.get(&p)).copied().unwrap_or(0) + 1;
                new.insert(j, k);
                if k > size {
                    (bi, bj, size) = (i + 1 - k, j + 1 - k, k);
                }
            }
            j2len = new;
        }
        while bi > alo && bj > blo && a.get(bi - 1) == b.get(bj - 1) {
            (bi, bj, size) = (bi - 1, bj - 1, size + 1);
        }
        while bi + size < ahi && bj + size < bhi && a.get(bi + size) == b.get(bj + size) {
            size += 1;
        }
        (bi, bj, size)
    };
    let mut blocks = Vec::new();
    let mut queue = vec![(0, a.len(), 0, b.len())];
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = longest(alo, ahi, blo, bhi);
        if k > 0 {
            blocks.push((i, j, k));
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    blocks.sort_unstable();
    let mut merged: Vec<(usize, usize, usize)> = Vec::new();
    for (i, j, k) in blocks {
        match merged.last_mut() {
            Some(last) if last.0 + last.2 == i && last.1 + last.2 == j => last.2 += k,
            _ => merged.push((i, j, k)),
        }
    }
    merged.push((a.len(), b.len(), 0));
    let mut ops = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (ai, bj, size) in merged {
        let tag = match (i < ai, j < bj) {
            (true, true) => Some('r'),
            (true, false) => Some('d'),
            (false, true) => Some('i'),
            (false, false) => None,
        };
        if let Some(t) = tag {
            ops.push((t, i, ai, j, bj));
        }
        (i, j) = (ai + size, bj + size);
        if size > 0 {
            ops.push(('e', ai, i, bj, j));
        }
    }
    ops
}

/// `difflib.unified_diff(a, b, "A", "B", lineterm="", n=1)`.
fn unified(a: &[&str], b: &[&str]) -> Vec<String> {
    const N: usize = 1;
    let mut codes = opcodes(a, b);
    if codes.is_empty() {
        codes.push(('e', 0, 1, 0, 1));
    }
    if let Some(c) = codes.first_mut().filter(|c| c.0 == 'e') {
        (c.1, c.3) = (c.1.max(c.2.saturating_sub(N)), c.3.max(c.4.saturating_sub(N)));
    }
    if let Some(c) = codes.last_mut().filter(|c| c.0 == 'e') {
        (c.2, c.4) = (c.2.min(c.1 + N), c.4.min(c.3 + N));
    }
    let mut groups: Vec<Vec<Op>> = Vec::new();
    let mut group = Vec::new();
    for (tag, mut i1, i2, mut j1, j2) in codes {
        if tag == 'e' && i2 - i1 > 2 * N {
            group.push((tag, i1, i2.min(i1 + N), j1, j2.min(j1 + N)));
            groups.push(std::mem::take(&mut group));
            (i1, j1) = (i1.max(i2 - N), j1.max(j2.saturating_sub(N)));
        }
        group.push((tag, i1, i2, j1, j2));
    }
    if !(group.is_empty() || (group.len() == 1 && group.first().is_some_and(|g| g.0 == 'e'))) {
        groups.push(group);
    }
    let range = |start: usize, stop: usize| match stop - start {
        1 => format!("{}", start + 1),
        0 => format!("{start},0"),
        n => format!("{},{n}", start + 1),
    };
    let mut lines = Vec::new();
    for g in &groups {
        let (Some(first), Some(last)) = (g.first(), g.last()) else { continue };
        if lines.is_empty() {
            lines.extend(["--- A".to_owned(), "+++ B".to_owned()]);
        }
        lines.push(format!("@@ -{} +{} @@", range(first.1, last.2), range(first.3, last.4)));
        for &(tag, i1, i2, j1, j2) in g {
            let old = a.get(i1..i2).unwrap_or(&[]);
            if tag == 'e' {
                lines.extend(old.iter().map(|l| format!(" {l}")));
                continue;
            }
            if tag != 'i' {
                lines.extend(old.iter().map(|l| format!("-{l}")));
            }
            if tag != 'd' {
                lines.extend(b.get(j1..j2).unwrap_or(&[]).iter().map(|l| format!("+{l}")));
            }
        }
    }
    lines
}

// ---- golden-diff ----

/// A JSON list or a shell-style string.
pub(crate) fn parse_cmd(s: &str) -> Result<Vec<String>, String> {
    let s = text::strip(s);
    if s.starts_with('[') {
        let v = pyjson::loads(s).map_err(|e| json_error(s).unwrap_or(e.msg))?;
        let list = v.as_array().filter(|l| !l.is_empty());
        let strings = list.and_then(|l| l.iter().map(|x| x.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>());
        return strings.ok_or_else(|| "not a list of strings".to_owned());
    }
    let words = shlex_split(s).map_err(str::to_owned)?;
    if words.is_empty() {
        return Err("empty command".to_owned());
    }
    Ok(words)
}

/// `(exit code or None for the time limit, stdout)`; `Err` = the `OSError` text.
fn run_one(command: &[String], path: &str, stdin_mode: bool, timeout: f64) -> Result<(Option<i64>, Vec<u8>), String> {
    let mut argv = command.to_vec();
    let stdin = if stdin_mode {
        Stdio::from(std::fs::File::open(path).map_err(|e| os_error_text(&e, path))?)
    } else {
        argv.push(path.to_owned());
        Stdio::null()
    };
    let program = argv.first().map_or("", String::as_str);
    run_piped(&argv, None, &[], Some(stdin), false, timeout).map_err(|e| spawn_error_text(&e, program))
}

/// `\r\n` -> `\n`; with `trim` no blanks at the end of a line and one line feed at the end of the output.
fn normalize(data: &[u8], trim: bool) -> Vec<u8> {
    let data = lf(data);
    if !trim {
        return data;
    }
    let mut out = match std::str::from_utf8(&data) {
        Ok(s) => s.split('\n').map(text::rstrip).collect::<Vec<_>>().join("\n").into_bytes(),
        Err(_) => data.split(|b| *b == b'\n').map(<[u8]>::trim_ascii_end).collect::<Vec<_>>().join(&b'\n'),
    };
    while out.last() == Some(&b'\n') {
        out.pop();
    }
    out.push(b'\n');
    out
}

struct Row {
    input: String,
    same: bool,
    a: Option<i64>,
    b: Option<i64>,
    diff: Vec<String>,
}

/// `exit_a` in `%s` and in JSON: a number or the word `timeout`.
fn code_value(c: Option<i64>) -> Value {
    c.map_or_else(|| Value::from("timeout"), Value::from)
}

fn code_text(c: Option<i64>) -> String {
    c.map_or_else(|| "timeout".to_owned(), |n| n.to_string())
}

/// `q code golden-diff --inputs DIR --cmd-a CMD --cmd-b CMD …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let timeout = float_opt(&a, PROG, "timeout", 60.0)?;
    let inputs = required(&a, PROG, "inputs")?;
    let (raw_a, raw_b) = (required(&a, PROG, "cmd-a")?, required(&a, PROG, "cmd-b")?);
    let both = parse_cmd(raw_a).and_then(|x| Ok((x, parse_cmd(raw_b)?)));
    let (cmd_a, cmd_b) = match both {
        Ok(v) => v,
        Err(why) => {
            return Ok(usage_error(
                &format!("cannot read a command ({why})"),
                "give a JSON list such as [\"python\",\"port.py\"] or a quoted string",
            ));
        }
    };
    if !Path::new(inputs).is_dir() {
        return Ok(usage_error(
            &format!("{inputs} is not a folder"),
            "pass the folder of golden inputs with --inputs",
        ));
    }
    let pattern = a.value("glob").unwrap_or("*");
    let mut files: Vec<String> = std::fs::read_dir(inputs)?
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| glob::fnmatch(n, pattern))
        .collect();
    files.sort();
    if files.is_empty() {
        return Ok(usage_error(
            &format!("no input files match {} in {inputs}", text::repr(pattern)),
            "add input files or change --glob",
        ));
    }
    let report = a.value("report").filter(|r| !r.is_empty());
    if let Some(r) = report.filter(|r| Path::new(r).exists()) {
        return Ok(usage_error(&format!("{r} already exists"), "choose a new --report file name"));
    }
    let mode = a.value("mode").unwrap_or("arg");
    if !a.flag("apply") {
        out::line(&format!("DRY RUN: {} input files in {inputs}, mode {mode}", files.len()));
        out::line(&format!("  A: {}\n  B: {}", list_json(&cmd_a), list_json(&cmd_b)));
        out::line("Next: add --apply to run both commands on every file (trusted commands only).");
        return Ok(0);
    }
    let trim = a.flag("trim");
    let mut rows = Vec::new();
    let mut full = Vec::new();
    for name in files {
        let path = Path::new(inputs).join(&name).to_string_lossy().into_owned();
        let pair = run_one(&cmd_a, &path, mode == "stdin", timeout)
            .and_then(|x| Ok((x, run_one(&cmd_b, &path, mode == "stdin", timeout)?)));
        let ((code_a, out_a), (code_b, out_b)) = match pair {
            Ok(v) => v,
            Err(why) => {
                return Ok(usage_error(&format!("cannot start a command: {why}"), "check the program name or path"));
            }
        };
        let (out_a, out_b) = (normalize(&out_a, trim), normalize(&out_b, trim));
        let same = code_a == code_b && out_a == out_b;
        let mut diff = Vec::new();
        if !same {
            let (show_a, show_b) = (readable(out_a.clone()), readable(out_b.clone()));
            diff = unified(&text::splitlines(&show_a, false), &text::splitlines(&show_b, false));
            if out_a != out_b && [&out_a, &out_b].iter().any(|o| std::str::from_utf8(o).is_err()) {
                diff.insert(0, "not valid UTF-8: compared as bytes".to_owned());
            }
            if code_a != code_b {
                diff.insert(0, format!("exit code A={} B={}", code_text(code_a), code_text(code_b)));
            }
            full.push(format!("== {name}\n{}", diff.join("\n")));
        }
        diff.truncate(SHOW_LINES);
        rows.push(Row { input: name, same, a: code_a, b: code_b, diff });
    }
    let different: Vec<&Row> = rows.iter().filter(|r| !r.same).collect();
    if let Some(path) = report {
        // A file that cannot be created ended the script with a traceback (exit 1).
        let body = full.join("\n") + if full.is_empty() { "" } else { "\n" };
        write_new(path, &body).map_err(|e| QErr::failed(os_error_text(&e, path)))?;
    }
    let verdict = if different.is_empty() { "PASS" } else { "FAIL" };
    if a.flag("json") {
        let list: Vec<Value> = rows
            .iter()
            .map(|r| {
                obj! {
                    "input" => r.input.as_str(), "same" => r.same, "exit_a" => code_value(r.a),
                    "exit_b" => code_value(r.b), "diff" => r.diff.clone()
                }
            })
            .collect();
        let v = obj! {
            "result" => verdict, "total" => rows.len(), "different" => different.len(), "rows" => Value::Array(list)
        };
        out::line(&cap(&pyjson::dumps(&v, pyjson::Opts::default()), "--report FILE"));
    } else {
        out::line(&format!("{verdict}: {} of {} inputs differ", different.len(), rows.len()));
        for r in different.iter().take(SHOW_FILES) {
            out::line(&format!("--- {}", r.input));
            out::line(&r.diff.join("\n"));
        }
        if different.len() > SHOW_FILES {
            out::line(&format!("... {} more; use --report FILE for the full diff", different.len() - SHOW_FILES));
        }
        if !different.is_empty() {
            out::line(
                "Fix: make the port produce the same output as the source for these inputs, or record why the difference is intended.",
            );
        }
        if let Some(path) = report {
            out::line(&format!("Report file: {path}"));
        }
    }
    Ok(i32::from(!different.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shlex_like_python() {
        assert_eq!(
            shlex_split(r#"a "b c" 'd\e' f\ g "h\i\"" """#),
            Ok(vec!["a".into(), "b c".into(), "d\\e".into(), "f g".into(), "h\\i\"".into(), String::new()])
        );
        assert_eq!(shlex_split("'x"), Err("No closing quotation"));
    }

    #[test]
    fn outputs_are_compared_as_bytes() {
        assert_ne!(normalize(b"\x82\xa0\r\n", true), normalize(b"\x82\xa2\n", true), "two letters of cp932");
        assert_eq!(normalize(b"\x82\xa0 \t\r\n\n\n", true), b"\x82\xa0\n");
        assert_eq!(normalize("a\u{3000}\r\nb".as_bytes(), true), b"a\nb\n");
        assert_eq!(normalize(b"a \r\nb\r", false), b"a \nb\r");
    }

    #[cfg(unix)]
    #[test]
    fn a_difference_in_another_code_page_fails() {
        let lab = crate::testing::Lab::new(&[("in/1.txt", "x")]);
        let inputs = lab.path().join("in").to_string_lossy().into_owned();
        let cmd = |bytes: &str| format!(r#"["sh", "-c", "printf '{bytes}'"]"#);
        let (a, b) = (cmd(r"\\202\\240"), cmd(r"\\202\\242"));
        let argv = ["--inputs", &inputs, "--cmd-a", &a, "--cmd-b", &b, "--apply"].map(str::to_owned);
        let (o, _, c) = crate::testing::capture(|| qlib::err::finish(main(&argv)));
        assert!(c == 1 && o.starts_with("FAIL: 1 of 1") && o.contains("not valid UTF-8: compared as bytes"), "{o}");
    }

    #[test]
    fn unified_like_difflib() {
        let d = unified(&["a", "b", "c", "d", "e"], &["a", "x", "c", "d", "e", "f"]);
        assert_eq!(d, ["--- A", "+++ B", "@@ -1,3 +1,3 @@", " a", "-b", "+x", " c", "@@ -5 +5,2 @@", " e", "+f"]);
        assert!(unified(&[], &[]).is_empty());
        assert_eq!(unified(&["x"], &[]), ["--- A", "+++ B", "@@ -1 +0,0 @@", "-x"]);
    }
}
