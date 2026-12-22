//! `q code lang-scan --lint`: the lints that the rules of a pack name, run with the project's own tools, each message
//! turned into a rule code. Runs project code (build scripts), so only after `--apply`.

use crate::go_check::{env_refs, go_env, run_piped, spawn_error_text};
use crate::lang_detect::{self, find_program};
use crate::pack::Rule;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::{fs, re_static, text};
use std::path::{Path, PathBuf};

re_static!(TIDY_LINE, r"^(.+?):(\d+):\d+: (?:warning|error): .*\[([\w.,-]+)\]$");
re_static!(POSITION, r"^(.+?):(\d+)(?::\d+)?$");

/// `--offline` is an option of cargo: without this, rustup downloads the toolchain that `rust-toolchain.toml` names.
pub(crate) const RUST_ENV: [(&str, &str); 1] = [("RUSTUP_AUTO_INSTALL", "0")];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&TIDY_LINE, &POSITION]
}

/// One message of a lint tool that belongs to a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub code: &'static str,
    pub path: PathBuf,
    pub line: usize,
    /// `clippy:unwrap_used`.
    pub how: String,
}

/// The command to run and the folder to run it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// Whose output it is: `cargo`, `go`, `staticcheck` or `clang-tidy`, whatever path `argv` names.
    pub tool: &'static str,
    pub argv: Vec<String>,
    pub cwd: PathBuf,
}

/// What the command line names.
pub struct Setup<'a> {
    pub root: &'a Path,
    pub program: Option<&'a str>,
    /// Full path of staticcheck; `None` = the one on PATH, when there is one.
    pub staticcheck: Option<&'a str>,
    pub build_dir: Option<&'a str>,
    /// The C++ source files to check.
    pub files: Vec<PathBuf>,
}

/// `-W clippy::x …` for the rules.
pub fn clippy_flags(rules: &[&Rule], rustc: bool) -> Vec<String> {
    let clippy = rules.iter().flat_map(|r| r.checks("clippy")).map(|n| format!("clippy::{n}"));
    let plain = rules.iter().flat_map(|r| r.checks("rustc")).filter(|_| rustc).map(str::to_owned);
    let mut names: Vec<String> = clippy.chain(plain).collect();
    names.sort();
    names.dedup();
    names.into_iter().flat_map(|n| ["-W".to_owned(), n]).collect()
}

/// `--checks=` for clang-tidy: only the checks the rules name.
pub fn tidy_checks(rules: &[&Rule]) -> String {
    let names: Vec<&str> = rules.iter().flat_map(|r| r.checks("tidy")).collect();
    format!("--checks=-*,{}", names.join(","))
}

/// The folder that holds `compile_commands.json`: the given one, the project, or the nearest folder below it.
pub fn compile_db(root: &Path, build_dir: Option<&str>) -> Option<PathBuf> {
    let has = |d: &Path| d.join("compile_commands.json").is_file();
    if let Some(b) = build_dir {
        return [root.join(b), PathBuf::from(b)].into_iter().find(|d| has(d));
    }
    let found = lang_detect::detect(root).into_iter().find(|f| f.lang == "cpp")?;
    let db = found.manifests.iter().find(|m| m.ends_with("compile_commands.json"))?;
    root.join(db).parent().map(Path::to_path_buf)
}

/// The lint command, or the reason there is none.
pub fn job(lang: &str, rules: &[&Rule], s: &Setup<'_>) -> Result<Job, String> {
    let manifest = |name: &str| -> Result<PathBuf, String> {
        let found = lang_detect::detect(s.root).into_iter().find(|f| f.lang == lang);
        let first = found.and_then(|f| f.manifests.first().cloned()).ok_or(format!("no {name} under the root folder"))?;
        Ok(s.root.join(first).parent().map_or_else(|| s.root.to_path_buf(), Path::to_path_buf))
    };
    let tool = |default: &str| s.program.unwrap_or(default).to_owned();
    let words = |v: &[&str]| v.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    match lang {
        "rust" => {
            // no --all-targets: the pack rules are about code outside tests
            let mut argv = vec![tool("cargo")];
            argv.extend(words(&["clippy", "--offline", "--workspace", "--message-format=json", "--"]));
            argv.extend(clippy_flags(rules, true));
            Ok(Job { tool: "cargo", argv, cwd: manifest("Cargo.toml")? })
        }
        "go" => {
            let mut argv = vec![tool("go")];
            argv.extend(words(&["vet", "-json", "./..."]));
            Ok(Job { tool: "go", argv, cwd: manifest("go.mod")? })
        }
        _ if lang != "cpp" => Err(format!(
            "--lint has no runner for {lang}: run the project's own tools; `q code rules {lang}` names the checks per rule"
        )),
        _ => {
            let db = compile_db(s.root, s.build_dir)
                .ok_or("no compile_commands.json: pass its folder with --build-dir".to_owned())?;
            if s.files.is_empty() {
                return Err("no C++ source file among the files (clang-tidy reads a header through its source)".to_owned());
            }
            let db = fs::abspath(&db).to_string_lossy().into_owned();
            let mut argv = vec![tool("clang-tidy"), "-p".to_owned(), db, "--quiet".to_owned()];
            argv.extend([tidy_checks(rules), "--header-filter=.*".to_owned()]);
            argv.extend(s.files.iter().map(|f| fs::abspath(f).to_string_lossy().into_owned()));
            Ok(Job { tool: "clang-tidy", argv, cwd: s.root.to_path_buf() })
        }
    }
}

/// staticcheck in the folder of `go vet`, for the checks the rules name; `None` when they name none. `Err` = the tool is
/// not installed, which is no failure: the other lints count without it.
pub fn staticcheck_job(rules: &[&Rule], s: &Setup<'_>, cwd: &Path) -> Option<Result<Job, String>> {
    let mut names: Vec<&str> = rules.iter().flat_map(|r| r.checks("staticcheck")).collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return None;
    }
    if s.staticcheck.is_none() && find_program("staticcheck").is_none() {
        return Some(Err("staticcheck not run: it is not on PATH (optional; pass its full path with --staticcheck)".into()));
    }
    let argv = [s.staticcheck.unwrap_or("staticcheck"), "-checks", &names.join(","), "-f", "json", "./..."];
    Some(Ok(Job { tool: "staticcheck", argv: argv.map(str::to_owned).to_vec(), cwd: cwd.to_path_buf() }))
}

fn rule_for(rules: &[&Rule], kind: &str, name: &str) -> Option<&'static str> {
    rules.iter().find(|r| r.checks(kind).any(|n| n == name)).map(|r| r.code)
}

/// `(messages, compile errors)` of `cargo clippy --message-format=json`.
fn parse_cargo(body: &str, rules: &[&Rule], cwd: &Path) -> (Vec<Message>, Vec<String>) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    for line in body.lines().filter(|l| l.starts_with('{')) {
        let Ok(v) = pyjson::loads(line) else { continue };
        let Some(m) = v.get("message").filter(|m| m.is_object()) else { continue };
        let str_of = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let code = m.get("code").map_or_else(String::new, |c| str_of(c, "code"));
        let is_error = str_of(m, "level") == "error";
        if is_error && (code.is_empty() || code.starts_with('E')) {
            errors.push(str_of(m, "message"));
            continue;
        }
        let (kind, name) = code.strip_prefix("clippy::").map_or(("rustc", code.as_str()), |n| ("clippy", n));
        let Some(rule) = rule_for(rules, kind, name) else { continue };
        let spans = m.get("spans").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let Some(span) = spans.iter().find(|s| s.get("is_primary").and_then(Value::as_bool) == Some(true)) else { continue };
        let line = span.get("line_start").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        let file = str_of(span, "file_name");
        // cargo prints paths from the workspace root, which may lie above the folder of the manifest
        let base = fs::abspath(cwd);
        let path = base.ancestors().map(|d| d.join(&file)).find(|p| p.is_file()).unwrap_or_else(|| base.join(&file));
        out.push(Message { code: rule, path, line, how: format!("{kind}:{name}") });
    }
    (out, errors)
}

/// `(messages, other text)` of `go vet -json`: `# package` lines and one JSON object per package.
fn parse_vet(body: &str, rules: &[&Rule], cwd: &Path) -> (Vec<Message>, Vec<String>) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let mut object: Option<String> = None;
    for line in body.lines().map(|l| l.trim_end_matches('\r')) {
        if object.is_none() && !line.starts_with('{') {
            if !line.starts_with('#') && !text::strip(line).is_empty() {
                errors.push(line.to_owned());
            }
            continue;
        }
        let part = object.get_or_insert_default();
        part.push_str(line);
        part.push('\n');
        // the objects are printed with an indent: only the last line starts with `}`
        if !(line.starts_with('}') || line == "{}") {
            continue;
        }
        let v = pyjson::loads(&object.take().unwrap_or_default()).unwrap_or(Value::Null);
        for analyzers in v.as_object().into_iter().flat_map(|o| o.values()).filter_map(Value::as_object) {
            for (name, found) in analyzers {
                let Some(rule) = rule_for(rules, "vet", name) else { continue };
                for d in found.as_array().into_iter().flatten() {
                    let place = d.get("posn").and_then(Value::as_str).unwrap_or("");
                    if let Some(m) = POSITION.get().and_then(|r| r.search(place)) {
                        let line = m.group_str(2).parse().unwrap_or(0);
                        out.push(Message { code: rule, path: cwd.join(m.group_str(1)), line, how: format!("vet:{name}") });
                    }
                }
            }
        }
    }
    (out, errors)
}

/// `(messages, compile errors)` of `staticcheck -f json`: one JSON object per line.
fn parse_staticcheck(body: &str, rules: &[&Rule], cwd: &Path) -> (Vec<Message>, Vec<String>) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    for line in body.lines().filter(|l| l.starts_with('{')) {
        let Ok(v) = pyjson::loads(line) else { continue };
        let name = v.get("code").and_then(Value::as_str).unwrap_or("");
        if name == "compile" {
            // `# package`, then the errors
            let all = v.get("message").and_then(Value::as_str).unwrap_or("");
            errors.push(all.lines().find(|l| !l.starts_with('#')).unwrap_or(all).to_owned());
            continue;
        }
        let Some(rule) = rule_for(rules, "staticcheck", name) else { continue };
        let Some(place) = v.get("location") else { continue };
        let file = place.get("file").and_then(Value::as_str).unwrap_or("");
        let line = place.get("line").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        out.push(Message { code: rule, path: cwd.join(file), line, how: format!("staticcheck:{name}") });
    }
    (out, errors)
}

/// `(messages, compile errors)` of clang-tidy.
fn parse_tidy(body: &str, rules: &[&Rule], cwd: &Path) -> (Vec<Message>, Vec<String>) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    for line in body.lines().map(|l| l.trim_end_matches('\r')) {
        let Some(m) = TIDY_LINE.get().and_then(|r| r.search(line)) else { continue };
        let names: Vec<&str> = m.group_str(3).split(',').collect();
        match names.iter().find_map(|n| rule_for(rules, "tidy", n).map(|c| (c, *n))) {
            Some((code, name)) => out.push(Message {
                code,
                path: cwd.join(m.group_str(1)),
                line: m.group_str(2).parse().unwrap_or(0),
                how: format!("tidy:{name}"),
            }),
            None if names.contains(&"clang-diagnostic-error") => errors.push(line.to_owned()),
            None => {}
        }
    }
    (out, errors)
}

/// Run the job. `Err` = it gave no complete result, in one line.
pub fn run(rules: &[&Rule], job: &Job, timeout: f64) -> Result<Vec<Message>, String> {
    let program = job.argv.first().map_or("", String::as_str);
    let Some(full) = find_program(program) else {
        return Err(format!("{program} not found: pass its full path"));
    };
    let mut argv = job.argv.clone();
    if let Some(first) = argv.first_mut() {
        *first = full.to_string_lossy().into_owned();
    }
    let cwd = job.cwd.to_string_lossy().into_owned();
    let cwd = if cwd.is_empty() { ".".to_owned() } else { cwd };
    let go = go_env();
    let env = match job.tool {
        "go" | "staticcheck" => env_refs(&go),
        "cargo" => RUST_ENV.to_vec(),
        _ => vec![],
    };
    let start = |merge: bool| match run_piped(&argv, Some(&cwd), &env, None, merge, timeout) {
        Ok((Some(code), data)) => Ok((code, String::from_utf8_lossy(&data).into_owned())),
        Ok((None, _)) => Err(format!("{program}: time limit of {} s reached", text::py_str_f64(timeout))),
        Err(e) => Err(format!("cannot start {program}: {}", spawn_error_text(&e, program))),
    };
    // cargo and staticcheck: the JSON is on stdout, a line of stderr in the middle of it would break a record
    let (code, body) = start(!["cargo", "staticcheck"].contains(&job.tool))?;
    let (found, errors) = match job.tool {
        "cargo" => parse_cargo(&body, rules, &job.cwd),
        "go" => parse_vet(&body, rules, &job.cwd),
        "staticcheck" => parse_staticcheck(&body, rules, &job.cwd),
        _ => parse_tidy(&body, rules, &job.cwd),
    };
    if let Some(first) = errors.first() {
        return Err(format!("{program}: the code does not build: {}", text::slice(first, 0, Some(200))));
    }
    if code != 0 && found.is_empty() {
        let (_, all) = start(true)?;
        let last = all.lines().rev().find(|l| !l.trim().is_empty() && !l.starts_with('{')).unwrap_or("no message");
        return Err(format!("{program} ended with exit {code}: {}", text::slice(last.trim(), 0, Some(200))));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn messages_become_rule_codes() {
        let cwd = std::env::temp_dir();
        let p = pack::load("rust").unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let line = |code: &str, level: &str| {
            format!(
                r#"{{"reason":"compiler-message","message":{{"level":"{level}","message":"m","code":{code},"spans":[{{"is_primary":false,"file_name":"n.rs","line_start":1}},{{"is_primary":true,"file_name":"src/a.rs","line_start":7}}]}}}}"#
            )
        };
        let body = [
            line(r#"{"code":"clippy::unwrap_used"}"#, "warning"),
            line(r#"{"code":"unreachable_pub"}"#, "warning"),
            line(r#"{"code":"clippy::needless_return"}"#, "warning"),
            "   Compiling x".to_owned(),
        ];
        let (m, e) = parse_cargo(&body.join("\n"), &rules, &cwd);
        assert_eq!(m.iter().map(|m| (m.code, m.line)).collect::<Vec<_>>(), [("RUST-ERR-01", 7), ("RUST-API-05", 7)]);
        assert!(e.is_empty() && m[0].path.ends_with("src/a.rs"));
        assert_eq!(parse_cargo(&line(r#"{"code":"E0308"}"#, "error"), &rules, &cwd).1, ["m"]);

        let p = pack::load("go").unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let body = "# x\n{}\n# [x/y]\n{\n\t\"x/y\": {\n\t\t\"copylocks\": [\n\t\t\t{\n\t\t\t\t\"posn\": \"a.go:12:3\",\n\t\t\t\t\"message\": \"m\"\n\t\t\t}\n\t\t]\n\t}\n}\n";
        let (m, e) = parse_vet(body, &rules, &cwd);
        assert_eq!((m.len(), m[0].code, m[0].line, m[0].how.as_str()), (1, "GO-CONC-04", 12, "vet:copylocks"));
        assert!(e.is_empty());
        assert_eq!(parse_vet("# x\nvet: a.go:1:2: undefined: q\n", &rules, &cwd).1.len(), 1);

        let r = Rule { code: "GO-CONC-07", check: "vet:waitgroup;staticcheck:SA2000", ..*rules[0] };
        let body = r##"{"code":"SA2000","severity":"error","location":{"file":"FILE","line":8,"column":3},"end":{"file":"","line":0,"column":0},"message":"m"}
{"code":"SA9999","location":{"file":"FILE","line":9,"column":1},"message":"m"}
{"code":"compile","location":{"file":"","line":0,"column":0},"message":"# x\n./b.go:2:12: undefined: q"}"##;
        let (m, e) = parse_staticcheck(&body.replace("FILE", "sub/a.go"), &[&r], &cwd);
        assert_eq!((m.len(), m[0].code, m[0].line, m[0].how.as_str()), (1, "GO-CONC-07", 8, "staticcheck:SA2000"));
        assert!(m[0].path == cwd.join("sub/a.go") && e == ["./b.go:2:12: undefined: q"]);

        let p = pack::load("cpp").unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let file = "C:/a b/x.cpp".replace('/', "\\");
        let body = format!(
            "{file}:3:5: warning: m [bugprone-use-after-move,x-y]\n    3 | code\n{file}:4:1: warning: m [misc-other]\n{file}:9:1: error: m [clang-diagnostic-error]\n"
        );
        let (m, e) = parse_tidy(&body, &rules, &cwd);
        assert_eq!((m.len(), m[0].code, m[0].line, e.len()), (1, "CPP-CORE-08", 3, 1));
        assert!(m[0].path.to_string_lossy().ends_with(&file));
    }

    #[test]
    fn clippy_flags_are_unique() {
        let p = pack::load("rust").unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let flags = clippy_flags(&rules, false);
        assert!(flags.iter().any(|f| f == "clippy::unwrap_used") && flags.iter().all(|f| f == "-W" || f.starts_with("clippy::")));
        assert!(clippy_flags(&rules, true).iter().any(|f| f == "unreachable_pub"));
    }
}
