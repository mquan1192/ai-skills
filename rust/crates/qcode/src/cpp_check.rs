//! `q code cpp-check`: compile the C++ files of `compile_commands.json` with warnings, then run clang-tidy on them.
//! Nothing is written to the project. GCC finds uninitialised reads and returned local addresses only in an optimised
//! compile, so it writes an object file to a temporary folder; Clang and MSVC check the syntax only. New in 4.0.0, no Python source. Dry run unless `--apply`.

use crate::go_check::{Step, cap, float_opt, list_json, pick_steps, report_steps, required, run_piped, spawn_error_text, usage_error};
use crate::lang_detect::{compiler_names, find_program};
use crate::lint;
use crate::pack::{self, Rule};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{fs, obj, out, text};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const PROG: &str = "q code cpp-check";
const ORDER: [&str; 2] = ["compile", "tidy"];
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("project").help("project folder"),
        Opt::value("build-dir").help("folder of compile_commands.json"),
        Opt::value("cxx").help("full path of the compiler (default: the one of the entry)"),
        Opt::value("tidy").help("full path of clang-tidy"),
        Opt::append("files").help("only these source files"),
        Opt::value("steps").help("subset of compile,tidy"),
        Opt::value("timeout").help("seconds for one file (default 300)"),
        Opt::flag("json").help("machine output"),
        Opt::flag("apply").help("run the steps"),
    ],
    &[Pos::many("file").help("more files (after --files)")],
);

/// One C++ entry of the compile database.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    file: PathBuf,
    dir: PathBuf,
    argv: Vec<String>,
}

/// The words of a `command` string: shell rules, or those of the C run time on Windows, where a backslash is a path
/// separator unless a quote follows.
fn split_command(s: &str, windows: bool) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match (quote, c) {
            (None, ' ' | '\t' | '\r' | '\n') => words.extend(word.take()),
            (Some(q), c) if c == q => quote = None,
            (None, '"') => {
                quote = Some('"');
                word.get_or_insert_default();
            }
            (None, '\'') if !windows => {
                quote = Some('\'');
                word.get_or_insert_default();
            }
            (Some('"') | None, '\\') => {
                let w = word.get_or_insert_default();
                let escapes = match it.peek() {
                    Some('"') => true,
                    Some('\\') => !windows,
                    Some(_) => !windows && quote.is_none(),
                    None => false,
                };
                w.push(if escapes { it.next().unwrap_or(c) } else { c });
            }
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// `cl` and `clang-cl` take `/x` options.
fn is_msvc(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).to_lowercase();
    ["cl", "clang-cl"].contains(&name.strip_suffix(".exe").unwrap_or(&name))
}

/// Stands for the object file in a temporary folder.
const OBJECT: &str = "<temporary file>";

/// Clang by its name (`clang++-18`). `c++` may be either one: the optimised compile is right for both.
fn is_clang(program: &str) -> bool {
    program.rsplit(['/', '\\']).next().unwrap_or(program).to_lowercase().contains("clang")
}

/// The command of an entry as a check: warnings on, no output file in the project.
fn check_command(argv: &[String], cxx: Option<&str>) -> Vec<String> {
    let program = cxx.or(argv.first().map(String::as_str)).unwrap_or("c++").to_owned();
    let msvc = is_msvc(&program);
    let mut words = vec![program];
    // clang and gcc give the last word to a `-Wno-…` of the project, so the added flags come first
    let full = !msvc && !is_clang(words.first().map_or("", String::as_str));
    let extra: &[&str] = match (msvc, full) {
        (true, _) => &["/nologo", "/W4", "/Zs"],
        (_, true) => &["-Wall", "-Wextra", "-O2", "-c", "-o", OBJECT],
        _ => &["-Wall", "-Wextra", "-fsyntax-only"],
    };
    words.extend(extra.iter().map(|w| (*w).to_owned()));
    let mut skip = false;
    for w in argv.iter().skip(1) {
        if std::mem::take(&mut skip) {
            continue;
        }
        let drop = if msvc {
            ["/c", "-c", "/showIncludes", "/FS"].contains(&w.as_str())
                || ["/Fo", "-Fo", "/Fd", "-Fd", "/W4"].iter().any(|p| w.starts_with(p))
        } else {
            skip = ["-o", "-MF", "-MT", "-MQ"].contains(&w.as_str());
            // `-O0` of a debug build would win over `-O2`; with `-flto` the warnings come at link time
            let weaker = full && (w.starts_with("-O") || w.starts_with("-flto") || w.starts_with("-save-temps"));
            skip || weaker || ["-c", "-MD", "-MMD", "-MP", "-fsyntax-only"].contains(&w.as_str())
        };
        if !drop {
            words.push(w.clone());
        }
    }
    words
}

/// The C++ entries below `project`, one per file. `Err` = the database cannot be read.
fn entries(project: &Path, db: &Path) -> Result<Vec<Entry>, String> {
    let file = db.join("compile_commands.json");
    let data = pyjson::load_file_sig(&file).map_err(|e| format!("cannot read {}: {}", file.display(), e.msg))?;
    let list = data.as_array().ok_or(format!("{} is not a list", file.display()))?;
    let root = fs::realpath(project);
    // sources that the build wrote (moc, protobuf) are not the project's own code
    let built = Some(fs::realpath(db)).filter(|d| *d != root);
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for e in list {
        let s = |k: &str| e.get(k).and_then(Value::as_str);
        let Some(name) = s("file") else { continue };
        let ext = name.rsplit_once('.').map_or("", |(_, x)| x);
        if !["cc", "cpp", "cxx", "C"].contains(&ext) {
            continue;
        }
        let dir = db.join(s("directory").unwrap_or("."));
        let path = fs::realpath(&dir.join(name));
        if !path.starts_with(&root) || built.as_ref().is_some_and(|b| path.starts_with(b)) || !seen.insert(path.clone()) {
            continue;
        }
        let argv = match e.get("arguments").and_then(Value::as_array) {
            Some(a) => a.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            None => split_command(s("command").unwrap_or(""), cfg!(windows)),
        };
        out.push(Entry { file: path, dir, argv });
    }
    Ok(out)
}

/// Does the project have its own clang-tidy settings?
fn own_config(project: &Path) -> bool {
    fs::find_up(&fs::abspath(project), ".clang-tidy").is_some()
}

struct Job {
    argv: Vec<String>,
    dir: PathBuf,
}

/// Run every command of one step; the step fails on a bad exit code or on any warning.
fn run_step(step: &'static str, jobs: &[Job], object: &str, timeout: f64) -> Result<Step, String> {
    let mut tail: Vec<String> = Vec::new();
    let mut exit = 0;
    let mut bad = 0;
    for j in jobs {
        let program = j.argv.first().map_or("", String::as_str);
        let argv: Vec<String> = j.argv.iter().map(|w| if w == OBJECT { object.to_owned() } else { w.clone() }).collect();
        let (code, body) = match run_piped(&argv, Some(&j.dir.to_string_lossy()), &[], None, true, timeout) {
            Ok((Some(code), data)) => (code, String::from_utf8_lossy(&data).into_owned()),
            Ok((None, _)) => (-1, format!("error: timeout after {} s", text::py_str_f64(timeout))),
            Err(e) => return Err(format!("cannot start {program}: {}", spawn_error_text(&e, program))),
        };
        let marks = ["warning: ", "error: ", "warning C", "error C", "fatal error"];
        let said: Vec<&str> = body.lines().map(str::trim_end).filter(|l| marks.iter().any(|m| l.contains(m))).collect();
        if code == 0 && said.is_empty() {
            continue;
        }
        bad += 1;
        if exit == 0 {
            exit = code;
        }
        let lines = if said.is_empty() { body.lines().rev().take(3).collect() } else { said };
        for l in lines {
            if tail.len() < 12 && !tail.iter().any(|t| t == l) {
                tail.push(l.to_owned());
            }
        }
    }
    if bad > 0 {
        tail.push(format!("{bad} of {} file(s) with a warning or an error", jobs.len()));
    }
    Ok(Step::new(step, exit, bad == 0, tail))
}

/// `q code cpp-check --project DIR …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let timeout = float_opt(&a, PROG, "timeout", 300.0)?;
    let project = required(&a, PROG, "project")?;
    let steps = match pick_steps(a.value("steps"), &ORDER) {
        Ok(s) => s,
        Err(code) => return Ok(code),
    };
    let root = Path::new(project);
    if !root.is_dir() {
        return Ok(usage_error(&format!("no folder {project}"), "pass the project folder with --project"));
    }
    let Some(db) = lint::compile_db(root, a.value("build-dir")) else {
        return Ok(usage_error(
            &format!("no compile_commands.json for {project}"),
            "pass its folder with --build-dir; CMake writes the file with -DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
        ));
    };
    let mut list = match entries(root, &db) {
        Ok(l) => l,
        Err(why) => return Ok(usage_error(&why, "write compile_commands.json again")),
    };
    let names: Vec<&String> = a.values("files").iter().chain(a.pos_all("file")).collect();
    if !names.is_empty() {
        let mut wanted = BTreeSet::new();
        for n in names {
            let Some(p) = [root.join(n), PathBuf::from(n)].into_iter().find(|p| p.is_file()) else {
                return Ok(usage_error(&format!("no file {n}"), "pass paths below --project"));
            };
            wanted.insert(fs::realpath(&p));
        }
        list.retain(|e| wanted.contains(&e.file));
    }
    if list.is_empty() {
        return Ok(usage_error(
            &format!("no C++ source file of {project} in {}", db.join("compile_commands.json").display()),
            "check --build-dir and --files (a header is checked through a source file that includes it)",
        ));
    }

    // tools: a compiler is needed; clang-tidy only when it was named
    let first = list.first().and_then(|e| e.argv.first()).cloned().unwrap_or_default();
    let cxx = match a.value("cxx") {
        Some(c) => find_program(c).ok_or(c.to_owned()).map(Some),
        None if find_program(&first).is_some() => Ok(None),
        None => compiler_names().iter().find_map(|n| find_program(n)).map(Some).ok_or(first),
    };
    let cxx = match cxx {
        Ok(c) => c.map(|p| p.to_string_lossy().into_owned()),
        Err(name) if steps.contains(&"compile") => {
            return Ok(usage_error(&format!("compiler not found ({name})"), "pass the full path with --cxx"));
        }
        Err(_) => None,
    };
    let tidy = find_program(a.value("tidy").unwrap_or("clang-tidy"));
    if let Some(t) = a.value("tidy").filter(|_| tidy.is_none()) {
        return Ok(usage_error(&format!("clang-tidy not found ({t})"), "pass the full path with --tidy"));
    }
    let skipped = tidy.is_none() && steps.contains(&"tidy");
    if skipped && steps == ["tidy"] {
        return Ok(usage_error("clang-tidy not found", "pass the full path with --tidy"));
    }

    let mut plan: Vec<(&'static str, Vec<Job>)> = Vec::new();
    for step in steps {
        let jobs = match (step, &tidy) {
            ("compile", _) => list.iter().map(|e| Job { argv: check_command(&e.argv, cxx.as_deref()), dir: e.dir.clone() }).collect(),
            (_, Some(t)) => {
                let mut head = vec![t.to_string_lossy().into_owned(), "-p".to_owned()];
                head.extend([fs::abspath(&db).to_string_lossy().into_owned(), "--quiet".to_owned()]);
                if !own_config(root) {
                    let p = pack::load("cpp")?;
                    let version = crate::lang_detect::version_of(root, "cpp");
                    let rules: Vec<&Rule> =
                        p.rules.iter().filter(|r| !r.beta() && r.applies("cpp", version.as_deref())).collect();
                    head.push(lint::tidy_checks(&rules));
                }
                let one = |e: &Entry| Job {
                    argv: head.iter().cloned().chain([e.file.to_string_lossy().into_owned()]).collect(),
                    dir: root.to_path_buf(),
                };
                list.iter().map(one).collect()
            }
            _ => continue,
        };
        plan.push((step, jobs));
    }
    let json = a.flag("json");
    let note = "tidy skipped: clang-tidy not found (--tidy gives its full path)";
    if !a.flag("apply") {
        if json {
            let rows = plan.iter().flat_map(|(s, jobs)| {
                jobs.iter().map(move |j| obj! {"step" => *s, "cwd" => j.dir.to_string_lossy().into_owned(), "command" => j.argv.clone()})
            });
            let v = obj! {"dry_run" => true, "project" => project, "files" => list.len(), "commands" => Value::Array(rows.collect())};
            out::line(&pyjson::dumps(&v, pyjson::Opts::default()));
            return Ok(0);
        }
        out::line(&format!("DRY RUN: {} step(s) on {} file(s) in {project}", plan.len(), list.len()));
        for (s, jobs) in &plan {
            if let Some(j) = jobs.first() {
                out::line(&cap(&format!("  {s:<7} {}", list_json(&j.argv)), "--json"));
            }
            if jobs.len() > 1 {
                out::line(&format!("          and the same for {} more file(s)", jobs.len() - 1));
            }
        }
        if skipped {
            out::line(note);
        }
        out::line("Next: add --apply to run them.");
        return Ok(0);
    }
    let temp = fs::temp_dir("q-cpp-")?;
    let object = temp.join("a.o").to_string_lossy().into_owned();
    let mut results = Vec::new();
    let mut broken = None;
    for (step, jobs) in &plan {
        match run_step(step, jobs, &object, timeout) {
            Ok(r) => results.push(r),
            Err(why) => broken = Some(why),
        }
        if broken.is_some() || results.last().is_some_and(|r| !r.ok) {
            break;
        }
    }
    let _ = std::fs::remove_dir_all(&temp);
    if let Some(why) = broken {
        return Ok(usage_error(&why, "check the --cxx / --tidy path"));
    }
    let code = report_steps(&results, json, "--files for one file", |step| {
        format!("Fix: correct the first message, then run `{PROG} --project {project} --steps {step} --apply`.")
    });
    if skipped && !json {
        out::line(note);
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    fn run(argv: &[&str]) -> (String, String, i32) {
        let argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
        crate::testing::capture(|| qlib::err::finish(main(&argv)))
    }

    fn words(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn command_strings() {
        assert_eq!(split_command(r#"g++ -DA=\"x\" "-Ia b" 'c d' e\ f"#, false), ["g++", "-DA=\"x\"", "-Ia b", "c d", "e f"]);
        let cl = r#"D:/p/cl.exe /DA=\"x\" "/ID:/a b/c" D:/x/y.cpp"#.replace('/', "\\").replace("\\\\\"", "\\\"");
        let got = split_command(&cl, true);
        assert_eq!(got[0], "D:/p/cl.exe".replace('/', "\\"));
        assert_eq!(got[1..], [r#"\DA="x""#.to_owned(), "/ID:/a b/c".replace('/', "\\"), "D:/x/y.cpp".replace('/', "\\")]);
    }

    #[test]
    fn a_check_writes_nothing_to_the_project() {
        let entry = "-Iinc -MD -MF a.d -MT a.o -std=c++17 -O0 -o a.o -c a.cpp";
        let v = check_command(&words(&format!("g++ {entry}")), None);
        let head = ["g++", "-Wall", "-Wextra", "-O2", "-c", "-o", OBJECT, "-Iinc", "-std=c++17", "a.cpp"];
        assert_eq!(v, head);
        let v = check_command(&words(&format!("/usr/bin/clang++-18 {entry}")), None);
        assert_eq!(v, words("/usr/bin/clang++-18 -Wall -Wextra -fsyntax-only -Iinc -std=c++17 -O0 a.cpp"));
        let v = check_command(&words("cl.exe /nologo /std:c++17 /Foa.obj /Fdx.pdb -c a.cpp"), None);
        assert_eq!(v, words("cl.exe /nologo /W4 /Zs /nologo /std:c++17 a.cpp"));
        assert_eq!(check_command(&words("cl.exe -c a.cpp"), Some("clang++"))[0], "clang++");
    }

    fn project(body: &str) -> Lab {
        let lab = Lab::new(&[("src/a.cpp", body), ("build/moc_a.cpp", "int m() { return 0; }\n"), ("src/b.c", "int b;\n")]);
        let entry = |f: &str| obj! {"directory" => lab.path().join("build").to_string_lossy().into_owned(), "file" => f,
            "arguments" => words(&format!("c++ -std=c++17 -o x.o -c {f}"))};
        let v = Value::Array(["../src/a.cpp", "moc_a.cpp", "../src/b.c"].map(entry).to_vec());
        lab.write("build/compile_commands.json", &pyjson::dumps(&v, pyjson::Opts::default()));
        lab
    }

    #[test]
    fn dry_run_lists_the_project_files_only() {
        let lab = project("int a() { return 0; }\n");
        // the test program stands in for the tools: it is a file that exists
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let root = lab.text();
        let (o, e, c) = run(&["--project", &root, "--cxx", &me, "--tidy", &me, "--json"]);
        assert_eq!((e.as_str(), c), ("", 0));
        let v = pyjson::loads(&o).unwrap();
        assert_eq!((v["files"].as_i64(), v["commands"].as_array().unwrap().len()), (Some(1), 2));
        assert_eq!(v["commands"][0]["command"][3], "-O2");
        let checks = v["commands"][1]["command"][4].as_str().unwrap();
        assert!(checks.starts_with("--checks=-*,") && checks.contains("bugprone-use-after-move"), "{checks}");
        // the project's own settings win over the checks of the pack
        lab.write(".clang-tidy", "Checks: '-*'\n");
        let (o, _, _) = run(&["--project", &root, "--cxx", &me, "--tidy", &me]);
        assert!(o.starts_with("DRY RUN: 2 step(s) on 1 file(s) in ") && !o.contains("--checks"), "{o}");
    }

    #[test]
    fn bad_use_and_missing_tools() {
        let lab = project("int a;\n");
        let root = lab.text();
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let none = lab.path().join("none").to_string_lossy().into_owned();
        for (argv, want) in [
            (vec![], "required: --project"),
            (vec!["--project", &none], "no folder"),
            (vec!["--project", &root, "--build-dir", "src"], "no compile_commands.json"),
            (vec!["--project", &root, "--cxx", "no-such-cxx"], "compiler not found (no-such-cxx)"),
            (vec!["--project", &root, "--cxx", &me, "--tidy", "no-such-tidy"], "clang-tidy not found (no-such-tidy)"),
            (vec!["--project", &root, "--files", "none.cpp"], "no file none.cpp"),
            (vec!["--project", &root, "--files", "src/b.c"], "no C++ source file"),
            (vec!["--project", &root, "--steps", "x"], "unknown step"),
        ] {
            let (_, e, c) = run(&argv);
            assert!(c == 2 && e.contains(want), "{argv:?}: {e}");
        }
        lab.write("build/compile_commands.json", "{");
        assert_eq!(run(&["--project", &root, "--build-dir", "build"]).2, 2);
    }

    /// Runs the real compiler where the machine has one.
    #[test]
    fn a_warning_fails_the_compile_step() {
        let Some(cxx) = ["g++", "clang++"].iter().find_map(|n| find_program(n)) else { return };
        let cxx = cxx.to_string_lossy().into_owned();
        let check = |body: &str| {
            let lab = project(body);
            run(&["--project", &lab.text(), "--cxx", &cxx, "--steps", "compile", "--apply"])
        };
        let (o, _, c) = check("int a() { return 0; }\n");
        assert_eq!((o.as_str(), c), ("PASS: compile ok\n", 0));
        let (o, _, c) = check("int a() { int unused_one = 1; return 0; }\n");
        assert!(c == 1 && o.starts_with("FAIL: compile FAILED\n") && o.contains("unused_one") && o.contains("1 of 1 file(s)"), "{o}");
        // CPP-CORE-01: GCC sees it only with optimisation, Clang always
        let (o, _, c) = check("int g(int n) { int s; for (int i = 0; i < n; ++i) { s += i; } return s; }\n");
        assert!(c == 1 && o.contains("ninitialized"), "{o}");
    }
}
