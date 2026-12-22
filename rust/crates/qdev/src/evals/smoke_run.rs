//! Port of tools/evals/smoke_run.py: smoke test of one plugin set in a new empty project, frame S-0. This command
//! never starts Claude: the Claude steps are printed for a person. 4.0.0: the installer is `q setup plugin <name>`, run
//! with `--source <this repository>`.

use super::preload_measure::{self as preload, list, load_configs, load_spec, path_str, py_str, str_field, Run};
use crate::repo_lib;
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::Re;
use qlib::{out, text};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TEXT_EXT: [&str; 7] = ["md", "txt", "json", "yml", "yaml", "toml", ""];

static OPTS: &[Opt] = &[
    Opt::value("root"),
    Opt::value("config"),
    Opt::flag("all"),
    Opt::value("q").help("the q program that installs (default: the one next to this qdev)"),
    Opt::value("solo-terms"),
    Opt::flag("print-claude"),
    Opt::flag("keep").help("keep the project after S0-7 (uninstalled)"),
    Opt::flag("keep-installed").help("stop before S0-7, keep the installed project and print the Claude steps for it"),
];
static SPEC: Spec = Spec::new("qdev evals smoke-run", OPTS, &[]);

/// `{relative path: SHA-256 of the content}` of every file of the project.
fn snapshot(target: &Path) -> Result<BTreeMap<String, String>, QErr> {
    repo_lib::walk_files(target)
        .into_iter()
        .map(|rel| qlib::hash::sha256_file(&target.join(&rel)).map(|h| (rel, h)))
        .collect()
}

/// UTF-8 (BOM ok) or UTF-16 with a BOM; `None` when it cannot be read as text.
fn read_project_text(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    let little = data.starts_with(b"\xff\xfe");
    if little || data.starts_with(b"\xfe\xff") {
        let body = data.get(2..).unwrap_or_default();
        let units: Vec<u16> = body
            .chunks(2)
            .map(|c| match *c {
                [a, b] if little => u16::from_le_bytes([a, b]),
                [a, b] => u16::from_be_bytes([a, b]),
                _ => 0xfffd,
            })
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    String::from_utf8(data.strip_prefix(b"\xef\xbb\xbf").map_or_else(|| data.clone(), <[u8]>::to_vec)).ok()
}

fn read_terms(path: &Path) -> Result<Vec<String>, QErr> {
    let source = repo_lib::read_text(path)?;
    Ok(text::splitlines(&source, false)
        .into_iter()
        .map(text::strip)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

/// `os.path.splitext(rel)[1]` without the dot, lower case; leading dots of a name are not an extension.
fn extension(rel: &str) -> String {
    let name = rel.rsplit('/').next().unwrap_or(rel).trim_start_matches('.');
    name.rsplit_once('.').map_or_else(String::new, |(_, e)| e.to_lowercase())
}

struct Scan {
    /// (path, line, term number)
    hits: Vec<(String, usize, usize)>,
    unread: Vec<String>,
}

/// Whole-word, case-sensitive hits in every file name and in text files.
fn scan_solo(target: &Path, terms: &[String]) -> Result<Scan, QErr> {
    let rxs: Vec<Re> = terms
        .iter()
        .map(|t| Re::new(&format!(r"(?<![\w-]){}(?![\w-])", qlib::re::escape(t)), 0))
        .collect::<Result<_, _>>()?;
    let mut scan = Scan { hits: Vec::new(), unread: Vec::new() };
    for rel in repo_lib::walk_files(target) {
        for (i, rx) in rxs.iter().enumerate() {
            if rx.is_match(&rel) {
                scan.hits.push((rel.clone(), 0, i + 1));
            }
        }
        if !TEXT_EXT.contains(&extension(&rel).as_str()) {
            continue;
        }
        let Some(body) = read_project_text(&target.join(&rel)) else {
            scan.unread.push(rel);
            continue;
        };
        for (n, line) in text::splitlines(&body, false).into_iter().enumerate() {
            for (i, rx) in rxs.iter().enumerate() {
                if rx.is_match(line) {
                    scan.hits.push((rel.clone(), n + 1, i + 1));
                }
            }
        }
    }
    Ok(scan)
}

fn mask(value: &str, terms: &[String]) -> String {
    let mut masked = value.to_owned();
    for (i, t) in terms.iter().enumerate() {
        masked = masked.replace(t.as_str(), &format!("term#{}", i + 1));
    }
    masked
}

/// `--q`, else `q` next to this program; `Err` = the line for the user.
fn find_q(given: Option<&str>) -> Result<PathBuf, String> {
    if let Some(path) = given.filter(|p| !p.is_empty()) {
        let path = qlib::fs::abspath(Path::new(path));
        return if path.is_file() { Ok(path) } else { Err(format!("--q: no program {}", path.display())) };
    }
    let name = format!("q{}", std::env::consts::EXE_SUFFIX);
    let near = qlib::proc::self_exe().ok().map(|me| me.with_file_name(&name)).filter(|p| p.is_file());
    near.ok_or_else(|| format!("no {name} next to qdev; build it (cargo build -p q) or give --q <path>"))
}

/// `q setup plugin <name>` of the plugin `q-<name>`: exit code and output.
fn run_installer(set: &Set<'_>, plugin: &str, target: &Path, extra: &[String]) -> Result<(i32, String), QErr> {
    let q = set.q.ok_or_else(|| QErr::failed("no q program"))?;
    let mut argv = vec!["setup".to_owned(), "plugin".to_owned()];
    argv.push(plugin.strip_prefix("q-").unwrap_or(plugin).to_owned());
    argv.extend(["--target".to_owned(), path_str(target), "--source".to_owned(), path_str(set.root)]);
    argv.extend_from_slice(extra);
    let run = Run { cwd: target, env: &[], stdin: None, timeout: Duration::from_secs(300), merge: true };
    let (code, output) =
        preload::run_child(q, &argv, run)?.ok_or_else(|| QErr::failed("the installer ran over 300 seconds"))?;
    Ok((code, String::from_utf8_lossy(&output).into_owned()))
}

/// `: <last lines>` of a run that failed.
fn why(code: i32, output: &str, terms: &[String]) -> String {
    if code == 0 { String::new() } else { format!(": {}", mask(&tail(output), terms)) }
}

/// The last 3 lines, joined.
fn tail(output: &str) -> String {
    let lines = text::splitlines(text::strip(output), false);
    lines.get(lines.len().saturating_sub(3)..).unwrap_or_default().join(" | ")
}

/// A dot file or folder at the top of the project (for example a plugin settings file).
fn settings_file(rel: &str) -> bool {
    rel.split('/').next().unwrap_or_default().starts_with('.')
}

/// The check files of one Claude check, sorted by path.
fn check_files(check: &Value) -> Vec<(&String, &Value)> {
    let mut files: Vec<_> = check.get("files").and_then(Value::as_object).map(|m| m.iter().collect()).unwrap_or_default();
    files.sort_by(|a, b| a.0.cmp(b.0));
    files
}

/// The Claude steps as text. With `project` every command starts with a cd into it.
fn claude_steps(root: &Path, names: &[String], project: Option<&str>) -> Result<Vec<String>, QErr> {
    let folders: Vec<PathBuf> = names.iter().map(|n| root.join("plugins").join(n)).collect();
    let plugin_args: Vec<String> = folders.iter().map(|f| format!("--plugin-dir \"{}\"", f.display())).collect();
    let plugin_args = plugin_args.join(" ");
    let at = project.map_or_else(|| "(in the project kept by --keep-installed) ".to_owned(), |p| format!("cd \"{p}\" && "));
    let mut lines = Vec::new();
    for (name, folder) in names.iter().zip(&folders) {
        for check in list(&load_spec(folder)?, "claude_checks") {
            let (just_before, made): (Vec<_>, Vec<_>) = check_files(check).into_iter().partition(|(f, _)| settings_file(f));
            let mut prep = Vec::new();
            if !made.is_empty() {
                let how = if project.is_some() {
                    " (created by --keep-installed)"
                } else {
                    " (create first; content in smoke.json)"
                };
                let names: Vec<&str> = made.iter().map(|(f, _)| f.as_str()).collect();
                prep.push(format!("  check files{how}: {}", names.join(", ")));
            }
            for (f, content) in just_before {
                prep.push(format!(
                    "  create just before this step, remove after it (changes the other steps): {f} = {}",
                    pyjson::dumps(content, pyjson::Opts::default())
                ));
            }
            let prep = prep.join("\n");
            lines.push(format!(
                "{name} {}\n  {at}claude -p \"{}\" {plugin_args}\n  expect: {}{}{prep}",
                py_str(preload::field(check, "id")?),
                str_field(check, "prompt")?.replace('"', "\\\""),
                py_str(preload::field(check, "expect")?),
                if prep.is_empty() { "" } else { "\n" }
            ));
        }
    }
    Ok(lines)
}

/// Create the files listed by the Claude checks in the project; returns their paths.
fn write_check_files(target: &Path, names: &[String], root: &Path) -> Result<Vec<String>, QErr> {
    let mut made = Vec::new();
    for name in names {
        for check in list(&load_spec(&root.join("plugins").join(name))?, "claude_checks") {
            for (rel, content) in check_files(check) {
                if settings_file(rel) {
                    continue; // a settings file changes every later step: created by hand just before its step
                }
                let path = rel.split('/').fold(target.to_path_buf(), |p, part| p.join(part));
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let content = content.as_str().ok_or_else(|| QErr::failed("TypeError: file content must be a string"))?;
                qlib::fs::write_text_lf(&path, content)?;
                made.push(rel.clone());
            }
        }
    }
    Ok(made)
}

struct Steps {
    failed: bool,
}

impl Steps {
    fn step(&mut self, id: &str, ok: Option<bool>, what: &str) {
        let mark = match ok {
            Some(true) => "ok  ",
            None => "SKIP",
            Some(false) => "FAIL",
        };
        self.failed |= ok == Some(false);
        out::line(&format!("[{mark}] {id} {what}"));
        out::flush();
    }
}

struct Set<'a> {
    root: &'a Path,
    config: &'a str,
    names: &'a [String],
    terms: Option<&'a [String]>,
    /// `None` when no plugin of the run has a `setup`.
    q: Option<&'a Path>,
    keep_installed: bool,
}

fn setup_args(spec: &Value, more: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = spec.get("setup").map_or_else(Vec::new, |s| list(s, "args").iter().map(py_str).collect());
    args.extend(more.iter().map(|s| (*s).to_owned()));
    args
}

/// Does the smoke.json of this plugin ask for an installer run?
fn has_setup(spec: &Value) -> bool {
    spec.get("setup").is_some_and(pyjson::truthy)
}

/// The steps that run inside the new project.
fn in_project(set: &Set<'_>, target: &Path, steps: &mut Steps) -> Result<(), QErr> {
    let terms = set.terms.unwrap_or_default();
    match qlib::proc::which("git") {
        Some(git) => {
            let o = qlib::proc::Opts {
                cwd: Some(target.to_path_buf()),
                env: crate::repo_lib::no_git_vars(),
                ..qlib::proc::Opts::default()
            };
            steps.step("S0-2", Some(qlib::proc::run(&git, &["init", "-q"], &o)?.code == Some(0)), "git init");
        }
        None => steps.step("S0-2", None, "git not found"),
    }
    let folders: Vec<(&String, PathBuf)> = set.names.iter().map(|n| (n, set.root.join("plugins").join(n))).collect();
    let mut installed = Vec::new();
    for (name, folder) in &folders {
        let spec = load_spec(folder)?;
        if !has_setup(&spec) {
            steps.step("S0-3", None, &format!("{name}: no project setup (plugin install only)"));
            continue;
        }
        let before = snapshot(target)?;
        let (code, output) = run_installer(set, name, target, &setup_args(&spec, &[]))?;
        let after = snapshot(target)?;
        let wrote = if before == after {
            "nothing written".to_owned()
        } else {
            let added = after.keys().filter(|p| !before.contains_key(*p)).count();
            let removed = before.keys().filter(|p| !after.contains_key(*p)).count();
            let edited = after.iter().filter(|(p, h)| before.get(*p).is_some_and(|old| old != *h)).count();
            format!("WROTE: {added} added, {removed} removed, {edited} changed")
        };
        let what = format!("{name}: dry run exit {code}, {wrote}{}", why(code, &output, terms));
        steps.step("S0-3", Some(code == 0 && before == after), &what);
        let (code, output) = run_installer(set, name, target, &setup_args(&spec, &["--apply"]))?;
        steps.step("S0-3", Some(code == 0), &format!("{name}: --apply exit {code}{}", why(code, &output, terms)));
        if code == 0 {
            installed.push((*name, spec));
        }
    }
    match set.terms {
        None => steps.step("S0-5", None, "no solo word list (--solo-terms or AI_SKILLS_SOLO_TERMS)"),
        Some(terms) => {
            let scan = scan_solo(target, terms)?;
            for (rel, line, n) in scan.hits.iter().take(20) {
                out::line(&format!("    {}:{line}: term#{n}", mask(rel, terms)));
            }
            for rel in scan.unread.iter().take(20) {
                out::line(&format!("    not readable as text, check by hand: {}", mask(rel, terms)));
            }
            let more = if scan.unread.is_empty() { String::new() } else { format!(", {} not readable", scan.unread.len()) };
            let what = format!(
                "{} solo-mode word hit(s) in {} file(s){more}",
                scan.hits.len(),
                repo_lib::walk_files(target).len()
            );
            steps.step("S0-5", Some(scan.hits.is_empty()), &what);
        }
    }
    let mut seen: BTreeMap<String, &String> = BTreeMap::new();
    let mut twice = Vec::new();
    for (name, folder) in &folders {
        for (skill, _) in repo_lib::skill_dirs(folder) {
            if let Some(first) = seen.get(&skill) {
                twice.push(format!("{skill} ({first}, {name})"));
            }
            seen.insert(skill, name);
        }
    }
    let unique = if twice.is_empty() { "skill names unique".to_owned() } else { format!("twice: {}", twice.join(", ")) };
    steps.step("S0-6", Some(twice.is_empty()), &unique);
    let mut argv = vec!["--root".to_owned(), path_str(set.root), "--project".to_owned(), path_str(target)];
    for (_, folder) in &folders {
        argv.push("--plugin-dir".to_owned());
        argv.push(path_str(folder));
    }
    out::line(&format!("    preload_measure {}", set.config));
    let code = preload::main(&argv)?;
    steps.step("PRE", Some(code == 0), &format!("preload_measure exit {code}"));
    if set.keep_installed {
        let made = write_check_files(target, set.names, set.root)?;
        let what = format!("not run: project kept installed for the Claude steps ({} check file(s) created)", made.len());
        steps.step("S0-7", None, &what);
        for line in claude_steps(set.root, set.names, Some(&path_str(target)))? {
            out::line(&line);
        }
        return Ok(());
    }
    for (name, spec) in installed.iter().rev() {
        let (code, output) = run_installer(set, name, target, &setup_args(spec, &["--uninstall", "--apply"]))?;
        let what = format!("{name}: --uninstall --apply exit {code}{}", why(code, &output, terms));
        steps.step("S0-7", Some(code == 0), &what);
    }
    if !installed.is_empty() {
        let mut keep: Vec<String> =
            installed.iter().flat_map(|(_, spec)| list(spec, "keep_after_uninstall").iter().map(py_str)).collect();
        keep.push("*/backup/*".to_owned());
        let left: Vec<String> = repo_lib::walk_files(target)
            .into_iter()
            .filter(|p| !keep.iter().any(|g| qlib::glob::fnmatch(p, g)))
            .collect();
        let what = if left.is_empty() {
            "project back to empty".to_owned()
        } else {
            let first: Vec<String> = left.iter().take(5).map(|p| mask(p, terms)).collect();
            format!("{} file(s) left: {}", left.len(), first.join(", "))
        };
        steps.step("S0-7", Some(left.is_empty()), &what);
    }
    Ok(())
}

fn finish(steps: &Steps, config: &str) -> bool {
    out::line(&format!("smoke {config}: {}", if steps.failed { "FAIL" } else { "OK" }));
    out::flush();
    !steps.failed
}

fn smoke(set: &Set<'_>, keep: bool) -> Result<bool, QErr> {
    let mut steps = Steps { failed: false };
    let missing: Vec<&str> =
        set.names.iter().filter(|n| !set.root.join("plugins").join(n).is_dir()).map(String::as_str).collect();
    if !missing.is_empty() {
        steps.step("S0-1", Some(false), &format!("plugin folder missing: {}", missing.join(", ")));
        return Ok(false);
    }
    let safe = Re::new(r"[^\w-]", 0)?.sub("-", set.config, 0)?;
    let target = qlib::fs::temp_dir(&format!("smoke-{safe}-"))?;
    let real = |p: &Path| qlib::fs::normcase(&path_str(&qlib::fs::realpath(p)));
    let inside = real(&target).starts_with(&format!("{}{}", real(set.root), std::path::MAIN_SEPARATOR));
    let what = if inside { "new empty project folder INSIDE the repository" } else { "new empty project folder" };
    steps.step("S0-1", Some(!inside), what);
    let result = if inside { Ok(()) } else { in_project(set, &target, &mut steps) };
    if keep || set.keep_installed {
        let how = if set.keep_installed { " (installed)" } else { " (after uninstall)" };
        out::line(&format!("    kept{how}: {}", target.display()));
    } else {
        let _ = std::fs::remove_dir_all(&target);
    }
    result?;
    Ok(!inside && finish(&steps, set.config))
}

/// `qdev evals smoke-run …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let root = repo_lib::repo_root(a.value("root"));
    let configs = load_configs(&root)?;
    let config = a.value("config").filter(|c| !c.is_empty());
    if a.flag("all") == config.is_some() {
        let sets: Vec<&str> = configs.iter().map(|(n, _)| n.as_str()).collect();
        out::err_line(&format!("smoke_run: give --config <name> or --all (sets: {})", sets.join(", ")));
        return Ok(2);
    }
    let chosen: Vec<&str> = match config {
        Some(c) => vec![c],
        None => configs.iter().map(|(n, _)| n.as_str()).collect(),
    };
    let mut sets = Vec::new();
    for name in chosen {
        let Some(found) = configs.iter().find(|(n, _)| n == name) else {
            out::err_line(&format!("smoke_run: unknown set {}", text::repr(name)));
            return Ok(2);
        };
        sets.push(found);
    }
    if a.flag("print-claude") {
        for (name, plugins) in sets {
            out::line(&format!("== {name}"));
            for line in claude_steps(&root, plugins, None)? {
                out::line(&line);
            }
        }
        return Ok(0);
    }
    let solo = a.value("solo-terms").map(str::to_owned).or_else(|| std::env::var("AI_SKILLS_SOLO_TERMS").ok());
    let mut terms = None;
    if let Some(path) = solo.filter(|s| !s.is_empty()) {
        if !Path::new(&path).is_file() {
            out::err_line("smoke_run: solo word list not found");
            return Ok(2);
        }
        terms = Some(read_terms(Path::new(&path))?);
    }
    let (keep, keep_installed) = (a.flag("keep"), a.flag("keep-installed"));
    if keep && keep_installed {
        out::err_line("smoke_run: give --keep or --keep-installed, not both");
        return Ok(2);
    }
    let mut specs = sets.iter().flat_map(|(_, plugins)| plugins).map(|n| load_spec(&root.join("plugins").join(n)));
    let mut q = None;
    if a.value("q").is_some() || specs.try_fold(false, |any, s| s.map(|s| any || has_setup(&s)))? {
        match find_q(a.value("q")) {
            Ok(path) => q = Some(path),
            Err(line) => {
                out::err_line(&format!("smoke_run: {line}"));
                return Ok(2);
            }
        }
    }
    let mut failed = Vec::new();
    for (name, plugins) in &sets {
        let set =
            Set { root: &root, config: name, names: plugins, terms: terms.as_deref(), q: q.as_deref(), keep_installed };
        if !smoke(&set, keep)? {
            failed.push(name.as_str());
        }
    }
    if sets.len() > 1 {
        let which = if failed.is_empty() { String::new() } else { format!(": {}", failed.join(", ")) };
        out::line(&format!("smoke_run: {} set(s), {} failed{which}", sets.len(), failed.len()));
    }
    Ok(i32::from(!failed.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_words_in_names_and_text_not_in_scripts() -> Result<(), QErr> {
        let d = qlib::fs::temp_dir("smoke-scan-")?;
        qlib::fs::write_bytes(&d.join("run.py"), b"role = 'WORDX'\n")?;
        qlib::fs::write_bytes(&d.join("WORDX.txt"), b"fine\n")?;
        let utf16: Vec<u8> = "\u{feff}first\nask the WORDX\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        qlib::fs::write_bytes(&d.join("notes.md"), &utf16)?;
        qlib::fs::write_bytes(&d.join("broken.txt"), b"abc \xff\xc3 def\n")?;
        let scan = scan_solo(&d, &["WORDX".to_owned()])?;
        assert_eq!(scan.hits, [("WORDX.txt".to_owned(), 0, 1), ("notes.md".to_owned(), 2, 1)]);
        assert_eq!(scan.unread, ["broken.txt"]);
        assert!(scan_solo(&d, &["wordx".to_owned()])?.hits.is_empty());
        std::fs::remove_dir_all(d)?;
        Ok(())
    }

    #[test]
    fn extensions_as_splitext() {
        assert_eq!(extension("a/.gitignore"), "");
        assert_eq!(extension("a.b/c"), "");
        assert_eq!(extension("x.MD"), "md");
    }
}
