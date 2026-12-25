//! Port of tools/check.py: the one check to run before every commit and in CI.
//!
//! Each check runs as a child of this program (`qdev <step> --root R`).
//! Steps that check.py did not have:
//! - `rules-pack` checks the rule packs, and runs only while the tree has `shared/rules` or `rust/shared/rules`;
//! - `boot`: the start files in `plugins/q-core/boot/`: the launcher `q` is `100755` in git, `SOURCE` names the tag
//!   of this version, `SHA256SUMS` matches, `bin/` (built at run time) is not in git;
//! - `rust`: `cargo test` of the workspace in `rust/`, when the tree has one;
//! - `zip` (`--zip`) reads a release zip back, `binary` (`--binary`, or `--release`) scans built programs.

use crate::repo_lib;
use crate::{package, scan_terms};
use qlib::args::{Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::proc;
use std::path::{Path, PathBuf};

const STEPS: &[(&str, &[&str])] = &[
    ("frontmatter", &["frontmatter-check"]),
    ("skill-table", &["skill-table", "--check"]),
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
    ("docs", &["docs-check"]),
    ("readme", &["readme-check"]),
    ("tag", &["tag-check"]),
];
const HOOKS: [&str; 3] = ["pre-commit", "commit-msg", "pre-push"];

const SPEC: Spec = Spec::new(
    "qdev check",
    &[
        Opt::value("root").help("repository root (default: the one that holds the current folder)"),
        Opt::flag("no-tests").help("skip the Rust tests (cargo test)"),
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
        self.name == "rust"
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

/// Passed, failed and ignored tests, added over every `test result:` line of cargo; `None` = no such line.
fn cargo_counts(text: &str) -> Option<[usize; 3]> {
    let count = qlib::re::Re::new(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", 0).ok()?;
    let mut sum = None;
    for m in text.lines().filter_map(|l| count.match_start(l)) {
        for (i, total) in sum.get_or_insert([0; 3]).iter_mut().enumerate() {
            *total += m.group_str(i + 1).parse::<usize>().unwrap_or(0);
        }
    }
    sum
}

fn cargo_verdict(text: &str) -> String {
    match cargo_counts(text) {
        Some([passed, failed, ignored]) => format!("cargo test: {passed} passed, {failed} failed, {ignored} ignored"),
        None => last_line(text),
    }
}

/// The name of each failed test, in order, each once.
fn failed_cases(text: &str) -> Vec<String> {
    let Ok(failed) = qlib::re::Re::new(r"^test (.+?)( - should panic)? \.\.\. FAILED$", 0) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for m in text.lines().filter_map(|l| failed.match_start(l.trim())) {
        let case = m.group_str(1).to_owned();
        if !out.contains(&case) {
            out.push(case);
        }
    }
    out
}

/// `(first test, count, reason)` of the ignored tests, one entry per distinct reason. When the `test result:` lines
/// count more ignored tests than were read, one more entry says so.
fn skipped_tests(text: &str) -> Vec<(String, usize, String)> {
    let Ok(ignored) = qlib::re::Re::new(r"^test (.+?) \.\.\. ignored(?:, (.*))?$", 0) else { return Vec::new() };
    let mut found: Vec<(String, usize, String)> = Vec::new();
    let mut read = 0;
    for m in text.lines().filter_map(|l| ignored.match_start(l.trim())) {
        read += 1;
        let why = m.group(2).unwrap_or("no reason given");
        match found.iter_mut().find(|(_, _, r)| r == why) {
            Some(entry) => entry.1 += 1,
            None => found.push((m.group_str(1).to_owned(), 1, why.to_owned())),
        }
    }
    let all = cargo_counts(text).map_or(0, |[_, _, n]| n);
    if all > read {
        found.push((format!("{} test(s)", all - read), 1, "reason not read from the cargo output".to_owned()));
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

/// `cargo test` of the workspace in `rust/`, when the tree has one.
fn rust_tests(root: &Path) -> Option<Outcome> {
    let workspace = root.join("rust");
    if !workspace.join("Cargo.toml").is_file() {
        return None;
    }
    let Some(cargo) = proc::which("cargo") else {
        return Some(Outcome::new("rust", Some(1), "rust: FAIL - the tree has a Rust workspace and cargo was not found"));
    };
    let mut args = strings(&["test", "--locked", "--workspace", "--no-fail-fast"]);
    // Windows cannot replace a program that runs: when this qdev lives in the workspace target, build apart.
    if cfg!(windows) && proc::self_exe().is_ok_and(|me| me.starts_with(&workspace)) {
        args.push("--target-dir".to_owned());
        args.push(workspace.join("target").join("check").to_string_lossy().into_owned());
    }
    let (code, out) = run(&cargo, &args, &workspace, &[("CARGO_TERM_COLOR", "never".to_owned())]);
    Some(Outcome::new("rust", Some(code), out))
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

const PROGRAM_SPEC: Spec = Spec::new(
    "qdev program-check",
    &[Opt::value("terms").help("private word list (default: AI_SKILLS_TERMS; without one only paths are looked for)")],
    &[Pos::one_or_more("program").help("built program to scan for private words and machine paths")],
);

/// `qdev program-check <program>...`: the step `binary` of `qdev check` alone.
pub fn program_main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&PROGRAM_SPEC, argv)? else { return Ok(0) };
    let terms = a.value("terms").map(str::to_owned).or_else(|| std::env::var("AI_SKILLS_TERMS").ok());
    let terms = terms.filter(|t| !t.is_empty()).map(PathBuf::from);
    let step = binary_step(Path::new("."), a.pos_all("program"), terms.as_deref(), false);
    qlib::out::line(&step.out);
    Ok(i32::from(step.failed()))
}

/// The names of the two programs: on the Release, and in `boot/SHA256SUMS`.
const PROGRAMS: [(&str, &str); 2] = [("q-windows-x64.exe", "q.exe"), ("q-linux-x64", "linux-x64/q")];

/// The two files that go on the Release must be the ones whose hashes the users get.
fn published_bytes(root: &Path, programs: &[String]) -> Vec<String> {
    let sums = root.join("plugins").join("q-core").join("boot").join("SHA256SUMS");
    let sums = boot_sums(&repo_lib::read_text(&sums).unwrap_or_default());
    let mut bad = Vec::new();
    for (asset, row) in PROGRAMS {
        let Some(program) = programs.iter().find(|p| repo_lib::base_name(Path::new(p)) == asset) else {
            bad.push(format!("ERROR {asset}: a release needs it (--binary <folder>/{asset})"));
            continue;
        };
        let have = qlib::hash::sha256_file(Path::new(program)).ok();
        if have.is_none() || sums.iter().find(|(_, name)| name == row).map(|(hash, _)| hash) != have.as_ref() {
            bad.push(format!("ERROR {asset}: its SHA-256 is not the line of {row} in boot/SHA256SUMS"));
        }
    }
    bad
}

fn binary_step(root: &Path, programs: &[String], terms: Option<&Path>, release: bool) -> Outcome {
    if programs.is_empty() && !release {
        return Outcome::new("binary", None, "binary: SKIP - no built program given (--binary)");
    }
    let allow = match std::env::var("AI_SKILLS_ALLOW") {
        Ok(list) if !list.is_empty() => match scan_terms::load_allow(Path::new(&list)) {
            Ok(allow) => allow,
            Err(e) => return Outcome::new("binary", Some(2), format!("binary: FAIL - {}", e.msg)),
        },
        _ => Vec::new(),
    };
    let mut lines = if release { published_bytes(root, programs) } else { Vec::new() };
    for program in programs {
        let path = Path::new(program);
        let name = repo_lib::base_name(path);
        let hits = qlib::fs::read_bytes(path).and_then(|b| scan_terms::release_binary_scan(&b, terms, &name, &allow));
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
        results.extend(rust_tests(&root));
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
        results.push(binary_step(&root, programs, terms.as_deref(), release));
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
        let verdict = if is_test { cargo_verdict(&r.out) } else { last_line(&r.out) };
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

    #[test]
    fn every_failed_case_is_read_once() {
        let sample = "test a::green ... ok\ntest a::red ... FAILED\ntest a::boom - should panic ... FAILED\n\
                      test src/lib.rs - f (line 3) ... FAILED\ntest a::red ... FAILED\nit said: test x ... FAILED\n\
                      test result: FAILED. 1 passed; 3 failed; 0 ignored; 0 measured\n";
        assert_eq!(failed_cases(sample), ["a::red", "a::boom", "src/lib.rs - f (line 3)"]);
        assert!(failed_cases("test a::c ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored\n").is_empty());
    }

    #[test]
    fn verdicts() {
        let cargo = "test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0\n";
        assert_eq!(cargo_verdict(cargo), "cargo test: 3 passed, 1 failed, 1 ignored");
        assert_eq!(cargo_verdict("error: could not compile\n\n"), "error: could not compile");
    }

    #[test]
    fn skipped_tests_are_grouped_by_reason_and_never_lost() {
        let text = "test a ... ignored, no pwsh\ntest b ... ignored, no pwsh\ntest c ... ignored\n\
                    test result: ok. 0 passed; 0 failed; 4 ignored; 0 measured\n";
        let got = skipped_tests(text);
        assert_eq!(got[0], ("a".to_owned(), 2, "no pwsh".to_owned()));
        assert_eq!(got[1], ("c".to_owned(), 1, "no reason given".to_owned()));
        assert_eq!(got[2].0, "1 test(s)");
        assert_eq!(got.len(), 3);
    }

    #[test]
    fn sums_lines() {
        assert_eq!(boot_sums("# c\n\naa  q\nbb  linux-x64/q\n"), [
            ("aa".to_owned(), "q".to_owned()),
            ("bb".to_owned(), "linux-x64/q".to_owned())
        ]);
    }
}
