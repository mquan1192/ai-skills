//! Port of tools/check.py (RS-16): the one check to run before every commit and in CI.
//!
//! Each check runs as a child of this program (`qdev <step> --root R`), as the Python driver ran one script per
//! step. `sync-shared` (the `--check` half of tools/sync_shared.py) runs in this process.
//! Differences from check.py:
//! - `sync-shared` runs only while the tree has `shared/sync-map.json`;
//! - `rules-pack` checks the rule packs, and runs only while the tree has `shared/rules` or `rust/shared/rules`;
//! - `boot`: the start files in `plugins/q-core/boot/`: the launcher `q` is `100755` in git, `SOURCE` names the tag
//!   of this version, `SHA256SUMS` matches, `bin/` (built at run time) is not in git;
//! - `rust`: `cargo test` of the workspace in `rust/`, when the tree has one;
//! - `zip` (`--zip`) reads a release zip back, `binary` (`--binary`, or `--release`) scans built programs.
//!
//! The Python unit tests of the tree still run while the tree holds them.

use crate::repo_lib;
use crate::{package, scan_terms};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::proc;
use std::path::{Path, PathBuf};

const STEPS: &[(&str, &[&str])] = &[
    ("frontmatter", &["frontmatter-check"]),
    ("budget", &["budget-check"]),
    ("layout", &["layout-check"]),
    ("eol", &["eol-check"]),
    ("rules", &["rules-check"]),
    ("rules-pack", &["rules-pack", "--check"]),
    ("versions", &["version-check"]),
    ("manifest", &["build-manifest", "--check"]),
    ("rename-map", &["rename-map-check"]),
    ("strings", &["strings-check"]),
    ("refs", &["refs-check"]),
    ("readme", &["readme-check"]),
    ("tag", &["tag-check"]),
];
const HOOKS: [&str; 3] = ["pre-commit", "commit-msg", "pre-push"];

const SPEC: Spec = Spec::new(
    "qdev check",
    &[
        Opt::value("root").help("repository root (default: the one that holds the current folder)"),
        Opt::flag("no-tests").help("skip the Python and Rust tests"),
        Opt::value("terms").help("private word list (default: AI_SKILLS_TERMS)"),
        Opt::flag("require-terms").help("no word list or no git hooks = FAIL"),
        Opt::flag("with-claude").help("also run claude plugin validate"),
        Opt::flag("release").help("before a release: readme and rules strict, a tag is required"),
        Opt::append("tag").help("release tag to check (default: tags on HEAD)"),
        Opt::append("zip").help("release zip whose run bits are checked"),
        Opt::append("binary").help("built program to scan for private words and machine paths"),
        Opt::value("log").help("file for the full output of every step"),
        Opt::flag("no-log").help("write no log file"),
        Opt::flag("verbose").short('v').help("print the full output of every step"),
    ],
    &[],
);

/// One step: name, code (`None` = skipped), whole output.
struct Outcome {
    name: String,
    code: Option<i32>,
    out: String,
}

impl Outcome {
    fn new(name: impl Into<String>, code: Option<i32>, out: impl Into<String>) -> Outcome {
        Outcome { name: name.into(), code, out: out.into() }
    }
    fn failed(&self) -> bool {
        self.code.is_some_and(|c| c != 0)
    }
    fn status(&self) -> &'static str {
        match self.code {
            None => "SKIP",
            Some(0) => "ok",
            Some(_) => "FAIL",
        }
    }
    fn is_test(&self) -> bool {
        self.name == "tests" || self.name.starts_with("tests:") || self.name == "rust"
    }
}

/// Run a program; stdout then stderr as one text. A program that cannot start counts as a failure. No child (a
/// step, the tests) sees the repository variables of a git hook: it works on the folder it is given.
fn run(cmd: &Path, args: &[String], cwd: &Path, env: &[(&str, String)]) -> (i32, String) {
    let opts = proc::Opts {
        cwd: Some(cwd.to_path_buf()),
        env: repo_lib::no_git_vars()
            .into_iter()
            .chain(env.iter().map(|(k, v)| ((*k).to_owned(), Some(v.clone()))))
            .collect(),
        ..proc::Opts::default()
    };
    match proc::run(cmd, args, &opts) {
        Ok(o) => {
            let mut text = String::from_utf8_lossy(&o.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.code.unwrap_or(1), text)
        }
        Err(e) => (1, e.line()),
    }
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn last_line(text: &str) -> String {
    text.trim().lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().to_owned()
}

/// The last `OK …` / `FAILED …` line of unittest (a test may print its own lines after it).
fn test_verdict(text: &str) -> String {
    let is_verdict = |l: &str| {
        ["OK", "FAILED"].iter().any(|w| {
            l.strip_prefix(w).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    };
    text.lines().map(str::trim).rfind(|l| is_verdict(l)).map_or_else(|| last_line(text), str::to_owned)
}

/// The last `test result:` line of cargo, the totals added over every test program.
fn cargo_verdict(text: &str) -> String {
    let count = qlib::re::Re::new(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", 0);
    let Ok(count) = count else { return last_line(text) };
    let mut sum = [0u64; 3];
    let mut seen = false;
    for line in text.lines() {
        if let Some(m) = count.match_start(line) {
            seen = true;
            for (i, total) in sum.iter_mut().enumerate() {
                *total += m.group_str(i + 1).parse::<u64>().unwrap_or(0);
            }
        }
    }
    if seen {
        format!("cargo test: {} passed, {} failed, {} ignored", sum[0], sum[1], sum[2])
    } else {
        last_line(text)
    }
}

/// `FAIL: test_x (mod.Class.test_x)` lines of the unittest summary, or `FAIL: name` of each failed cargo test,
/// in order, each once.
fn failed_cases(text: &str) -> Vec<String> {
    let unit = qlib::re::Re::new(r"^(FAIL|ERROR|UNEXPECTED SUCCESS): \w+ \([\w.]+\)( \(.*\))?$", 0);
    let rust = qlib::re::Re::new(r"^test (\S+)( - should panic)? \.\.\. FAILED$", 0);
    let (Ok(unit), Ok(rust)) = (unit, rust) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim) {
        let case = if unit.is_match(line) {
            line.to_owned()
        } else if let Some(m) = rust.match_start(line) {
            format!("FAIL: {}", m.group_str(1))
        } else {
            continue;
        };
        if !out.contains(&case) {
            out.push(case);
        }
    }
    out
}

/// `(first test, count, reason)` from the output of `unittest -v`, one entry per distinct reason. When the verdict
/// line counts more skipped tests than were read, one more entry says so.
fn skipped_tests(text: &str) -> Vec<(String, u64, String)> {
    let re = |p: &str| qlib::re::Re::new(p, 0).ok();
    let (Some(skipped), Some(test_name), Some(doc_skipped), Some(total)) = (
        re(r"^(\w+) \(([\w.]+)\).*\bskipped '(.*)'\s*$"),
        re(r"^(\w+) \(([\w.]+)\)\s*$"),
        re(r"\.\.\. skipped '(.*)'\s*$"),
        re(r"\bskipped=(\d+)"),
    ) else {
        return Vec::new();
    };
    let full = |short: &str, long: &str| {
        if long.ends_with(&format!(".{short}")) { long.to_owned() } else { format!("{long}.{short}") }
    };
    let mut found: Vec<(String, u64, String)> = Vec::new();
    let mut named: Option<String> = None;
    let mut read = 0;
    for line in text.lines().map(str::trim) {
        let (name, why) = if let Some(m) = skipped.match_start(line) {
            (full(m.group_str(1), m.group_str(2)), m.group_str(3).to_owned())
        } else {
            let doc = doc_skipped.search(line);
            if let Some(n) = test_name.match_start(line) {
                named = Some(full(n.group_str(1), n.group_str(2)));
                continue;
            }
            match (doc, named.take()) {
                (Some(d), Some(name)) => (name, d.group_str(1).to_owned()),
                _ => continue,
            }
        };
        named = None;
        read += 1;
        match found.iter_mut().find(|(_, _, r)| *r == why) {
            Some(entry) => entry.1 += 1,
            None => found.push((name, 1, why)),
        }
    }
    if let Some(m) = total.search(&test_verdict(text)) {
        let all: u64 = m.group_str(1).parse().unwrap_or(0);
        if all > read {
            found.push((format!("{} test(s)", all - read), 1, "reason not read from the unittest output".to_owned()));
        }
    }
    found
}

/// The root of the git clone at `root`: `Err` = why the git steps are skipped.
fn clone_of(root: &Path) -> Result<PathBuf, &'static str> {
    let git = proc::which("git").ok_or("git not found")?;
    let (code, out) = run(&git, &strings(&["-C", &root.to_string_lossy(), "rev-parse", "--show-toplevel"]), root, &[]);
    let top = out.trim().lines().last().unwrap_or_default();
    let same = |a: &Path, b: &Path| {
        let norm = |p: &Path| qlib::fs::normcase(&qlib::fs::realpath(p).to_string_lossy());
        norm(a) == norm(b)
    };
    if code != 0 || top.is_empty() || !same(Path::new(top), root) {
        return Err("not a git clone");
    }
    Ok(git)
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_path: &Path) -> bool {
    true
}

/// `core.hooksPath` must be `tools/githooks` and (not on Windows) the three hooks executable.
fn hooks_step(root: &Path) -> Outcome {
    let git = match clone_of(root) {
        Ok(git) => git,
        Err(why) => return Outcome::new("hooks", None, format!("hooks: SKIP - {why}")),
    };
    let (_, out) = run(&git, &strings(&["-C", &root.to_string_lossy(), "config", "core.hooksPath"]), root, &[]);
    let value = out.trim().replace('\\', "/");
    let value = value.trim_end_matches('/');
    if value != "tools/githooks" {
        // the value is not printed: it can be a machine path, and this line can reach a CI log
        let what = if value.is_empty() { "not set" } else { "another folder" };
        return Outcome::new(
            "hooks",
            Some(1),
            format!(
                "hooks: FAIL - git config core.hooksPath is {what}, not tools/githooks; run \
                 'git config core.hooksPath tools/githooks', do not push"
            ),
        );
    }
    let idle: Vec<&str> =
        HOOKS.iter().filter(|h| !executable(&root.join("tools").join("githooks").join(h))).copied().collect();
    if !idle.is_empty() {
        return Outcome::new("hooks", Some(1), format!("hooks: FAIL - not executable: {} (chmod +x)", idle.join(", ")));
    }
    Outcome::new("hooks", Some(0), "hooks: OK - core.hooksPath tools/githooks")
}

/// `(folder that must exist, source, copy, label)`; a source of `None` is a file the copy has and `shared/` lacks.
type SharedCopy = (PathBuf, Option<PathBuf>, PathBuf, String);

/// Every file `shared/sync-map.json` covers. `Err` = why the map cannot be read.
fn shared_copies(root: &Path) -> Result<Vec<SharedCopy>, String> {
    use qlib::pyjson::Value;
    let shared = root.join("shared");
    let map = repo_lib::read_json(&shared.join("sync-map.json")).map_err(|e| e.msg)?;
    let text = |v: &Value, key: &str| {
        v.get(key).and_then(Value::as_str).map(str::to_owned).ok_or(format!("sync-map.json: an entry has no {key}"))
    };
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    let under = |base: &Path, rel: &str| rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part));
    let mut jobs = Vec::new(); // (folder that must exist, source, copy, label)
    for item in list(map.get("files")) {
        let (src, dest) = (text(&item, "src")?, text(&item, "dest")?);
        let mut plugins = list(item.get("plugins"));
        if plugins.is_empty() {
            plugins = list(map.get("plugins"));
        }
        for plugin in plugins.iter().filter_map(Value::as_str) {
            let folder = root.join("plugins").join(plugin);
            let copy = under(&folder, &dest);
            jobs.push((folder, under(&shared, &src), copy, format!("plugins/{plugin}/{dest}")));
        }
    }
    for item in list(map.get("extra")) {
        let (src, dest) = (text(&item, "src")?, text(&item, "dest")?);
        let copy = under(root, &dest);
        let owner = copy.parent().and_then(Path::parent).unwrap_or(root).to_path_buf();
        jobs.push((owner, under(&shared, &src), copy, dest));
    }
    let mut out = Vec::new();
    for (owner, src, copy, label) in jobs {
        if !src.is_dir() {
            out.push((owner, Some(src), copy, label));
            continue;
        }
        let have = repo_lib::walk_files(&src);
        for rel in &have {
            out.push((owner.clone(), Some(under(&src, rel)), under(&copy, rel), format!("{label}/{rel}")));
        }
        if copy.is_dir() {
            for rel in repo_lib::walk_files(&copy).iter().filter(|r| !have.contains(r)) {
                out.push((owner.clone(), None, under(&copy, rel), format!("{label}/{rel}")));
            }
        }
    }
    Ok(out)
}

/// The copies of `shared/` in the plugins match their source (SHA-256); `None` while the tree has no map.
fn sync_step(root: &Path) -> Option<Outcome> {
    if !root.join("shared").join("sync-map.json").is_file() {
        return None;
    }
    let mut bad = Vec::new();
    let mut count = 0;
    match shared_copies(root) {
        Ok(copies) => {
            count = copies.len();
            for (owner, src, copy, label) in copies {
                if !owner.is_dir() {
                    let rel = owner.strip_prefix(root).map(qlib::fs::as_posix).unwrap_or_default();
                    bad.push(format!("{rel}: target folder missing"));
                    continue;
                }
                let Some(src) = src else {
                    bad.push(format!("extra file in a shared copy: {label}"));
                    continue;
                };
                match (qlib::hash::sha256_file(&src), qlib::hash::sha256_file(&copy)) {
                    (Err(_), _) => bad.push(format!("source in shared/ cannot be read, for: {label}")),
                    (Ok(a), Ok(b)) if a == b => {}
                    (Ok(_), _) if copy.is_file() => bad.push(format!("differs from shared/: {label}")),
                    (Ok(_), _) => bad.push(format!("missing: {label}")),
                }
            }
        }
        Err(why) => bad.push(why),
    }
    let code = i32::from(!bad.is_empty());
    let mut lines: Vec<String> = bad.iter().map(|b| format!("ERROR {b}")).collect();
    lines.push(format!(
        "sync-shared: {} ({} error(s), 0 warning(s)) - {count} copies checked",
        if code == 0 { "OK" } else { "FAIL" },
        bad.len()
    ));
    Some(Outcome::new("sync-shared", Some(code), lines.join("\n")))
}

/// The lines `<sha256>  <path in bin/>` of `boot/SHA256SUMS`.
fn boot_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once("  "))
        .map(|(hash, name)| (hash.trim().to_owned(), name.trim().to_owned()))
        .collect()
}

/// `SOURCE` must end in the release tag of the bundle version; `SHA256SUMS` must match the files of `boot/` it
/// names; before a release it must also name both programs.
fn boot_files(root: &Path, release: bool) -> Vec<String> {
    let boot = root.join("plugins").join("q-core").join("boot");
    let mut bad = Vec::new();
    let version = repo_lib::read_json(&root.join(".claude-plugin").join("marketplace.json"))
        .ok()
        .and_then(|v| v.pointer("/metadata/version").and_then(|v| v.as_str()).map(str::to_owned));
    match (version, repo_lib::read_text(&boot.join("SOURCE"))) {
        (Some(v), Ok(source)) => {
            if !source.trim().ends_with(&format!("/releases/download/v{v}")) {
                bad.push(format!("boot/SOURCE does not name the release tag v{v}"));
            }
        }
        (None, _) => bad.push("marketplace.json has no metadata.version".to_owned()),
        (_, Err(_)) => bad.push("boot/SOURCE missing".to_owned()),
    }
    let Ok(sums) = repo_lib::read_text(&boot.join("SHA256SUMS")) else {
        bad.push("boot/SHA256SUMS missing".to_owned());
        return bad;
    };
    let sums = boot_sums(&sums);
    for (hash, name) in &sums {
        if (name == "q" || name == "SOURCE")
            && qlib::hash::sha256_file(&boot.join(name)).ok().as_ref() != Some(hash)
        {
            bad.push(format!("boot/SHA256SUMS: the line of {name} does not match boot/{name}"));
        }
    }
    let programs: &[&str] = if release { &["q", "SOURCE", "q.exe", "linux-x64/q"] } else { &["q", "SOURCE"] };
    for need in programs {
        if !sums.iter().any(|(_, name)| name == need) {
            bad.push(format!("boot/SHA256SUMS: no line for {need}"));
        }
    }
    bad
}

/// The start files of q-core; `None` while the tree has no `plugins/q-core/boot/`.
fn boot_step(root: &Path, release: bool) -> Option<Outcome> {
    if !root.join("plugins").join("q-core").join("boot").is_dir() {
        return None;
    }
    let mut bad = boot_files(root, release);
    let mut git_part = String::new();
    match clone_of(root) {
        Ok(git) => {
            let args = strings(&["-C", &root.to_string_lossy(), "ls-files", "-s", "--", "plugins/q-core"]);
            let (code, out) = run(&git, &args, root, &[]);
            if code != 0 {
                bad.push("git ls-files failed".to_owned());
            }
            let mut launcher = None;
            for line in out.lines() {
                let Some((head, rel)) = line.split_once('\t') else { continue };
                if rel == "plugins/q-core/boot/q" {
                    launcher = Some(head.starts_with("100755 "));
                } else if rel.starts_with("plugins/q-core/bin/") {
                    bad.push(format!("{rel}: bin/ is built at run time and must not be in git"));
                }
            }
            match launcher {
                Some(true) => {}
                Some(false) => bad.push("plugins/q-core/boot/q: not 100755 in git (git update-index --chmod=+x)".to_owned()),
                None => bad.push("plugins/q-core/boot/q: not in git".to_owned()),
            }
        }
        Err(why) => git_part = format!(" (git modes not checked: {why})"),
    }
    let code = i32::from(!bad.is_empty());
    let mut lines: Vec<String> = bad.iter().map(|b| format!("ERROR {b}")).collect();
    lines.push(format!("boot: {} - {} problem(s){git_part}", if code == 0 { "OK" } else { "FAIL" }, bad.len()));
    Some(Outcome::new("boot", Some(code), lines.join("\n")))
}

fn has_tests(folder: &Path) -> bool {
    repo_lib::list_dir(folder).iter().any(|n| n.starts_with("test_") && n.ends_with(".py"))
}

/// `(step name, folder)`: tools/tests, then `plugins/<name>/tests` of every plugin that has `test_*.py`.
fn test_folders(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let tools = root.join("tools").join("tests");
    if has_tests(&tools) {
        out.push(("tests".to_owned(), tools));
    }
    for name in repo_lib::list_dir(&root.join("plugins")) {
        let folder = root.join("plugins").join(&name).join("tests");
        if folder.is_dir() && has_tests(&folder) {
            out.push((format!("tests:{name}"), folder));
        }
    }
    out
}

/// A Python 3.8 or newer: the program and its first arguments.
fn find_python() -> Option<(PathBuf, Vec<String>)> {
    let probe = "import sys; sys.exit(0 if sys.version_info >= (3, 8) else 1)";
    for (name, first) in [("python3", None), ("python", None), ("py", Some("-3"))] {
        let Some(path) = proc::which(name) else { continue };
        if path.to_string_lossy().contains("WindowsApps") {
            continue; // the Windows store alias, not a real Python
        }
        let head: Vec<String> = first.iter().map(|s: &&str| (*s).to_owned()).collect();
        let mut args = head.clone();
        args.extend(strings(&["-c", probe]));
        if run(&path, &args, Path::new("."), &[]).0 == 0 {
            return Some((path, head));
        }
    }
    None
}

fn python_tests(root: &Path, results: &mut Vec<Outcome>) {
    let folders = test_folders(root);
    if folders.is_empty() {
        return;
    }
    let Some((python, head)) = find_python() else {
        results.push(Outcome::new("tests", Some(1), "tests: FAIL - the tree has Python tests and no Python 3.8+ was found"));
        return;
    };
    let env = [
        ("PYTHONUTF8", "1".to_owned()),
        ("PYTHONIOENCODING", "utf-8".to_owned()),
        ("PYTHONDONTWRITEBYTECODE", "1".to_owned()),
    ];
    for (name, folder) in folders {
        let mut args = head.clone();
        args.extend(strings(&["-I", "-B", "-m", "unittest", "discover", "-v", "-s"]));
        args.push(folder.to_string_lossy().into_owned());
        args.extend(strings(&["-p", "test_*.py"]));
        let (code, out) = run(&python, &args, root, &env);
        results.push(Outcome::new(name, Some(code), out));
    }
}

/// `cargo test` of the workspace in `rust/`, when the tree has one.
fn rust_tests(root: &Path, results: &mut Vec<Outcome>) {
    let workspace = root.join("rust");
    if !workspace.join("Cargo.toml").is_file() {
        return;
    }
    let Some(cargo) = proc::which("cargo") else {
        results.push(Outcome::new("rust", Some(1), "rust: FAIL - the tree has a Rust workspace and cargo was not found"));
        return;
    };
    let mut args = strings(&["test", "--locked", "--workspace", "--no-fail-fast"]);
    // Windows cannot replace a program that runs: when this qdev lives in the workspace target, build apart.
    if cfg!(windows) && proc::self_exe().is_ok_and(|me| me.starts_with(&workspace)) {
        args.push("--target-dir".to_owned());
        args.push(workspace.join("target").join("check").to_string_lossy().into_owned());
    }
    let (code, out) = run(&cargo, &args, &workspace, &[("CARGO_TERM_COLOR", "never".to_owned())]);
    results.push(Outcome::new("rust", Some(code), out));
}

fn zip_step(zips: &[String]) -> Outcome {
    let mut lines = Vec::new();
    for zip in zips {
        let path = Path::new(zip);
        let name = repo_lib::base_name(path);
        match package::check_run_bits(path) {
            Ok(bad) => lines.extend(bad.into_iter().map(|b| format!("ERROR {name}: {b}"))),
            Err(e) => lines.push(format!("ERROR {name}: {}", e.msg)),
        }
    }
    let code = i32::from(!lines.is_empty());
    lines.push(format!("zip: {} - {} zip(s) read back", if code == 0 { "OK" } else { "FAIL" }, zips.len()));
    Outcome::new("zip", Some(code), lines.join("\n"))
}

fn binary_step(programs: &[String], terms: Option<&Path>) -> Outcome {
    if programs.is_empty() {
        return Outcome::new("binary", None, "binary: SKIP - no built program given (--binary)");
    }
    let mut lines = Vec::new();
    for program in programs {
        let path = Path::new(program);
        let name = repo_lib::base_name(path);
        let hits = qlib::fs::read_bytes(path).and_then(|b| scan_terms::release_binary_hits(&b, terms));
        match hits {
            Ok(hits) => lines.extend(hits.into_iter().map(|h| format!("ERROR {name}: {h}"))),
            Err(e) => lines.push(format!("ERROR {name}: {}", e.msg)),
        }
    }
    let code = i32::from(!lines.is_empty());
    lines.push(format!("binary: {} - {} program(s) scanned", if code == 0 { "OK" } else { "FAIL" }, programs.len()));
    Outcome::new("binary", Some(code), lines.join("\n"))
}

fn claude_step(root: &Path, verbose: bool) -> Outcome {
    let Some(claude) = proc::which("claude") else {
        return Outcome::new("claude", Some(1), "claude: FAIL - the claude command is not on PATH");
    };
    let mut targets = vec![root.to_path_buf()];
    targets.extend(repo_lib::list_dir(&root.join("plugins")).iter().map(|n| root.join("plugins").join(n)));
    let mut bad = 0;
    let mut lines = Vec::new();
    for target in targets {
        let args = strings(&["plugin", "validate", &target.to_string_lossy()]);
        let (code, out) = run(&claude, &args, root, &[]);
        bad += i32::from(code != 0);
        let rel = qlib::fs::relpath(&target, root).unwrap_or_else(|_| ".".to_owned());
        lines.push(format!("{rel}: exit {code}"));
        if code != 0 || verbose {
            lines.push(out.trim().to_owned());
        }
    }
    lines.push(format!("claude: {}", if bad == 0 { "OK" } else { "FAIL" }));
    Outcome::new("claude", Some(i32::from(bad != 0)), lines.join("\n"))
}

fn default_log() -> PathBuf {
    match std::env::var_os("QKIT_CHECK_LOG") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => std::env::temp_dir().join("qkit-check.log"),
    }
}

/// The full output of every step (UTF-8, LF).
fn write_log(path: &Path, results: &[Outcome], summary: &str) -> Result<(), String> {
    let mut text = String::new();
    for r in results {
        let status = if r.code == Some(0) { "ok" } else { r.status() };
        let out = r.out.replace("\r\n", "\n");
        text.push_str(&format!("===== {} [{status}] =====\n{}\n\n", r.name, out.trim_end()));
    }
    text.push_str(summary);
    text.push('\n');
    let folder = qlib::fs::abspath(path);
    if let Some(folder) = folder.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.kind().to_string())?;
    }
    std::fs::write(path, text).map_err(|e| e.kind().to_string())
}

/// `qdev check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(args) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let root = repo_lib::repo_root(args.value("root"));
    let release = args.flag("release");
    let verbose = args.flag("verbose");
    let require_terms = args.flag("require-terms");
    let me = proc::self_exe()?;
    let root_text = root.to_string_lossy().into_owned();
    let mut results = Vec::new();

    for (name, words) in STEPS {
        if *name == "rename-map" {
            results.extend(sync_step(&root));
        }
        if *name == "rules-pack" && !["shared/rules", "rust/shared/rules"].iter().any(|d| root.join(d).is_dir()) {
            continue;
        }
        let mut cmd = strings(words);
        if release {
            match *name {
                "readme" | "rules" => cmd.push("--strict".to_owned()),
                "tag" => cmd.push("--require".to_owned()),
                _ => {}
            }
        }
        if *name == "tag" {
            for tag in args.values("tag") {
                cmd.extend(["--tag".to_owned(), tag.clone()]);
            }
        }
        cmd.extend(["--root".to_owned(), root_text.clone()]);
        let (code, out) = run(&me, &cmd, &root, &[]);
        results.push(Outcome::new(*name, Some(code), out));
    }
    results.extend(boot_step(&root, release));

    if !args.flag("no-tests") {
        python_tests(&root, &mut results);
        rust_tests(&root, &mut results);
    }

    let terms = match args.value("terms") {
        Some(t) => t.to_owned(),
        None => std::env::var("AI_SKILLS_TERMS").unwrap_or_default(),
    };
    let terms = (!terms.is_empty() && Path::new(&terms).is_file()).then(|| PathBuf::from(terms));
    if let Some(list) = &terms {
        let cmd = strings(&["scan-terms", &root_text, "--terms", &qlib::fs::abspath(list).to_string_lossy()]);
        let (code, out) = run(&me, &cmd, &root, &[]);
        results.push(Outcome::new("privacy", Some(code), out));
    } else if require_terms {
        results.push(Outcome::new(
            "privacy",
            Some(1),
            "privacy: FAIL - no word list (--terms or AI_SKILLS_TERMS); do not commit",
        ));
    } else {
        results.push(Outcome::new("privacy", None, "privacy: SKIP - no word list given"));
    }
    if require_terms {
        results.push(hooks_step(&root));
    }

    if !args.values("zip").is_empty() {
        results.push(zip_step(args.values("zip")));
    }
    let programs = args.values("binary");
    if release || !programs.is_empty() {
        results.push(binary_step(programs, terms.as_deref()));
    }
    if args.flag("with-claude") {
        results.push(claude_step(&root, verbose));
    }

    let mut failed = 0;
    for r in &results {
        let is_test = r.is_test();
        let cases = if is_test && r.failed() { failed_cases(&r.out) } else { Vec::new() };
        // a failed test step prints its case names, not its whole output (the log has the whole output)
        if verbose || (r.failed() && !is_test) {
            qlib::out::line(r.out.trim_end());
        }
        failed += u32::from(r.failed());
        let verdict = match r.name.as_str() {
            "rust" => cargo_verdict(&r.out),
            _ if is_test => test_verdict(&r.out),
            _ => last_line(&r.out),
        };
        qlib::out::line(&format!("[{:<4}] {:<12} {verdict}", r.status(), r.name));
        for case in &cases {
            qlib::out::line(&format!("[FAIL] {:<12} {case}", r.name));
        }
        if is_test && r.failed() && cases.is_empty() {
            qlib::out::line(&format!("[FAIL] {:<12} no failed case read from the output; see the log", r.name));
        }
        if is_test {
            for (first, count, reason) in skipped_tests(&r.out) {
                let more = if count > 1 { format!(" (+{} more)", count - 1) } else { String::new() };
                qlib::out::line(&format!("[SKIP] {:<12} {first}{more}: {reason}", r.name));
            }
        }
    }
    let summary = format!(
        "check: {} ({} step(s), {failed} failed)",
        if failed == 0 { "OK" } else { "FAIL" },
        results.len()
    );
    if !args.flag("no-log") {
        let path = args.value("log").map_or_else(default_log, PathBuf::from);
        match write_log(&path, &results, &summary) {
            Ok(()) => qlib::out::line(&format!("log: {}", path.display())),
            Err(why) => qlib::out::line(&format!("log: not written ({why})")),
        }
    }
    qlib::out::line(&summary);
    Ok(i32::from(failed != 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "test_green (test_a.A.test_green) ... ok
test_red_one (test_a.A.test_red_one) ... FAIL
======================================================================
FAIL: test_red_one (test_a.A.test_red_one)
----------------------------------------------------------------------
Traceback (most recent call last):
FAIL: this line of a test's own output is not a case name
ERROR: test_boom (test_a.A.test_boom)
ERROR: setUpClass (test_a.C)
FAIL: test_sub (test_a.A.test_sub) (n=2)
FAIL: test_red_one (test_a.A.test_red_one)
";

    #[test]
    fn every_failed_case_is_read_once_with_its_subtest() {
        assert_eq!(
            failed_cases(SAMPLE),
            [
                "FAIL: test_red_one (test_a.A.test_red_one)",
                "ERROR: test_boom (test_a.A.test_boom)",
                "ERROR: setUpClass (test_a.C)",
                "FAIL: test_sub (test_a.A.test_sub) (n=2)",
            ]
        );
        assert!(failed_cases("Ran 3 tests in 0.1s\n\nOK\n").is_empty());
        assert_eq!(failed_cases("test a::b ... FAILED\ntest a::c ... ok\n"), ["FAIL: a::b"]);
    }

    #[test]
    fn verdicts() {
        assert_eq!(test_verdict("Ran 1 test\n\nOK (skipped=1)\nnoise\n"), "OK (skipped=1)");
        assert_eq!(test_verdict("OKAY\nlast\n"), "last");
        let cargo = "test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0\n";
        assert_eq!(cargo_verdict(cargo), "cargo test: 3 passed, 1 failed, 1 ignored");
    }

    #[test]
    fn skipped_tests_are_grouped_by_reason_and_never_lost() {
        let text = "test_a (m.C.test_a) ... skipped 'no pwsh'\ntest_b (m.C.test_b) ... skipped 'no pwsh'\n\
                    test_c (m.C.test_c)\nA docstring ... skipped 'windows only'\n\nOK (skipped=4)\n";
        let got = skipped_tests(text);
        assert_eq!(got[0], ("m.C.test_a".to_owned(), 2, "no pwsh".to_owned()));
        assert_eq!(got[1], ("m.C.test_c".to_owned(), 1, "windows only".to_owned()));
        assert_eq!(got[2].0, "1 test(s)");
    }

    #[test]
    fn sums_lines() {
        assert_eq!(boot_sums("# c\n\naa  q\nbb  linux-x64/q\n"), [
            ("aa".to_owned(), "q".to_owned()),
            ("bb".to_owned(), "linux-x64/q".to_owned())
        ]);
    }
}
