//! Port of plugins/q-code/skills/script/scripts/script_skeleton.py @de1f4c9bbabd (RS-12).
//!
//! `new` writes a Python script that follows the script contract (the template files in `script_skeleton/`
//! are the Python constants, byte for byte); `check` reads a script against it (`pysrc` stands in for `ast`).
//! The contract is `CONTRACT`: the 7 points of `plugins/q-code/skills/script/SKILL.md`, in that order.

use crate::shortcuts::{fill, head, os_strerror, write_new};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{StaticRe, flags};
use qlib::{obj, out, re_static, text};
use std::io::ErrorKind;
use std::path::Path;

mod pysrc;

const OUTPUT_CAP: usize = 30000;

// T-2: Python's `$` also matches before a final newline.
re_static!(NAME_RX, r"^[a-z][a-z0-9_]*\.py$", flags::PY_DOLLAR);
re_static!(MORE_HINT, r"\bmore\b.{0,20}\b(line|item|result|row)|\{[a-z_]*\}\s+more\b", flags::I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&NAME_RX, &MORE_HINT]
}

/// The points of the skill text, shorter; `--ui` is an option of the skeleton, not a point.
const CONTRACT: [&str; 7] = [
    "summary line first; at most 40 lines or 4 KB on screen, the full result in a file (--full FILE)",
    "--json for output another program reads",
    "exit code 0 = pass, 1 = check failed, 2 = the command or input cannot be used; no option loosens a result",
    "each error names the rule that failed and how to fix it (Fix: ...)",
    "a command that writes or deletes is a dry run by default, --apply does it; never overwrites a file silently",
    "when output is cut, print the exact command that gets the rest",
    "never more than 30,000 characters in one run",
];

/// `q code script-skeleton --help`.
fn help() -> String {
    let mut s = "usage: q code script-skeleton [-h] {new,check} ...\n\n\
        Start a script that follows the script contract, or check one.\n\n\
        \x20 new NAME.py --kind read|write [--out DIR] [--apply] [--json] [--ui en|vi]\n\
        \x20 check SCRIPT.py [--full FILE] [--json] [--ui en|vi]\n\n\
        The contract (7 points):\n"
        .to_owned();
    for (i, point) in CONTRACT.iter().enumerate() {
        s.push_str(&format!("  {}. {point}\n", i + 1));
    }
    s + "\n--ui sets the message language (default en); it is an option, not a point of the contract.\n\
        check reads Python only, rules C1 to C6 (C6 is a warning); check the rest of the points by hand."
}

const NEW: Spec = Spec::new(
    "q code script-skeleton new",
    &[
        Opt::flag("json"),
        Opt::value("ui").choices(&["en", "vi"]),
        Opt::value("kind").choices(&["read", "write"]),
        Opt::value("out"),
        Opt::flag("apply"),
    ],
    &[Pos::one("NAME.py")],
);
const CHECK: Spec = Spec::new(
    "q code script-skeleton check",
    &[Opt::flag("json"), Opt::value("ui").choices(&["en", "vi"]), Opt::value("full")],
    &[Pos::one("SCRIPT.py")],
);

/// `(en, vi)` of each message.
type Msg = (&'static str, &'static str);

const DRY_RUN: Msg = (
    "script_skeleton: dry run; would write {path} ({n} lines). To write: {cmd}",
    "script_skeleton: chạy thử; sẽ ghi {path} ({n} dòng). Để ghi: {cmd}",
);
const WRITTEN: Msg =
    ("script_skeleton: wrote {path} ({n} lines)", "script_skeleton: đã ghi {path} ({n} dòng)");
const SUMMARY: Msg = (
    "script_skeleton check: {result}; {failed} of 5 rule(s) failed; {warn}; {path}",
    "script_skeleton check: {result}; {failed} trên 5 quy tắc không đạt; {warn}; {path}",
);
const WARN_ONE: Msg = ("1 warning", "1 cảnh báo");
const WARN_MANY: Msg = ("{n} warnings", "{n} cảnh báo");
const PASS_LINE: Msg = ("PASS {id} {name}", "ĐẠT {id} {name}");
/// `(id, name, line when not passed)` per rule.
const RULES: [(&str, Msg, Msg); 6] = [
    (
        "C1",
        ("output cap", "giới hạn output"),
        (
            "FAIL C1 output cap: no OUTPUT_CAP or 30000 limit on printed output. Fix: define OUTPUT_CAP = 30000 and cut printed output and --json items to it",
            "LỖI C1 giới hạn output: không có OUTPUT_CAP hay giới hạn 30000 cho output. Sửa: khai báo OUTPUT_CAP = 30000 và cắt output cùng mục --json theo mức đó",
        ),
    ),
    (
        "C2",
        ("--json", "--json"),
        (
            "FAIL C2 --json: no --json option. Fix: add a --json option that prints one JSON object capped at OUTPUT_CAP",
            "LỖI C2 --json: thiếu tuỳ chọn --json. Sửa: thêm --json in một đối tượng JSON, cắt ở OUTPUT_CAP",
        ),
    ),
    (
        "C3",
        ("exit code", "mã thoát"),
        (
            "FAIL C3 exit code: no non-zero exit path. Fix: exit 1 when the check fails and 2 when the input is unusable (sys.exit(code))",
            "LỖI C3 mã thoát: không có đường thoát khác 0. Sửa: thoát 1 khi kiểm tra không đạt và 2 khi đầu vào không dùng được (sys.exit(code))",
        ),
    ),
    (
        "C4",
        ("Fix: hint", "gợi ý Fix:"),
        (
            "FAIL C4 Fix: hint: no message contains the text for the fix. Fix: end every error message with \"Fix: <what to do>\"",
            "LỖI C4 gợi ý Fix:: không thông báo nào có chữ chỉ cách sửa. Sửa: kết thúc mỗi thông báo lỗi bằng \"Fix: <việc cần làm>\"",
        ),
    ),
    (
        "C5",
        ("dry run", "chạy thử"),
        (
            "FAIL C5 dry run: the script writes or deletes files but has no --dry-run or --apply option. Fix: make writing a dry run by default and write only with --apply",
            "LỖI C5 chạy thử: script ghi hoặc xoá file nhưng không có --dry-run hay --apply. Sửa: mặc định chỉ chạy thử, chỉ ghi khi có --apply",
        ),
    ),
    (
        "C6",
        ("--full / more", "--full / more"),
        (
            "WARN C6 --full / more: no --full option and no \"more\" hint. Fix (optional): add --full FILE and print \"... N more line(s). All of them: <command>\" when output is cut",
            "CẢNH BÁO C6 --full / more: không có --full và không có gợi ý \"more\". Sửa (tuỳ chọn): thêm --full FILE và in \"... N more line(s). All of them: <lệnh>\" khi output bị cắt",
        ),
    ),
];
const FULL_WRITTEN: Msg = ("full report: {path}", "báo cáo đầy đủ: {path}");
const ERR_NAME: Msg = (
    "script_skeleton: NAME {name} is not allowed (rule: NAME matches ^[a-z][a-z0-9_]*\\.py$). Fix: use a name such as order_check.py",
    "script_skeleton: NAME {name} không được dùng (quy tắc: NAME khớp ^[a-z][a-z0-9_]*\\.py$). Sửa: dùng tên như order_check.py",
);
const ERR_EXISTS: Msg = (
    "script_skeleton: {path} already exists (rule: never overwrite a file); nothing was written. Fix: give a new NAME or --out folder",
    "script_skeleton: {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt NAME hoặc thư mục --out khác",
);
const ERR_WRITE: Msg = (
    "script_skeleton: cannot write {path}: {why} (rule: the target must be writable). Fix: give an --out folder you can write to",
    "script_skeleton: không ghi được {path}: {why} (quy tắc: đích phải ghi được). Sửa: đưa thư mục --out có quyền ghi",
);
const ERR_NOT_PY: Msg = (
    "script_skeleton: {path} is not a Python file (rule: check reads .py only). Fix: check other languages by hand against the 7 contract points",
    "script_skeleton: {path} không phải file Python (quy tắc: check chỉ đọc .py). Sửa: kiểm ngôn ngữ khác bằng tay theo 7 điểm của hợp đồng",
);
const ERR_READ: Msg = (
    "script_skeleton: cannot read {path}: {why} (rule: the script must be readable). Fix: give an existing readable .py file",
    "script_skeleton: không đọc được {path}: {why} (quy tắc: script phải đọc được). Sửa: đưa file .py có thật và đọc được",
);
const ERR_SYNTAX: Msg = (
    "script_skeleton: {path} has a syntax error at line {line}: {why} (rule: check needs valid Python). Fix: correct the syntax, or check other languages by hand against the 7 contract points",
    "script_skeleton: {path} lỗi cú pháp ở dòng {line}: {why} (quy tắc: check cần Python hợp lệ). Sửa: sửa cú pháp, hoặc kiểm ngôn ngữ khác bằng tay theo 7 điểm của hợp đồng",
);
const ERR_FULL_EXISTS: Msg = (
    "script_skeleton: --full {path} already exists (rule: never overwrite a file); nothing was written. Fix: give a new file name",
    "script_skeleton: --full {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt tên file mới",
);

/// The language of `--ui`.
#[derive(Clone, Copy)]
struct Ui(bool);

impl Ui {
    fn of(a: &Args) -> Ui {
        Ui(a.value("ui") == Some("vi"))
    }
    fn pick(self, m: Msg) -> &'static str {
        if self.0 { m.1 } else { m.0 }
    }
    fn say(self, m: Msg, values: &[(&str, &str)]) -> String {
        fill(self.pick(m), values)
    }
    /// An error line on stderr, exit 2.
    fn fail(self, m: Msg, values: &[(&str, &str)]) -> i32 {
        out::err_line(&self.say(m, values));
        2
    }
}

/// The skeleton for `name` (like `order_check.py`) and kind read|write.
fn render(name: &str, write: bool) -> String {
    let stem: String = name.chars().take(name.chars().count().saturating_sub(3)).collect();
    let parts = [
        ("USAGE_W", include_str!("script_skeleton/w_usage.txt")),
        ("DOC_W", include_str!("script_skeleton/w_doc.txt")),
        ("MSG_W_EN", include_str!("script_skeleton/w_msg_en.txt")),
        ("MSG_W_VI", include_str!("script_skeleton/w_msg_vi.txt")),
        ("ARG_W", include_str!("script_skeleton/w_arg.txt")),
        ("PRE_W", include_str!("script_skeleton/w_pre.txt")),
        ("APPLY_W", include_str!("script_skeleton/w_apply.txt")),
    ];
    let mut s = include_str!("script_skeleton/template.txt").to_owned();
    for (key, value) in parts {
        let mark = format!("@@{key}@@");
        s = if key == "USAGE_W" {
            s.replace(&mark, if write { value } else { "" })
        } else if write {
            s.replace(&format!("{mark}\n"), &format!("{value}\n"))
        } else {
            s.replace(&format!("{mark}\n"), "")
        };
    }
    s.replace("@@NAME@@", name).replace("@@STEM@@", &stem)
}

/// `os.path.join(out, name)` with `/`, a leading `./` dropped.
fn target_path(folder: &str, name: &str) -> String {
    let drive_only = cfg!(windows) && folder.len() == 2 && folder.ends_with(':');
    let sep = if folder.ends_with(['/', '\\']) || drive_only { "" } else { "/" };
    let t = format!("{folder}{sep}{name}");
    let t = if cfg!(windows) { t.replace('\\', "/") } else { t };
    t.strip_prefix("./").map(str::to_owned).unwrap_or(t)
}

fn cmd_new(a: &Args) -> Result<i32, QErr> {
    let ui = Ui::of(a);
    let Some(kind) = a.value("kind") else {
        return Err(QErr::usage("q code script-skeleton new: the following arguments are required: --kind"));
    };
    let name = a.pos("NAME.py").unwrap_or_default();
    if !NAME_RX.get().is_some_and(|r| r.match_start(name).is_some()) {
        return Ok(ui.fail(ERR_NAME, &[("name", name)]));
    }
    let out_opt = a.value("out").filter(|o| !o.is_empty());
    let folder = out_opt.unwrap_or(".");
    let target = target_path(folder, name);
    if Path::new(&target).exists() {
        return Ok(ui.fail(ERR_EXISTS, &[("path", &target)]));
    }
    let body = render(name, kind == "write");
    let count = text::splitlines(&body, false).len().to_string();
    let apply = a.flag("apply");
    let line = if apply {
        let dir = Path::new(folder);
        let written = match dir.is_dir() {
            true => Ok(()),
            false if dir.exists() => Err(std::io::Error::from(ErrorKind::AlreadyExists)),
            false => std::fs::create_dir_all(dir),
        }
        .and_then(|()| write_new(&target, &body));
        if let Err(e) = written {
            return Ok(match e.kind() {
                ErrorKind::AlreadyExists => ui.fail(ERR_EXISTS, &[("path", &target)]),
                _ => ui.fail(ERR_WRITE, &[("path", &target), ("why", &os_strerror(&e))]),
            });
        }
        ui.say(WRITTEN, &[("path", &target), ("n", &count)])
    } else {
        let out_part = out_opt.map(|o| format!(" --out {o}")).unwrap_or_default();
        let cmd = format!("q code script-skeleton new {name} --kind {kind}{out_part} --apply");
        ui.say(DRY_RUN, &[("path", &target), ("n", &count), ("cmd", &cmd)])
    };
    if a.flag("json") {
        let report = obj! {
            "summary" => line.as_str(), "result" => "PASS", "written" => apply, "path" => target.as_str(),
            "lines" => text::splitlines(&body, false).len(), "truncated" => false
        };
        out::line(head(&pyjson::dumps(&report, Opts::utf8()), OUTPUT_CAP));
    } else {
        out::line(head(&line, OUTPUT_CAP));
    }
    Ok(0)
}

/// `(passed, warning only)` per rule, in the order of `RULES`.
fn run_rules(source: &str) -> Result<[bool; 6], pysrc::SyntaxErr> {
    let facts = pysrc::analyse(source)?;
    let has = |flag: &str| facts.consts.iter().any(|c| c == flag);
    let only_report = !facts.writes.is_empty()
        && facts.writes.iter().all(|m| !m.is_empty() && m.contains('x'))
        && has("--full");
    Ok([
        ["OUTPUT_CAP", "30000", "30_000"].iter().any(|t| source.contains(t)),
        has("--json"),
        facts.nonzero_exit,
        facts.consts.iter().any(|c| c.contains("Fix:")),
        facts.writes.is_empty() || only_report || has("--dry-run") || has("--apply"),
        has("--full") || facts.consts.iter().any(|c| MORE_HINT.get().is_some_and(|r| r.is_match(c))),
    ])
}

fn cmd_check(a: &Args) -> i32 {
    let ui = Ui::of(a);
    let path = a.pos("SCRIPT.py").unwrap_or_default();
    if !path.to_lowercase().ends_with(".py") {
        return ui.fail(ERR_NOT_PY, &[("path", path)]);
    }
    let full = a.value("full").filter(|f| !f.is_empty());
    if let Some(f) = full.filter(|f| Path::new(f).exists()) {
        return ui.fail(ERR_FULL_EXISTS, &[("path", f)]);
    }
    let source = match std::fs::read(path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return ui.fail(ERR_READ, &[("path", path), ("why", &os_strerror(&e))]),
    };
    let passed = match run_rules(&source) {
        Ok(r) => r,
        Err(e) => return ui.fail(ERR_SYNTAX, &[("path", path), ("line", &e.line.to_string()), ("why", &e.msg)]),
    };
    // C6 is a warning, the others fail.
    let failed = passed.iter().take(5).filter(|p| !**p).count();
    let warns = usize::from(passed.last() == Some(&false));
    let result = if failed > 0 { "FAIL" } else { "PASS" };
    let warn_text = if warns == 1 {
        ui.pick(WARN_ONE).to_owned()
    } else {
        ui.say(WARN_MANY, &[("n", &warns.to_string())])
    };
    let posix = path.replace('\\', "/");
    let summary = ui.say(
        SUMMARY,
        &[("result", result), ("failed", &failed.to_string()), ("warn", &warn_text), ("path", &posix)],
    );
    let mut lines = vec![summary.clone()];
    let mut detail = Vec::new();
    for ((id, name, bad), ok) in RULES.iter().zip(passed) {
        let status = match ok {
            true => "PASS",
            false if *id == "C6" => "WARN",
            false => "FAIL",
        };
        let msg = if ok {
            ui.say(PASS_LINE, &[("id", id), ("name", ui.pick(*name))])
        } else {
            ui.pick(*bad).to_owned()
        };
        detail.push(obj! {"id" => *id, "status" => status, "message" => msg.as_str()});
        lines.push(msg);
    }
    let mut report = obj! {
        "summary" => summary, "result" => result, "failed" => failed, "warnings" => warns,
        "rules" => Value::Array(detail)
    };
    let json = a.flag("json");
    let joined = lines.join("\n");
    if let Some(f) = full {
        let body = if json { pyjson::dumps(&report, Opts::utf8().indent(1)) } else { joined.clone() } + "\n";
        if let Err(e) = write_new(f, &body) {
            return match e.kind() {
                ErrorKind::AlreadyExists => ui.fail(ERR_FULL_EXISTS, &[("path", f)]),
                _ => ui.fail(ERR_WRITE, &[("path", f), ("why", &os_strerror(&e))]),
            };
        }
    }
    if json {
        if let Some(o) = report.as_object_mut() {
            o.insert("truncated".into(), Value::Bool(false));
        }
        out::line(head(&pyjson::dumps(&report, Opts::utf8()), OUTPUT_CAP));
    } else {
        out::line(head(&joined, OUTPUT_CAP));
        if let Some(f) = full {
            out::line(&ui.say(FULL_WRITTEN, &[("path", f)]));
        }
    }
    i32::from(failed > 0)
}

/// `q code script-skeleton new|check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let rest = argv.get(1..).unwrap_or(&[]);
    match argv.first().map(String::as_str) {
        Some("new") => match args::parse(&NEW, rest)? {
            Some(a) => cmd_new(&a),
            None => Ok(0),
        },
        Some("check") => Ok(match args::parse(&CHECK, rest)? {
            Some(a) => cmd_check(&a),
            None => 0,
        }),
        Some("-h" | "--help") => {
            out::line(&help());
            Ok(0)
        }
        Some(w) => Err(QErr::usage(format!(
            "q code script-skeleton: argument cmd: invalid choice: {} (choose from 'new', 'check')",
            text::repr(w)
        ))),
        None => Err(QErr::usage("q code script-skeleton: the following arguments are required: cmd")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn the_contract_is_the_one_of_the_skill() {
        let skill = include_str!("../../../../plugins/q-code/skills/script/SKILL.md");
        let point = |i: usize| skill.lines().find(|l| l.starts_with(&format!("{i}. "))).unwrap();
        let words = ["Summary line first", "--json", "Exit code 0", "Fix: ", "--apply", "the exact command that gets the rest", "30,000"];
        let (h, _, c) = crate::testing::capture(|| qlib::err::finish(main(&["--help".to_owned()])));
        assert_eq!(c, 0);
        for (i, (w, p)) in words.iter().zip(CONTRACT).enumerate() {
            assert!(point(i + 1).contains(w), "point {} of the skill", i + 1);
            assert!(p.to_lowercase().contains(&w.to_lowercase()) && !p.contains("--ui"), "point {}", i + 1);
            assert!(h.contains(&format!("\n  {}. {p}\n", i + 1)), "{h}");
        }
    }

    #[test]
    fn skeletons_pass_their_own_check() {
        for (write, lines) in [(false, 200), (true, 228)] {
            let s = render("gen_x.py", write);
            assert_eq!(text::splitlines(&s, false).len(), lines);
            assert!(!s.contains("@@") && !s.contains('\r'));
            assert_eq!(run_rules(&s), Ok([true; 6]));
        }
    }

    #[test]
    fn rules_read_calls_and_docstrings() {
        let rules = |s: &str| run_rules(s).unwrap_or([false; 6]);
        assert!(!rules("\"--json Fix:\"\ndef f():\n    '''--json'''\n")[1]);
        assert!(rules("add('--' 'json')")[1]);
        assert!(!rules("sys.exit(0)\nexit()\nsys.exit(None)")[2]);
        assert!(rules("raise SystemExit(main())")[2]);
        assert!(!rules("open(p, 'w')")[4]);
        assert!(rules("open(p, 'x'); a('--full')")[4]);
        assert!(!rules("x = f\"{os.remove(p)}\"")[4]);
        assert!(rules("print(f'{n} more lines')")[5]);
    }

    #[test]
    fn syntax_errors_are_the_certain_ones() {
        let e = |s: &str| pysrc::analyse(s).err().map(|e| (e.line, e.msg));
        assert_eq!(e("def broken(:\n    pass\n"), Some((1, "invalid syntax".into())));
        assert_eq!(e("x = (1,\n"), Some((1, "'(' was never closed".into())));
        assert_eq!(e("if x\n    y\n"), Some((1, "expected ':'".into())));
        for bad in ["x = = 1\n", "return = 1\n", "1 = x\n", "if x = 1:\n    pass\n", "import\n", "from x\n"] {
            assert!(e(bad).is_some(), "{bad}");
        }
        assert_eq!(e("  x = 1\ny\n    z\n  w\n").map(|x| x.0), Some(1));
        assert_eq!(e("x = {1:2\nz = 1\n"), Some((1, "'{' was never closed".into())));
        assert_eq!(e("def f():\nx = 1\n"), Some((2, "expected an indented block after function definition on line 1".into())));
        assert_eq!(e("import os\n\nmatch xs:\n    case 1:\n        pass\nz = lambda q: q\n"), None);
    }
}
