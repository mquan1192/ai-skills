//! `q setup` end to end on scratch projects: a small Q Kit source tree with a stand-in `bin/`, no network, no real `q`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use qlib::hash::sha256_hex;
use qlib::pyjson::{self, Value};
use qlib::time::Clock;
use qlib::{fs as qfs, out, zipx};
use qsetup::core::{self, InstallError, Owned, Package, Src, plug};
use qsetup::env::{self, Machine};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const V: &str = qlib::VERSION;

/// A scratch folder, removed at the end of the test.
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Tmp {
        Tmp(qfs::realpath(&qfs::temp_dir("qsetup-test-").unwrap()))
    }
    fn dir(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}
fn get(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|_| panic!("missing {rel}"))
}
fn json(root: &Path, rel: &str) -> Value {
    pyjson::loads(&get(root, rel)).unwrap()
}

/// path → SHA-256 of every file, without the backup folders.
fn tree(root: &Path) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    qfs::walk(root, &mut |w| {
        for f in w.files {
            let rel = qfs::as_posix(w.dir.join(f).strip_prefix(root).unwrap());
            if !rel.starts_with(".qkit-backup/") && !rel.contains("/backup/") {
                m.insert(rel, sha256_hex(&std::fs::read(w.dir.join(f)).unwrap()));
            }
        }
    });
    m
}

fn manifest(plugin: &Path) {
    let rows: Vec<String> = tree(plugin).iter().map(|(k, h)| format!("{k:?}: {{\"sha256\": \"{h}\"}}")).collect();
    put(plugin, "MANIFEST.json", format!("{{\"files\": {{{}}}}}", rows.join(", ")));
}

/// The binary in `bin/` of the machine that runs the tests, and one of another machine.
const OWN: &str = if cfg!(windows) {
    "q.exe"
} else if cfg!(target_arch = "aarch64") {
    "linux-arm64/q"
} else {
    "linux-x64/q"
};
const OTHER: &str = if cfg!(windows) { "linux-x64/q" } else { "q.exe" };
const OTHER_TARGET: &str = if cfg!(windows) { "linux-x64" } else { "windows-x64" };
const OTHER_ASSET: &str = if cfg!(windows) { "q-linux-x64" } else { "q-windows-x64.exe" };

/// `bin/` as the bootstrap makes it: `SHA256SUMS` lists the binary of every platform (`exe`), the folder holds only
/// the one of this machine.
fn bin(root: &Path, exe: &[u8]) {
    let mut sums = String::new();
    for (f, data) in [("q", &b"launcher"[..]), ("SOURCE", b"# base\n"), ("q.exe", exe), ("linux-x64/q", exe), (OWN, exe)] {
        if !sums.contains(&format!("  {f}\n")) {
            sums += &format!("{}  {f}\n", sha256_hex(data));
        }
        if f == OWN || matches!(f, "q" | "SOURCE") {
            put(root, &format!("bin/{f}"), data);
        }
    }
    put(root, "bin/SHA256SUMS", sums);
}

/// The router commands of the plugin, and the one-branch form before them.
const ROUTER: &str = r#"echo \' ' <#' >/dev/null; f="${CLAUDE_PLUGIN_ROOT}/bin"; case "${OSTYPE:-}" in msys*|cygwin*) f="$f/q.exe" ;; darwin*) exit 0 ;; *) f="$f/linux-x64/q" ;; esac; [ -x "$f" ] || exit 0; exec "$f" hook --plugin q-core #> | Out-Null; $f = "$env:CLAUDE_PLUGIN_ROOT\bin\q.exe"; if (Test-Path -LiteralPath $f) { & $f hook --plugin q-core }; exit 0"#;
const ROUTER_START: &str = r#"echo \' ' <#' >/dev/null; sh "${CLAUDE_PLUGIN_ROOT}/boot/q-boot.sh" --hook --then hook --plugin q-core; exit 0 #> | Out-Null; $null | & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$env:CLAUDE_PLUGIN_ROOT\boot\q-boot.ps1" -Hook; $f = "$env:CLAUDE_PLUGIN_ROOT\bin\q.exe"; if (Test-Path -LiteralPath $f) { & $f hook --plugin q-core }; exit 0"#;
const ROUTER_OLD: &str = r#"case "${OSTYPE:-}" in msys*|cygwin*) exec "${CLAUDE_PLUGIN_ROOT}/bin/q.exe" hook --plugin q-core ;; *) exec "${CLAUDE_PLUGIN_ROOT}/bin/linux-x64/q" hook --plugin q-core ;; esac"#;

fn router_hooks(core_dir: &Path, start: &str, other: &str) {
    let row = |event: &str, command: &str| {
        format!("\"{event}\": [{{\"hooks\": [{{\"type\": \"command\", \"command\": {}}}]}}]", quoted(command))
    };
    let mut l = vec![row("SessionStart", start)];
    l.extend(["UserPromptSubmit", "PostToolUse", "PostToolUseFailure"].iter().map(|e| row(e, other)));
    put(core_dir, "hooks/hooks.json", format!("{{\"hooks\": {{{}}}}}", l.join(", ")));
}

const PLUGINS: [(&str, &[&str]); 5] = [
    ("q-core", &["doctor"]),
    ("q-kb", &["search", "update", "index", "request"]),
    ("q-flow", &["card", "team"]),
    ("q-write", &["edit", "digest"]),
    ("q-design", &["web", "chart"]),
];

/// The block that `q setup` writes into `CLAUDE.md`, as this repository ships it.
const GUIDE_FILES: [&str; 3] =
    ["templates/CLAUDE-fragment.md", "templates/CLAUDE-fragment.vi.md", "templates/CLAUDE-fragment.ja.md"];

/// A source repository of this version.
fn kit(t: &Tmp, exe: &[u8]) -> PathBuf {
    let repo = t.dir("kit");
    let mut rows = Vec::new();
    for (name, skills) in PLUGINS {
        let root = repo.join("plugins").join(name);
        let about = format!("{{\"name\": \"{name}\", \"version\": \"{V}\", \"description\": \"test\"}}");
        put(&root, ".claude-plugin/plugin.json", about);
        for s in skills {
            put(&root, &format!("skills/{s}/SKILL.md"), format!("---\nname: {s}\ndescription: x\n---\n{s} text\n"));
        }
        rows.push(format!("{{\"name\": \"{name}\", \"source\": \"./plugins/{name}\"}}"));
    }
    rows.push("{\"name\": \"q-lab\", \"tags\": [\"optional\"]}".into());
    put(&repo, "plugins/q-lab/.claude-plugin/plugin.json", format!("{{\"name\": \"q-lab\", \"version\": \"{V}\"}}"));
    put(&repo, ".claude-plugin/marketplace.json", format!("{{\"name\": \"qkit\", \"plugins\": [{}]}}", rows.join(", ")));
    let core_dir = repo.join("plugins/q-core");
    bin(&core_dir, exe);
    router_hooks(&core_dir, ROUTER_START, ROUTER);
    let kb = repo.join("plugins/q-kb");
    for f in ["engine/references/a.md", "templates/pages/p.md", "templates/kb/k.md"] {
        put(&kb, f, f);
    }
    put(&kb, "templates/kb-policy.default.md", "policy\n");
    put(&kb, "templates/request.md", "request\n");
    let flow = repo.join("plugins/q-flow");
    put(&flow, "templates/cards/CARD.md", "# card\n");
    put(&flow, "templates/lead/BOARD.md", "# board\n");
    put(&flow, "templates/roles/LEAD.md", "# lead\n");
    put(&flow, "templates/AGENTS.md", "# agents\n");
    put(&flow, "templates/CLAUDE-fragment.md", "rules\n");
    let compact = "<!-- solo -->\nkeep\n<!-- /solo -->\n<!-- team -->\nkeep all\n<!-- /team -->\n";
    put(&flow, "templates/compact-instructions.md", compact);
    for name in GUIDE_FILES {
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core").join(name);
        put(&core_dir, name, std::fs::read(real).unwrap());
    }
    for (name, _) in PLUGINS {
        manifest(&repo.join("plugins").join(name));
    }
    let map = "{\"entries\": [
        {\"kind\": \"plugin\", \"old\": \"core\", \"new\": \"q-core\", \"since\": \"3.0.0\"},
        {\"kind\": \"plugin\", \"old\": \"kb\", \"new\": \"q-kb\", \"since\": \"3.0.0\"},
        {\"kind\": \"plugin\", \"old\": \"flow\", \"new\": \"q-flow\", \"since\": \"3.0.0\"}]}";
    put(&repo, "shared/rename-map.json", map);
    repo
}

/// This machine as a local one, also when a cloud session runs the tests.
fn here() -> Machine {
    Machine { remote: None, bin_source: None, ..Machine::real() }
}

/// Run `q <words…>`: exit code and everything printed.
fn q(words: &[&str]) -> (i32, String) {
    q_on(here(), words)
}

/// The same on another machine. One at a time: `qlib::out` has one buffer per process.
fn q_on(machine: Machine, words: &[&str]) -> (i32, String) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let argv: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let (o, e, code) = out::capture(|| env::with(machine, || qsetup::dispatch(&argv)));
    (code, e + &o)
}
fn setup(cmd: &str, repo: &Path, target: &Path, extra: &[&str]) -> (i32, String) {
    let (r, t) = (repo.to_string_lossy(), target.to_string_lossy());
    let mut l = vec!["setup", cmd, "--target", &t];
    if matches!(cmd, "plan" | "apply" | "config") {
        l.extend(["--source", &r]);
    }
    l.extend(extra);
    q(&l)
}
fn plugin(word: &str, repo: &Path, target: &Path, extra: &[&str]) -> (i32, String) {
    let (r, t) = (repo.to_string_lossy(), target.to_string_lossy());
    let mut l = vec!["setup", "plugin", word, "--source", &r, "--target", &t];
    l.extend(extra);
    q(&l)
}
fn ok(r: (i32, String)) -> String {
    assert_eq!(r.0, 0, "{}", r.1);
    r.1
}

/// A project with files of its own.
fn project(t: &Tmp) -> PathBuf {
    let p = t.dir("project");
    put(&p, "CLAUDE.md", "# mine\n\nRun `python -I .workflow/scripts/flow.py gate 001`.\n");
    put(&p, ".claude/settings.json", "{\"permissions\": {\"allow\": [\"Bash(ls)\"]}, \"hooks\": {}}\n");
    put(&p, ".claude/skills/own/SKILL.md", "own\n");
    p
}

/// The versions in the root CHANGELOG from 3.0.1 to the one before this: `q setup` must know each of them.
fn released_since_3() -> Vec<String> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../CHANGELOG.md")).unwrap();
    let dated = |l: &str| {
        let (ver, date) = l.strip_prefix("## [")?.split_once("] - ")?;
        (date.starts_with(|c: char| c.is_ascii_digit()) && ver != V).then(|| ver.to_owned())
    };
    let mut out: Vec<String> = text.lines().filter_map(dated).collect();
    let last = out.iter().position(|v| v == "3.0.1").unwrap();
    out.truncate(last + 1);
    out
}

/// A project with a script install of `ver` (3.0.1 or later) that has q-core, q-kb on and q-flow off.
fn with_3x(p: &Path, ver: &str) {
    let rel = if ver == "3.0.1" { ".claude/ai-skills" } else { ".claude/qkit" };
    let dir = p.join(rel).join(format!("v{ver}"));
    let mut rows = Vec::new();
    for n in ["q-core", "q-kb", "q-flow"] {
        put(&dir, &format!("{n}-v{ver}/.claude-plugin/plugin.json"), format!("{{\"version\": \"{ver}\"}}"));
        rows.push(format!("{{\"name\": \"{n}\"}}"));
    }
    let mp = format!("{{\"name\": \"qkit\", \"metadata\": {{\"version\": \"{ver}\"}}, \"plugins\": [{}]}}", rows.join(","));
    put(&dir, ".claude-plugin/marketplace.json", mp);
    put(&dir, "qkit-install.json", format!("{{\"version\": \"{ver}\"}}"));
    let path = dir.to_string_lossy().replace('\\', "/");
    let s = format!(
        "{{\"extraKnownMarketplaces\": {{\"qkit\": {{\"source\": {{\"source\": \"directory\", \"path\": \"{path}\"}}}}}},
          \"enabledPlugins\": {{\"q-core@qkit\": true, \"q-kb@qkit\": true, \"q-flow@qkit\": false}}, \"x\": 1}}"
    );
    put(p, ".claude/settings.json", s);
}

// ---------------------------------------------------------------- installer core

fn small_package(version: &str, files: &[(&str, &str)]) -> Package {
    let files = files.iter().map(|(p, d)| (Src::Bytes(d.as_bytes().to_vec()), (*p).to_owned())).collect();
    Package { name: "q-demo".into(), version: version.into(), state_dir: ".demo".into(), files, ..Package::default() }
}

#[test]
fn core_install_update_keep_and_rollback() {
    let t = Tmp::new();
    let p = project(&t);
    let start = tree(&p);
    let clock = Clock::system();
    let v1 = small_package(V, &[("a/one.md", "1\n"), ("a/two.md", "2\n"), ("a/old.md", "old\n")]);
    let s1 = core::apply(&core::plan_install(&p, &v1, false).unwrap(), &clock).unwrap();
    let after1 = tree(&p);
    assert_eq!(core::plan_install(&p, &v1, false).unwrap().changes(), 0, "a second run changes nothing");
    put(&p, "a/two.md", "mine\n");
    let edited = tree(&p);
    let v2 = small_package(V, &[("a/one.md", "1b\n"), ("a/two.md", "2b\n")]);
    let s2 = core::apply(&core::plan_install(&p, &v2, false).unwrap(), &clock).unwrap();
    assert_eq!(get(&p, "a/one.md"), "1b\n");
    assert_eq!(get(&p, "a/two.md"), "mine\n", "an edited file is the user's");
    assert!(!p.join("a/old.md").exists());
    core::rollback(&p, &v2, &s2).unwrap();
    assert_eq!(tree(&p), edited);
    put(&p, "a/two.md", "2\n");
    assert_eq!(tree(&p), after1);
    core::rollback(&p, &v1, &s1).unwrap();
    assert_eq!(tree(&p), start);
}

#[test]
fn core_failure_at_every_write_restores_the_project() {
    let t = Tmp::new();
    let p = project(&t);
    let clock = Clock::system();
    core::apply(&core::plan_install(&p, &small_package(V, &[("a/1", "1"), ("a/2", "2")]), false).unwrap(), &clock).unwrap();
    let before = tree(&p);
    let next = small_package(V, &[("a/1", "x"), ("b/3", "3")]);
    // two files, one removal, the record
    for at in 1..=4 {
        let plan = core::plan_install(&p, &next, false).unwrap();
        let mut fault = |n: usize| if n == at { Err(InstallError::raw("boom")) } else { Ok(()) };
        let e = core::apply_with(&plan, &clock, Some(&mut fault)).unwrap_err();
        assert_eq!(e.key, "error.write_failed");
        assert_eq!(tree(&p), before, "failure at write {at}");
    }
    // red proof: without the fault the same plan does change the tree
    core::apply(&core::plan_install(&p, &next, false).unwrap(), &clock).unwrap();
    assert_ne!(tree(&p), before);
}

#[test]
fn core_refuses_a_damaged_backup_and_paths_outside() {
    let t = Tmp::new();
    let p = project(&t);
    let clock = Clock::system();
    let one = |d: &'static str| small_package(V, &[("a/1", d)]);
    core::apply(&core::plan_install(&p, &one("1"), false).unwrap(), &clock).unwrap();
    let s = core::apply(&core::plan_install(&p, &one("2"), false).unwrap(), &clock).unwrap();
    put(&p, &format!(".demo/backup/{s}/files/a/1"), "damaged");
    assert_eq!(core::rollback(&p, &one("2"), &s).unwrap_err().key, "error.backup_damaged");
    for bad in ["../x", "a/../../x", "/x", "C:/x"] {
        assert!(core::safe_join(&p, bad).is_err(), "{bad}");
    }
    assert!(core::safe_join(&p, "a/b").is_ok());
}

// ---------------------------------------------------------------- q setup

#[test]
fn plan_writes_nothing_and_lists_old_script_calls() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    let log = t.0.join("plan.log");
    let text = ok(setup("plan", &repo, &p, &["--log", &log.to_string_lossy()]));
    assert!(text.contains("PLAN OK"), "{text}");
    assert_eq!(tree(&p), start);
    assert!(!p.join(".qkit-backup").exists());
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("can sua CLAUDE.md:3: python -I .workflow/scripts/flow.py -> q flow"), "{log}");
}

#[test]
fn plan_lists_old_script_calls_in_the_scripts_folder() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    put(&p, "scripts/run.ps1", "python -I .qkb/engine/scripts/qkb.py status\n");
    let log = t.0.join("plan.log");
    ok(setup("plan", &repo, &p, &["--log", &log.to_string_lossy()]));
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("can sua scripts/run.ps1:1: python -I .qkb/engine/scripts/qkb.py -> q kb"), "{log}");
    assert!(log.contains("vung tim loi goi script Python cu"), "{log}");
}

#[test]
fn the_plan_log_has_every_line_of_a_package_dry_run() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let alone = ok(plugin("kb", &repo, &p, &[]));
    assert!(alone.lines().count() > 15, "the case needs a long dry run: {alone}");
    let log = t.0.join("plan.log");
    ok(setup("plan", &repo, &p, &["--way", "folder", "--log", &log.to_string_lossy()]));
    let log = std::fs::read_to_string(log).unwrap();
    for line in alone.lines() {
        assert!(log.contains(&format!("    {line}\n")), "missing in the log: {line}\n{log}");
    }
}

#[test]
fn fresh_apply_then_rollback_is_byte_for_byte() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    ok(setup("apply", &repo, &p, &[]));
    let s = json(&p, ".claude/settings.json");
    assert_eq!(s["enabledPlugins"]["q-kb@qkit"], Value::Bool(true));
    assert!(s["enabledPlugins"].get("q-lab@qkit").is_none(), "an optional plugin stays off");
    assert_eq!(s["permissions"]["allow"][0], Value::from("Bash(ls)"));
    let v = format!(".claude/qkit/v{V}");
    assert!(p.join(&v).join(format!("q-core-v{V}/bin/{OWN}")).is_file());
    assert!(ok(setup("plan", &repo, &p, &[])).contains("DA CAI"));
    assert!(ok(setup("backups", &repo, &p, &[])).contains("buoc done"));
    assert!(ok(setup("rollback", &repo, &p, &[])).contains("DRYRUN"));
    assert!(p.join(&v).is_dir(), "a rollback without --apply writes nothing");
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
    assert!(!p.join(".claude/qkit").exists());
    assert_eq!(setup("rollback", &repo, &p, &["--apply"]).0, 1, "nothing left to undo");
}

/// What names this machine or holds its programs stays out of git, and the user is told.
#[test]
fn a_local_install_keeps_its_copy_out_of_git() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    std::fs::create_dir_all(p.join(".git")).unwrap();
    put(&p, ".gitignore", "x");
    let start = tree(&p);
    let log = t.0.join("plan.log");
    let text = ok(setup("plan", &repo, &p, &["--log", &log.to_string_lossy()]));
    assert!(text.contains("dung commit file do") && text.lines().last().unwrap().contains("PLAN OK"), "{text}");
    let text = ok(setup("apply", &repo, &p, &[]));
    assert!(text.contains("dung chia se") && text.lines().last().unwrap().contains("APPLY OK"), "{text}");
    assert_eq!(get(&p, ".gitignore"), "x\n.qkit-backup/\n.claude/qkit/\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |f: &Path| f.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&log), 0o600);
        let backup = std::fs::read_dir(p.join(".qkit-backup")).unwrap().next().unwrap().unwrap().path();
        assert_eq!((mode(&backup), mode(&backup.join("setup.log"))), (0o700, 0o600));
    }
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
    // lines that are there already are not added again, in any spelling
    put(&p, ".gitignore", "/.claude/qkit\n.qkit-backup\n");
    ok(setup("apply", &repo, &p, &[]));
    assert_eq!(get(&p, ".gitignore"), "/.claude/qkit\n.qkit-backup\n");
}

#[test]
fn upgrade_from_3x_keeps_switches_and_the_old_version() {
    for ver in released_since_3() {
        let ver = ver.as_str();
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        with_3x(&p, ver);
        put(&p, ".ai-skills.json", "{\"language\": \"vi\"}");
        put(&p, ".workflow/workflow.config.json", "{\"schema\": 2, \"mode\": \"solo\"}\n");
        let start = tree(&p);
        ok(setup("apply", &repo, &p, &["--from", ver]));
        let s = json(&p, ".claude/settings.json");
        let on = |k: &str| s["enabledPlugins"].get(k).cloned();
        assert_eq!(on("q-kb@qkit"), Some(Value::Bool(true)));
        assert_eq!(on("q-flow@qkit"), Some(Value::Bool(false)), "a plugin that was off stays off");
        assert_eq!(s["x"], Value::from(1));
        assert!(s["extraKnownMarketplaces"]["qkit"]["source"]["path"].as_str().unwrap().ends_with(&format!("v{V}")));
        assert!(p.join(".qkit.json").is_file() && !p.join(".ai-skills.json").exists());
        assert_eq!(json(&p, ".workflow/workflow.config.json")["schema"], Value::from(3));
        ok(setup("rollback", &repo, &p, &["--apply"]));
        assert_eq!(tree(&p), start, "from {ver}");
    }
}

#[test]
fn marks_of_the_start_program_are_no_user_edits() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    with_3x(&p, "4.0.0");
    let bin = ".claude/qkit/v4.0.0/q-core-v4.0.0/bin";
    for name in [".q-boot.checked", ".q-boot.failed", "mine.txt"] {
        put(&p, &format!("{bin}/{name}"), "20200101\n");
    }
    put(&p, ".claude/qkit/v4.0.0/q-kb-v4.0.0/.q-boot.checked", "mine\n");
    ok(setup("apply", &repo, &p, &["--from", "4.0.0"]));
    let state = json(&p, &format!(".claude/qkit/v{V}/qkit-install.json"));
    let added: Vec<&str> = state["prev_changed"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let added: Vec<&str> = added.into_iter().filter(|l| l.starts_with("them: ")).collect();
    assert_eq!(added, ["them: q-core/bin/mine.txt", "them: q-kb/.q-boot.checked"]);
}

#[test]
fn upgrade_from_2x_renames_the_plugins() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let old = t.dir("old");
    let rows: Vec<String> =
        ["core", "kb", "flow"].iter().map(|n| format!("{{\"name\": \"{n}\", \"source\": \"./{n}\"}}")).collect();
    for n in ["core", "kb", "flow"] {
        put(&old, &format!("{n}/.claude-plugin/plugin.json"), "{\"version\": \"2.4.0\"}");
    }
    let mp = format!("{{\"metadata\": {{\"version\": \"2.4.0\"}}, \"plugins\": [{}]}}", rows.join(","));
    put(&old, ".claude-plugin/marketplace.json", mp);
    let path = old.to_string_lossy().replace('\\', "/");
    let s = format!(
        "{{\"extraKnownMarketplaces\": {{\"ai-skills\": {{\"source\": {{\"path\": \"{path}\"}}}}}},
          \"enabledPlugins\": {{\"core@ai-skills\": true, \"kb@ai-skills\": true, \"flow@ai-skills\": false}}}}"
    );
    put(&p, ".claude/settings.json", s);
    let start = tree(&p);
    ok(setup("apply", &repo, &p, &["--from", "2.4.0"]));
    let s = json(&p, ".claude/settings.json");
    assert!(s["extraKnownMarketplaces"].get("ai-skills").is_none());
    assert!(!get(&p, ".claude/settings.json").contains("@ai-skills"));
    assert_eq!(s["enabledPlugins"]["q-kb@qkit"], Value::Bool(true));
    assert_eq!(s["enabledPlugins"]["q-flow@qkit"], Value::Bool(false));
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
}

#[test]
fn folder_way_installs_and_undoes_the_three_packages() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    ok(setup("apply", &repo, &p, &["--way", "folder"]));
    for f in [".claude/skills/kb-search/SKILL.md", ".claude/skills/flow-card/SKILL.md", ".claude/qkit/bin/SHA256SUMS"] {
        assert!(p.join(f).is_file(), "{f}");
    }
    assert!(get(&p, ".claude/skills/design-web/SKILL.md").contains("name: design-web\n"));
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
    assert!(!p.join(".workflow").exists() && !p.join(".qkb").exists() && !p.join(".design").exists());
}

/// Every file below `root`, backups too; stops on any folder or file that cannot be read (`tree` would skip it).
fn all_files(root: &Path) -> BTreeMap<String, String> {
    let (mut m, mut todo) = (BTreeMap::new(), vec![root.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let path = e.unwrap().path();
            if std::fs::metadata(&path).unwrap().is_dir() {
                todo.push(path);
            } else {
                let rel = qfs::as_posix(path.strip_prefix(root).unwrap());
                m.insert(rel, sha256_hex(&std::fs::read(&path).unwrap()));
            }
        }
    }
    m
}

/// Windows stops at 260 characters unless every call is made for long paths. `deep` = the project folder itself is
/// longer than that; otherwise only the copies below `.qkit-backup/` are.
fn long_paths(deep: bool) {
    for (way, from) in [("plugin", ""), ("folder", ""), ("plugin", "3.1.0"), ("plugin", "folder")] {
        let what = format!("deep {deep}, --way {way}, from {from:?}");
        let t = Tmp::new();
        let repo = kit(&t, b"fake");
        let up_to = |have: usize, len: usize| "n".repeat(len.saturating_sub(have).clamp(1, 120));
        let mut p = t.dir("project");
        while deep && p.as_os_str().len() < 280 {
            p = p.join(up_to(0, 60));
        }
        std::fs::create_dir_all(&p).unwrap();
        // a name that makes the installed path about 250 long when the project folder is short
        let rel = "skills/search/references";
        let used = p.as_os_str().len() + "/.claude/qkit/v4.0.0/q-kb-v4.0.0//.md".len() + rel.len();
        let long = format!("{rel}/{}.md", up_to(used, 250));
        let kb = repo.join("plugins/q-kb");
        put(&kb, &long, "long\n");
        std::fs::remove_file(kb.join("MANIFEST.json")).unwrap();
        manifest(&kb);
        put(&p, ".claude/settings.json", "{\"permissions\": {\"allow\": [\"Bash(ls)\"]}, \"hooks\": {}}\n");
        put(&p, "CLAUDE.md", "# mine\n");
        match from {
            "" => {}
            "folder" => {
                ok(plugin("kb", &repo, &p, &["--apply"]));
                ok(plugin("flow", &repo, &p, &["--folder", "--apply"]));
            }
            ver => with_3x(&p, ver),
        }
        let start = all_files(&p);
        let text = ok(setup("apply", &repo, &p, &["--way", way]));
        assert!(text.contains("APPLY OK"), "{what}: {text}");
        // edited after the install: such a file is never lost, whatever the way
        put(&p, ".claude/settings.json", "{\"edited\": true}\n");
        let edited = sha256_hex(b"{\"edited\": true}\n");
        let mid = all_files(&p);
        assert!(mid.keys().any(|k| k.ends_with(long.trim_start_matches("skills/search"))), "{what}: not installed");
        ok(setup("rollback", &repo, &p, &["--apply"]));
        let end = all_files(&p);
        // only Windows has the limit; `/tmp` paths on Linux stay shorter
        assert!(!cfg!(windows) || end.keys().any(|k| p.join(k).as_os_str().len() > 260), "{what}: no long path in this case");
        for (k, h) in &start {
            assert_eq!(end.get(k), Some(h), "{what}: {k}");
        }
        let extra: Vec<&String> =
            end.keys().filter(|k| !start.contains_key(*k) && !k.starts_with(".qkit-backup/")).collect();
        assert!(extra.is_empty(), "{what}: {extra:?}");
        assert!(end.values().any(|h| *h == edited), "{what}: the edited file is gone");
        if way == "folder" {
            continue; // removes the files it added when nobody changed them
        }
        // --way plugin moves what it had installed into the backup, it deletes nothing
        let kept: std::collections::BTreeSet<&String> = end.values().collect();
        // a list that the installer writes, and `CLAUDE.md` with nothing new in it but the Q Kit block
        let made = |k: &str| [".qkit/.gitignore", "CLAUDE.md"].contains(&k);
        let own = |k: &str| k.contains("install-record") || k.starts_with(".qkit-backup/") || made(k);
        for (k, h) in mid.iter().filter(|(k, _)| !own(k)) {
            assert!(kept.contains(h), "{what}: gone after the rollback: {k}");
        }
    }
}

#[test]
fn rollback_loses_nothing_when_only_the_backup_is_over_260() {
    long_paths(false);
}

#[test]
fn rollback_loses_nothing_in_a_project_over_260() {
    long_paths(true);
}

/// Red proof of the check above: a file lost from the backup is reported with exit 5, never as OK.
#[test]
fn rollback_with_a_file_missing_in_the_backup_is_exit_5() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    with_3x(&p, "3.1.0");
    ok(setup("apply", &repo, &p, &[]));
    let stamp = std::fs::read_dir(p.join(".qkit-backup")).unwrap().next().unwrap().unwrap().path();
    put(&stamp, "before/.claude/settings.json", "{}\n");
    let (code, text) = setup("rollback", &repo, &p, &["--apply"]);
    assert_eq!(code, 5, "{text}");
}

#[test]
fn a_failed_selftest_rolls_the_run_back() {
    let t = Tmp::new();
    // the copied q is this test program: `selftest --json` ends with a bad exit code
    let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let core_dir = repo.join("plugins/q-core");
    let sums = get(&core_dir, "bin/SHA256SUMS").replace(
        &format!("{}  {OWN}\n", sha256_hex(b"fake")),
        &format!("{}  {OWN}\n", sha256_hex(&exe)),
    );
    put(&core_dir, "bin/SHA256SUMS", sums);
    put(&core_dir, &format!("bin/{OWN}"), &exe);
    let start = tree(&p);
    let (code, text) = setup("apply", &repo, &p, &[]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("q selftest") && text.contains("da tra lai dung byte"), "{text}");
    assert_eq!(tree(&p), start);
}

#[test]
fn refusals_have_their_exit_codes_and_write_nothing() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    let code = |cmd: &str, extra: &[&str]| setup(cmd, &repo, &p, extra).0;
    assert_eq!(code("apply", &["--router", "python"]), 2);
    assert_eq!(code("apply", &["--nope"]), 2);
    assert_eq!(q(&["setup", "plan"]).0, 2, "--target is required");
    assert_eq!(q(&["setup", "nope"]).0, 2);
    assert_eq!(code("apply", &["--enable", "q-none"]), 1);
    assert_eq!(code("apply", &["--from", "2.4.0"]), 1);
    assert_eq!(code("apply", &["--expect", "0000"]), 3);
    assert_eq!(code("rollback", &["--backup", "../x"]), 1);
    put(&repo, &format!("plugins/q-core/bin/{OWN}"), "changed");
    let (c, text) = setup("apply", &repo, &p, &[]);
    assert!(c == 1 && text.contains("bin"), "{text}");
    assert_eq!(tree(&p), start);
}

#[test]
fn expect_accepts_the_digest_of_the_plan() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let text = ok(setup("plan", &repo, &p, &[]));
    let digest = text.split("digest ").nth(1).unwrap().split(' ').next().unwrap().to_owned();
    put(&p, "CLAUDE.md", "changed\n");
    assert_eq!(setup("apply", &repo, &p, &["--expect", &digest]).0, 3, "the disk changed after plan");
    let text = ok(setup("plan", &repo, &p, &[]));
    let digest = text.split("digest ").nth(1).unwrap().split(' ').next().unwrap().to_owned();
    ok(setup("apply", &repo, &p, &["--expect", &digest]));
}

#[test]
fn config_only_can_be_undone() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    put(&p, ".workflow/workflow.config.json", "{\"schema\": 2, \"mode\": \"solo\"}\n");
    let start = tree(&p);
    assert!(ok(setup("config", &repo, &p, &[])).contains("CONFIG PLAN OK"));
    assert_eq!(tree(&p), start);
    ok(setup("config", &repo, &p, &["--apply"]));
    assert_ne!(tree(&p), start);
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
}

// ---------------------------------------------------------------- package installers

#[test]
fn each_package_installs_twice_and_uninstalls() {
    for (word, extra) in [("kb", &[][..]), ("flow", &["--folder"][..]), ("design", &[][..])] {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        let start = tree(&p);
        let with = |more: &[&'static str]| [extra, more].concat();
        ok(plugin(word, &repo, &p, extra));
        assert_eq!(tree(&p), start, "{word}: dry run");
        ok(plugin(word, &repo, &p, &with(&["--apply"])));
        let one = tree(&p);
        assert!(one.contains_key(&format!(".claude/qkit/bin/{OWN}")), "{word}");
        ok(plugin(word, &repo, &p, &with(&["--apply"])));
        assert_eq!(tree(&p), one, "{word}: a second run changes nothing");
        ok(plugin(word, &repo, &p, &["--uninstall", "--apply"]));
        let left: Vec<String> = tree(&p).into_keys().filter(|k| !start.contains_key(k)).collect();
        assert!(!left.iter().any(|k| k.starts_with(".claude/")), "{word}: {left:?}");
    }
}

/// Golden q-kb test_install 0008: its files are masked, so the comparison cannot tell an edited config.
#[test]
fn an_edited_kb_config_is_kept_and_the_new_one_is_pending() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    let mine = get(&p, "kb.config.json").replace("\"default_scope\": \"all\"", "\"default_scope\": \"demo/main\"");
    put(&p, "kb.config.json", &mine);
    let text = ok(plugin("kb", &repo, &p, &["--language", "en", "--mode", "team", "--apply"]));
    assert!(text.contains("keep your edited file: kb.config.json"), "{text}");
    assert_eq!(get(&p, "kb.config.json"), mine);
    assert!(get(&p, ".qkb/pending/kb.config.json").contains("\"mode\": \"team\""));
}

/// Golden q-flow test_install 0017: card templates are the user's; the uninstall leaves them and says so.
#[test]
fn kb_leaves_out_the_skills_the_project_names() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--mode", "team", "--apply"]));
    assert!(p.join(".claude/skills/kb-request/SKILL.md").is_file());
    let keys = "\"skip_skills\": [\"request\"], \"default_scope\"";
    let mine = get(&p, "kb.config.json").replace("\"default_scope\"", keys);
    put(&p, "kb.config.json", &mine);
    ok(plugin("kb", &repo, &p, &["--mode", "team", "--apply"]));
    assert!(p.join(".claude/skills/kb-search/SKILL.md").is_file());
    assert!(!p.join(".claude/skills/kb-request/SKILL.md").is_file());
}

#[test]
fn apply_hands_the_manager_folder_to_the_kb_installer() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--mode", "team", "--manager", "--apply"]));
    assert!(p.join(".claude/skills/kb-update/SKILL.md").is_file());
    ok(setup("apply", &repo, &p, &["--way", "folder", "--manager-folder", "kb-admin"]));
    assert!(p.join("kb-admin/.claude/skills/kb-update/SKILL.md").is_file());
    assert!(!p.join(".claude/skills/kb-update/SKILL.md").is_file());
}

#[test]
fn a_refresh_of_the_kb_data_gets_the_manager_folder_too() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    with_3x(&p, "3.1.0");
    ok(plugin("kb", &repo, &p, &["--init-data", "--mode", "team", "--manager", "--apply"]));
    assert_eq!(json(&p, "kb.config.json")["manager_folder"], Value::from(""));
    ok(setup("apply", &repo, &p, &["--way", "plugin", "--manager-folder", "kb-admin"]));
    assert_eq!(json(&p, "kb.config.json")["manager_folder"], Value::from("kb-admin"));
    assert!(!p.join("kb-admin").exists(), "data only: no skills in the project");
}

/// No q-kb installer in the run: the option has no effect, and one line says so.
#[test]
fn a_manager_folder_that_no_installer_takes_is_named() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let unused = "CANH BAO --manager-folder kb-admin khong duoc dung";
    let with = ["--way", "plugin", "--manager-folder", "kb-admin"];
    assert!(!ok(setup("plan", &repo, &p, &with[..2])).contains("--manager-folder"));
    let text = ok(setup("plan", &repo, &p, &with));
    assert_eq!(text.matches(unused).count(), 1, "{text}");
    assert_eq!(ok(setup("apply", &repo, &p, &with)).matches(unused).count(), 1);

    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--mode", "team", "--manager", "--apply"]));
    let text = ok(setup("plan", &repo, &p, &["--way", "folder", "--manager-folder", "kb-admin"]));
    assert!(!text.contains("khong duoc dung"), "{text}");
    // both ways at once: the folder copy is not run again
    let text = ok(setup("plan", &repo, &p, &with));
    assert!(text.contains(unused) && text.contains("(q-kb dang co hai cach cai)"), "{text}");
}

#[test]
fn flow_uninstall_names_the_card_templates_it_keeps() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("flow", &repo, &p, &["--language", "en", "--init-data", "--apply"]));
    let card = "docs/cards/CARD.md";
    put(&p, card, "my template\n");
    let text = ok(plugin("flow", &repo, &p, &["--language", "en", "--uninstall", "--apply"]));
    assert_eq!(get(&p, card), "my template\n");
    assert!(text.lines().any(|l| l.contains("keep") && l.contains(card)), "{text}");
}

#[test]
fn a_changed_plugin_file_stops_every_installer() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    for (word, file) in [
        ("kb", "q-kb/skills/search/SKILL.md"),
        ("flow", "q-flow/templates/cards/CARD.md"),
        ("design", "q-design/skills/web/SKILL.md"),
    ] {
        put(&repo, &format!("plugins/{file}"), "---\nname: x\n---\nchanged after the release\n");
        let (code, text) = plugin(word, &repo, &p, &["--apply"]);
        assert!(code == 2 && text.contains("MANIFEST.json"), "{word}: {code} {text}");
        assert_eq!(tree(&p), start, "{word}");
    }
}

#[test]
fn shared_bin_stays_while_another_package_uses_it() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--apply"]));
    ok(plugin("design", &repo, &p, &["--apply"]));
    ok(plugin("kb", &repo, &p, &["--uninstall", "--apply"]));
    let own = p.join(".claude/qkit/bin").join(OWN);
    assert!(own.is_file());
    ok(plugin("design", &repo, &p, &["--uninstall", "--apply"]));
    assert!(!own.exists());
}

// ---------------------------------------------------------------- migrate

#[test]
fn migrate_answers_for_every_state() {
    let t = Tmp::new();
    let p = project(&t);
    let target = p.to_string_lossy().into_owned();
    let run = |w: &[&str]| q(&[&["setup", "migrate"], w, &["--target", &target, "--language", "en"]].concat());
    let text = ok(run(&[]));
    assert!(text.contains("No old install of q-kb"), "{text}");
    put(&p, ".claude/skills/q-kb-search/SKILL.md", "x");
    assert_eq!(run(&["kb"]).0, 2, "traces without a record");
    assert_eq!(run(&["flow"]).0, 0);
    put(&p, ".qkb/install/installed.json", "{\"files\": []}");
    let (code, text) = run(&["kb"]);
    assert!(code == 2 && text.contains("Upgrade to ai-skills 2.3.1 first"), "{text}");
    // a run of 3.0.1 that stopped half way: both ways out are named
    put(&p, ".qkb/migrate-record.json", "{\"schema\": 1, \"state\": \"converted\", \"stamps\": [\"20260101-120000\"]}");
    let (code, text) = run(&["kb"]);
    assert_eq!(code, 2);
    assert!(text.contains("3.0.1") && text.contains("--rollback 20260101-120000"), "{text}");
    assert_eq!(run(&["nope"]).0, 2);
    assert_eq!(run(&["kb", "--rollback", "20260101-120000"]).0, 2, "no such backup");
}

#[test]
fn migrate_drops_redirects_and_undoes_it() {
    let t = Tmp::new();
    let p = project(&t);
    let (a, b) = (".claude/skills/q-kb-add/SKILL.md", ".claude/skills/q-kb-sync/SKILL.md");
    put(&p, a, "redirect\n");
    put(&p, b, "edited\n");
    let sha = core::content_sha(b"redirect\n", Some(a));
    let rec = format!("{{\"schema\": 1, \"state\": \"done\", \"redirects\": {{\"{a}\": \"{sha}\", \"{b}\": \"{sha}\"}}}}");
    put(&p, ".qkb/migrate-record.json", rec);
    let start = tree(&p);
    let target = p.to_string_lossy().into_owned();
    let run = |w: &[&str]| q(&[&["setup", "migrate", "kb", "--target", &target], w].concat());
    ok(run(&["--drop-redirects"]));
    assert_eq!(tree(&p), start);
    ok(run(&["--drop-redirects", "--apply"]));
    assert!(!p.join(a).exists() && p.join(b).is_file(), "an edited redirect stays");
    let stamp = core::list_backups(&p, ".qkb").unwrap().pop().unwrap();
    ok(run(&["--rollback", &stamp]));
    assert_eq!(tree(&p), start);
}

// ---------------------------------------------------------------- setup all

/// A member that must stop the run.
#[derive(Clone, Copy, PartialEq)]
enum Evil {
    Name,
    Link,
    /// One member says that it unpacks to more than the limit.
    Big,
    /// One member unpacks to more than it says.
    Lies,
}

/// Size of the member of `Evil::Big` and `Evil::Lies`: bytes that stand nowhere else in the zip.
const ZEROS: u32 = 1_234_567;

fn zip_plugin(repo: &Path, bundle: &Path, name: &str, evil: Option<Evil>) -> String {
    let (root, stem) = (repo.join("plugins").join(name), format!("{name}-v{V}"));
    let member = |n: String, data: Vec<u8>| zipx::Member { name: n, data, deflate: true, mode: Some(0o644) };
    let mut l: Vec<zipx::Member> = tree(&root)
        .into_keys()
        .map(|rel| member(format!("{stem}/{rel}"), std::fs::read(root.join(&rel)).unwrap()))
        .collect();
    match evil {
        Some(Evil::Name) => l.push(member(format!("{stem}/../../evil"), b"x".to_vec())),
        Some(Evil::Link) => {
            l.push(zipx::Member { mode: Some(0o120_777), ..member(format!("{stem}/link"), b"../../evil".to_vec()) });
        }
        Some(Evil::Big | Evil::Lies) => l.push(member(format!("{stem}/zeros"), vec![0; ZEROS as usize])),
        None => {}
    }
    let mut data = zipx::to_bytes(&l).unwrap();
    if let Some(Evil::Big | Evil::Lies) = evil {
        // the size in the local header and in the central directory
        let (size, says) = (ZEROS.to_le_bytes(), if evil == Some(Evil::Big) { 200_000_001u32 } else { 9 });
        let at: Vec<usize> = (0..data.len() - 4).filter(|&i| data[i..].starts_with(&size)).collect();
        assert!(at.len() >= 2, "{at:?}");
        at.iter().for_each(|&i| data[i..i + 4].copy_from_slice(&says.to_le_bytes()));
    }
    if evil == Some(Evil::Link) {
        // as a zip tool on Windows writes it: "made by" DOS, not Unix
        let heads: Vec<usize> = (0..data.len()).filter(|&i| data[i..].starts_with(b"PK\x01\x02")).collect();
        heads.iter().for_each(|h| data[h + 5] = 0);
    }
    std::fs::write(bundle.join(format!("{stem}.zip")), &data).unwrap();
    format!("{}  {stem}.zip\n", sha256_hex(&data))
}

fn bundle(t: &Tmp, repo: &Path, evil: Option<(&str, Evil)>) -> PathBuf {
    let b = t.dir("bundle");
    let sums: String = PLUGINS.iter().map(|(n, _)| zip_plugin(repo, &b, n, evil.filter(|e| e.0 == *n).map(|e| e.1))).collect();
    put(&b, "SHA256SUMS.txt", sums);
    b
}

#[test]
fn portable_bundle_installs_and_removes() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let b = bundle(&t, &repo, None);
    let (bs, ps) = (b.to_string_lossy().into_owned(), p.to_string_lossy().into_owned());
    let all = |w: &[&str]| q(&[&["setup", "all", "--bundle", &bs], w].concat());
    assert!(ok(all(&["--list"])).contains(&format!("q-kb-v{V}.zip")));
    let start = tree(&p);
    ok(all(&["--target", &ps]));
    assert_eq!(tree(&p), start);
    ok(all(&["--target", &ps, "--apply"]));
    for f in ["kb-search", "flow-card", "design-web", "writing-style-check", "digest"] {
        assert!(p.join(format!(".claude/skills/{f}/SKILL.md")).is_file(), "{f}");
    }
    assert!(get(&p, ".claude/skills/writing-style-check/SKILL.md").contains("name: writing-style-check\n"));
    put(&p, ".claude/skills/digest/mine.md", "mine");
    let text = ok(all(&["--target", &ps, "--uninstall", "--apply"]));
    assert!(text.contains("KEPT .claude/skills/digest/"), "{text}");
    assert!(!p.join(".claude/skills/kb-search").exists() && !p.join(".claude/skills/writing-style-check").exists());
    assert_eq!(all(&["--target", &ps, "q-core"]).0, 2);
    assert_eq!(all(&["--target", &ps, "--mode", "team"]).0, 2, "an installer option needs one plugin");
    ok(all(&["--target", &ps, "q-flow", "--mode", "team"]));
}

#[test]
fn portable_bundle_stops_on_a_bad_zip() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let b = bundle(&t, &repo, Some(("q-flow", Evil::Name)));
    let (bs, ps) = (b.to_string_lossy().into_owned(), p.to_string_lossy().into_owned());
    let all = |w: &[&str]| q(&[&["setup", "all", "--bundle", &bs, "--target", &ps, "--apply"], w].concat());
    let start = tree(&p);
    let (code, text) = all(&[]);
    assert!(code == 2 && text.contains("unsafe name in q-flow"), "{text}");
    put(&b, &format!("q-kb-v{V}.zip"), "changed");
    let (code, text) = all(&["q-kb"]);
    assert!(code == 2 && text.contains("SHA-256 of q-kb"), "{text}");
    assert_eq!(tree(&p), start);
    assert!(!b.join("plugins").exists() && !t.0.join("evil").exists());
}

#[test]
fn portable_bundle_stops_on_a_symlink() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let b = bundle(&t, &repo, Some(("q-kb", Evil::Link)));
    let start = tree(&p);
    let (bs, ps) = (b.to_string_lossy(), p.to_string_lossy());
    let (code, text) = q(&["setup", "all", "--bundle", &bs, "--target", &ps, "--apply"]);
    assert!(code == 2 && text.contains("symbolic link in q-kb"), "{text}");
    assert_eq!(tree(&p), start);
    assert!(!b.join("plugins").exists());
}

#[test]
fn portable_bundle_stops_on_a_zip_bomb() {
    for (evil, words) in [(Evil::Big, "more than 200 MB"), (Evil::Lies, "larger than")] {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        let b = bundle(&t, &repo, Some(("q-kb", evil)));
        let (bs, ps) = (b.to_string_lossy(), p.to_string_lossy());
        let (code, text) = q(&["setup", "all", "--bundle", &bs, "--target", &ps]);
        assert!(code != 0 && text.contains(words), "{code} {text}");
        assert!(!b.join(format!("plugins/q-kb-v{V}")).exists() && !b.join(format!("plugins/q-kb-v{V}.tmp")).exists());
    }
}

// ---------------------------------------------------------------- one binary per machine

fn note() -> String {
    format!("q setup fetch --target {OTHER_TARGET}")
}

#[test]
fn a_bin_with_only_this_machines_binary_installs_and_says_so() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let core_dir = repo.join("plugins/q-core");
    for way in ["plugin", "folder"] {
        let text = ok(setup("plan", &repo, &p, &["--way", way]));
        assert_eq!(text.matches(&note()).count(), 1, "{way}: {text}");
        assert!(text.lines().last().unwrap().contains("PLAN OK"), "{text}");
    }
    let text = ok(plugin("kb", &repo, &p, &[]));
    assert_eq!(text.matches(&note()).count(), 1, "{text}");
    let text = ok(plugin("kb", &repo, &p, &["--apply"]));
    assert!(!text.contains("q setup fetch"), "only the dry run says it: {text}");
    assert!(p.join(".claude/qkit/bin").join(OWN).is_file() && !p.join(".claude/qkit/bin").join(OTHER).exists());
    // complete: not a word
    put(&core_dir, &format!("bin/{OTHER}"), b"fake");
    for text in [ok(setup("plan", &repo, &p, &[])), ok(plugin("design", &repo, &p, &[]))] {
        assert!(!text.contains("q setup fetch"), "{text}");
    }
    // present and wrong, or this machine's own one missing: refused as before
    put(&core_dir, &format!("bin/{OTHER}"), b"changed");
    let (code, text) = setup("plan", &repo, &p, &[]);
    assert!(code == 1 && text.contains(OTHER), "{text}");
    std::fs::remove_file(core_dir.join("bin").join(OTHER)).unwrap();
    std::fs::remove_file(core_dir.join("bin").join(OWN)).unwrap();
    let (code, text) = setup("plan", &repo, &p, &[]);
    assert!(code == 1 && text.contains(OWN), "{text}");
    // a file that is not a binary is always needed
    bin(&core_dir, b"fake");
    std::fs::remove_file(core_dir.join("bin/SOURCE")).unwrap();
    assert_eq!(setup("plan", &repo, &p, &[]).0, 1);
}

/// The project got both binaries once; an update from a kit with one of them must not take the other one away.
#[test]
fn a_second_install_keeps_the_binary_of_the_other_machine() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let core_dir = repo.join("plugins/q-core");
    let theirs = p.join(".claude/qkit/bin").join(OTHER);
    put(&core_dir, &format!("bin/{OTHER}"), b"fake");
    ok(plugin("kb", &repo, &p, &["--apply"]));
    std::fs::remove_file(core_dir.join("bin").join(OTHER)).unwrap();
    let before = tree(&p);
    let text = ok(plugin("kb", &repo, &p, &["--apply"]));
    assert!(theirs.is_file(), "{text}");
    assert_eq!(tree(&p), before);
    assert!(!ok(plugin("kb", &repo, &p, &[])).contains("q setup fetch"), "the project has it");
    // a new version: the old binary does not match its SHA256SUMS any more
    bin(&core_dir, b"newer");
    ok(plugin("kb", &repo, &p, &["--apply"]));
    assert!(!theirs.exists());
    ok(plugin("kb", &repo, &p, &["--uninstall", "--apply"]));
    assert!(!p.join(".claude/qkit").exists());
}

#[test]
fn the_plan_names_the_cloud_only_in_the_cloud() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    put(&repo, &format!("plugins/q-core/bin/{OTHER}"), b"fake");
    let (r, d) = (repo.to_string_lossy(), p.to_string_lossy());
    let plan = |remote: Option<&str>| {
        let m = Machine { remote: remote.map(str::to_owned), ..here() };
        ok(q_on(m, &["setup", "plan", "--target", &d, "--source", &r]))
    };
    assert_eq!(plan(None).lines().count(), plan(Some("1")).lines().count());
    let text = plan(Some("true"));
    assert_eq!(text.lines().count(), plan(None).lines().count() + 2, "{text}");
    assert!(text.contains("commit") && !plan(None).contains("commit"), "{text}");
    // a cloud session does not load the marketplace that this plan writes: say so, never advise it
    assert!(text.contains("--way folder") && !plan(None).contains("--way folder"), "{text}");
    assert!(!text.contains("extraKnownMarketplaces"), "{text}");
    assert!(text.lines().last().unwrap().contains("PLAN OK"), "{text}");
    // what is written stays the same
    let m = Machine { remote: Some("true".into()), ..here() };
    ok(q_on(m, &["setup", "apply", "--target", &d, "--source", &r]));
    let s = json(&p, ".claude/settings.json");
    assert!(s["extraKnownMarketplaces"].get("qkit").is_some() && s["enabledPlugins"]["q-kb@qkit"] == Value::Bool(true));
}

/// Both ways in one project: the way to keep is the one that works on this machine.
#[test]
fn the_hint_for_two_installs_fits_the_machine() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    with_3x(&p, "3.1.0");
    ok(plugin("kb", &repo, &p, &["--apply"]));
    let (r, d) = (repo.to_string_lossy(), p.to_string_lossy());
    let plan = |remote: Option<&str>| {
        let m = Machine { remote: remote.map(str::to_owned), ..here() };
        ok(q_on(m, &["setup", "plan", "--target", &d, "--source", &r]))
    };
    assert!(plan(None).contains("(goi y plugin)"), "{}", plan(None));
    assert!(plan(Some("true")).contains("(goi y folder)"), "{}", plan(Some("true")));
}

#[test]
fn way_plugin_keeps_the_folder_skills_of_a_package_that_is_not_enabled() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    with_3x(&p, "3.1.0");
    // q-kb was installed but switched off in the earlier install, so this run does not enable it
    let settings = get(&p, ".claude/settings.json").replace("\"q-kb@qkit\": true", "\"q-kb@qkit\": false");
    assert!(settings.contains("\"q-kb@qkit\": false"));
    put(&p, ".claude/settings.json", settings);
    ok(plugin("kb", &repo, &p, &["--apply"]));
    let log = t.0.join("plan.log");
    let log = log.to_string_lossy();
    // `plan` prints the warnings only; the list of changes goes into the log file
    let plan = |extra: &[&str]| {
        ok(setup("plan", &repo, &p, &[&["--way", "plugin", "--log", &*log][..], extra].concat()));
        get(&t.0, "plan.log")
    };
    let text = plan(&[]);
    assert!(!text.contains("bat q-kb@"), "the case needs q-kb off: {text}");
    assert!(text.contains("q-kb: plugin q-kb chua bat nen skill chep thu muc o lai"), "{text}");
    assert!(!text.contains("chuyen skill chep thu muc"), "{text}");
    // enabled in the same run: the folder skills move as before
    let text = plan(&["--enable", "q-kb"]);
    assert!(text.contains("chuyen skill chep thu muc") && !text.contains("chua bat nen skill"), "{text}");
}

#[test]
fn both_forms_of_the_router_command_are_a_router() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let core_dir = repo.join("plugins/q-core");
    let code = |start: &str, other: &str| {
        router_hooks(&core_dir, start, other);
        setup("plan", &repo, &p, &[]).0
    };
    assert_eq!(code(ROUTER_START, ROUTER), 0);
    assert_eq!(code(ROUTER_OLD, ROUTER_OLD), 0);
    assert_eq!(code(ROUTER_START, "bash run-hook.sh auto.py hook --plugin q-core"), 1);
    assert_eq!(code(ROUTER_START, "echo hook --plugin q-core"), 1);
}

/// Folders named by UUID, as Claude Code lays out the plugins of a claude.ai account.
#[test]
fn synced_plugins_are_found_by_name() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let account = t.dir("synced/account");
    let folders = [("q-core", "0b1c"), ("q-kb", "9f2e"), ("q-flow", "3d4a"), ("q-design", "77aa")];
    for (name, id) in folders {
        qfs::copy_tree(&repo.join("plugins").join(name), &account.join(id), false).unwrap();
    }
    // an older copy of the same plugin sorts first and is not taken
    put(&account, "0000/.claude-plugin/plugin.json", "{\"name\": \"q-kb\", \"version\": \"3.1.0\"}");
    put(&account, "0001/note.txt", "no plugin");
    let m = Machine { exe: Some(account.join("0b1c/bin").join(OWN)), ..here() };
    let d = p.to_string_lossy();
    for word in ["kb", "flow", "design"] {
        ok(q_on(m.clone(), &["setup", "plugin", word, "--target", &d, "--apply"]));
    }
    assert!(p.join(".claude/skills/design-web/SKILL.md").is_file() && p.join(".qkb").is_dir());
    std::fs::remove_dir_all(account.join("3d4a")).unwrap();
    let (code, text) = q_on(m, &["setup", "plugin", "flow", "--target", &d]);
    assert!(code == 1 && text.contains("q-flow"), "{text}");
}

// ---------------------------------------------------------------- the hook command

const OLD_FORM: &str = r#"case "${OSTYPE:-}" in msys*|cygwin*) exec "$CLAUDE_PROJECT_DIR/.claude/qkit/bin/q.exe" hook ARGS ;; *) exec "$CLAUDE_PROJECT_DIR/.claude/qkit/bin/linux-x64/q" hook ARGS ;; esac"#;

fn quoted(s: &str) -> String {
    pyjson::dumps(&Value::from(s), pyjson::Opts::utf8())
}

/// The plugin's hook file and a folder install run the program with the same words; only the place of `bin/` differs.
#[test]
fn the_plugin_hook_file_and_a_folder_install_use_one_command() {
    if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        return;
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core/boot/hooks.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let hooks = pyjson::loads(&text).unwrap();
    let command = |event: &str| hooks["hooks"][event][0]["hooks"][0]["command"].as_str().unwrap().to_owned();
    let in_project = |c: String| {
        c.replace("${CLAUDE_PLUGIN_ROOT}/bin", "${CLAUDE_PROJECT_DIR}/.claude/qkit/bin")
            .replace("$env:CLAUDE_PLUGIN_ROOT\\bin\\q.exe", "$env:CLAUDE_PROJECT_DIR\\.claude\\qkit\\bin\\q.exe")
    };
    for event in ["UserPromptSubmit", "PostToolUse", "PostToolUseFailure"] {
        assert_eq!(in_project(command(event)), plug::hook_command("--plugin q-core"), "{event}");
    }
    assert_eq!(in_project(command("SubagentStop")), plug::hook_command("flow-agentlog"));
    assert_eq!(command("UserPromptSubmit"), ROUTER);
    assert_eq!(command("SessionStart"), ROUTER_START);
}

#[test]
fn hook_command_text_and_identity() {
    if !cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        assert_eq!(
            plug::hook_command("kb-guard pre"),
            r#"echo \' ' <#' >/dev/null; f="${CLAUDE_PROJECT_DIR}/.claude/qkit/bin"; case "${OSTYPE:-}" in msys*|cygwin*) f="$f/q.exe" ;; darwin*) exit 0 ;; *) f="$f/linux-x64/q" ;; esac; [ -x "$f" ] || exit 0; exec "$f" hook kb-guard pre #> | Out-Null; $f = "$env:CLAUDE_PROJECT_DIR\.claude\qkit\bin\q.exe"; if (Test-Path -LiteralPath $f) { & $f hook kb-guard pre }; exit 0"#
        );
        assert_eq!(
            plug::hook_command("--plugin q-core"),
            r#"echo \' ' <#' >/dev/null; f="${CLAUDE_PROJECT_DIR}/.claude/qkit/bin"; case "${OSTYPE:-}" in msys*|cygwin*) f="$f/q.exe" ;; darwin*) exit 0 ;; *) f="$f/linux-x64/q" ;; esac; [ -x "$f" ] || exit 0; exec "$f" hook --plugin q-core #> | Out-Null; $f = "$env:CLAUDE_PROJECT_DIR\.claude\qkit\bin\q.exe"; if (Test-Path -LiteralPath $f) { & $f hook --plugin q-core }; exit 0"#
        );
    }
    let owned = [
        Owned { script: "kb_guard.py", hook: Some("kb-guard") },
        Owned { script: "kb_route.py", hook: Some("kb-route") },
        Owned { script: "flow_context.py", hook: Some("flow-context") },
    ];
    let rows = [("kb-guard pre", "kb_guard.py", "pre"), ("kb-route", "kb_route.py", ""), ("flow-context", "flow_context.py", "")];
    for (args, script, arg) in rows {
        for command in [plug::hook_command(args), OLD_FORM.replace("ARGS", args)] {
            let entry = pyjson::loads(&format!("{{\"command\": {}}}", quoted(&command))).unwrap();
            let key = core::entry_key("E", None, &entry, &owned);
            assert_eq!(key, format!("E||{script}|{arg}"), "{command}");
        }
    }
}

#[cfg(unix)]
#[test]
fn the_sh_part_of_the_hook_command_runs() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new();
    let p = t.dir("my project"); // with a space
    let run = |os: Option<&str>| {
        let o = qlib::proc::Opts {
            env: vec![
                ("CLAUDE_PROJECT_DIR".into(), Some(p.to_string_lossy().into_owned())),
                ("OSTYPE".into(), os.map(str::to_owned)),
            ],
            stdin: Some("{\"prompt\": \"tiếng Việt\"}".into()),
            ..Default::default()
        };
        let r = qlib::proc::run(Path::new("/bin/sh"), &["-c", &plug::hook_command("kb-guard pre")], &o).unwrap();
        (r.code, String::from_utf8(r.stdout).unwrap(), String::from_utf8(r.stderr).unwrap())
    };
    let nothing = (Some(0), String::new(), String::new());
    assert_eq!(run(None), nothing, "no binary");
    for f in [OWN, "q.exe"] {
        let rel = format!(".claude/qkit/bin/{f}");
        put(&p, &rel, format!("#!/bin/sh\necho \"{f} $*\"\ncat\nexit 7\n"));
        std::fs::set_permissions(p.join(&rel), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let said = |f: &str| (Some(7), format!("{f} hook kb-guard pre\n{{\"prompt\": \"tiếng Việt\"}}"), String::new());
    assert_eq!(run(None), said(OWN));
    assert_eq!(run(Some("linux-gnu")), said(OWN));
    assert_eq!(run(Some("msys")), said("q.exe"));
    assert_eq!(run(Some("darwin20")), nothing);
}

// ---------------------------------------------------------------- env and fetch

/// A plugin folder with a `bin/`; the machine whose `q` runs in it.
fn plugin_bin(t: &Tmp) -> (PathBuf, Machine) {
    let root = t.dir("q-core");
    bin(&root, b"exe");
    let exe = Some(root.join("bin").join(OWN));
    (root, Machine { exe, ..here() })
}

#[test]
fn env_json_for_every_kind_of_machine() {
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let on = |os: &str, arch: &str, remote: Option<&str>| {
        let m = Machine { os: os.into(), arch: arch.into(), remote: remote.map(str::to_owned), ..m.clone() };
        pyjson::loads(&ok(q_on(m, &["setup", "env", "--json"]))).unwrap()
    };
    let v = on("linux", "x86_64", Some("true"));
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["os", "arch", "target", "host", "install", "bin", "bin_current", "binaries"]);
    assert_eq!((v["arch"].as_str(), v["host"].as_str(), v["install"].as_str()), (Some("x64"), Some("cloud"), Some("plugin")));
    assert_eq!(v["bin"].as_str().unwrap(), root.join("bin").to_string_lossy());
    assert_eq!(v["bin_current"], Value::Null, "no boot/");
    for (os, arch, target) in [
        ("linux", "x86_64", Some("linux-x64")),
        ("windows", "x86_64", Some("windows-x64")),
        ("windows", "aarch64", Some("windows-x64")),
        ("linux", "aarch64", None),
        ("macos", "aarch64", None),
    ] {
        let v = on(os, arch, None);
        assert_eq!((v["target"].as_str(), v["host"].as_str()), (target, Some("local")), "{os} {arch}");
    }
    let row = |path: &str| {
        let v = on("linux", "x86_64", None);
        let l = v["binaries"].as_array().unwrap();
        pyjson::dumps(l.iter().find(|b| b["path"].as_str() == Some(path)).unwrap(), pyjson::Opts::utf8())
    };
    let want = |rest: &str| format!("{{\"path\": \"{OTHER}\", \"target\": \"{OTHER_TARGET}\", {rest}}}");
    assert!(row(OWN).ends_with("\"listed\": true, \"present\": true, \"match\": true}"));
    assert_eq!(row(OTHER), want("\"listed\": true, \"present\": false, \"match\": null"));
    put(&root, &format!("bin/{OTHER}"), "other");
    assert_eq!(row(OTHER), want("\"listed\": true, \"present\": true, \"match\": false"));
    // no bin/ at all, and the bin/ of a project
    let lost = Machine { exe: Some(t.0.join("else/q")), ..m.clone() };
    let v = pyjson::loads(&ok(q_on(lost.clone(), &["setup", "env", "--json"]))).unwrap();
    assert_eq!((&v["install"], &v["bin"], v["binaries"].as_array().unwrap().len()), (&Value::Null, &Value::Null, 0));
    ok(q_on(lost, &["setup", "env"]));
    let project = t.dir("project/.claude/qkit");
    bin(&project, b"exe");
    let inside = Machine { exe: Some(project.join("bin").join(OWN)), ..m };
    let v = pyjson::loads(&ok(q_on(inside, &["setup", "env", "--json"]))).unwrap();
    assert_eq!(v["install"].as_str(), Some("folder"));
}

#[test]
fn env_text_and_a_bin_older_than_boot() {
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let text = || ok(q_on(m.clone(), &["setup", "env"]));
    let current = || pyjson::loads(&ok(q_on(m.clone(), &["setup", "env", "--json"]))).unwrap()["bin_current"].clone();
    let plain = text();
    assert!(plain.contains(OWN) && plain.contains("q setup fetch") && !plain.contains("boot/"), "{plain}");
    put(&root, "boot/SHA256SUMS", get(&root, "bin/SHA256SUMS"));
    assert_eq!((current(), text()), (Value::Bool(true), plain.clone()));
    put(&root, "boot/SHA256SUMS", "newer\n");
    assert_eq!(current(), Value::Bool(false));
    assert_eq!(text().lines().count(), plain.lines().count() + 1);
    assert_eq!(q_on(m.clone(), &["setup", "env", "--nope"]).0, 2);
}

/// Names of the files in `bin/`, the temporary ones too.
fn bin_names(root: &Path) -> Vec<String> {
    tree(&root.join("bin")).into_keys().collect()
}

#[test]
fn fetch_from_a_folder() {
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let from = t.dir("release");
    let f = from.to_string_lossy();
    let fetch = |m: &Machine, w: &[&str]| q_on(m.clone(), &[&["setup", "fetch"], w].concat());
    let start = bin_names(&root);
    let dest = root.join("bin").join(OTHER);
    // nothing to get it from; a folder without the file; the wrong bytes
    assert_eq!(fetch(&m, &[]).0, 1, "SOURCE has only a comment");
    assert_eq!(fetch(&m, &["--from", &f]).0, 1);
    put(&from, OTHER_ASSET, "wrong");
    let (code, text) = fetch(&m, &["--from", &f]);
    assert!(code == 1 && text.contains("SHA-256"), "{text}");
    assert_eq!(bin_names(&root), start);
    assert!(OTHER == "q.exe" || !dest.parent().unwrap().exists(), "an empty folder is left");
    // the good bytes, from QKIT_BIN_SOURCE
    put(&from, OTHER_ASSET, "exe");
    let env = Machine { bin_source: Some(f.to_string()), ..m.clone() };
    ok(fetch(&env, &[]));
    assert_eq!(std::fs::read(&dest).unwrap(), b"exe");
    assert_eq!(bin_names(&root).len(), start.len() + 1, "no temporary file is left");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(dest.metadata().unwrap().permissions().mode() & 0o777, 0o755);
    }
    // there already: no source is needed, nothing is replaced
    let time = dest.metadata().unwrap().modified().unwrap();
    for w in [&[][..], &["--target", OTHER_TARGET], &["--target", "all"]] {
        ok(fetch(&m, w));
    }
    assert_eq!(dest.metadata().unwrap().modified().unwrap(), time);
    // a damaged file is replaced by good bytes only
    std::fs::write(&dest, "damaged").unwrap();
    put(&from, OTHER_ASSET, "wrong");
    assert_eq!(fetch(&m, &["--from", &f]).0, 1);
    assert_eq!(std::fs::read(&dest).unwrap(), b"damaged", "a mismatch keeps what was there");
    put(&from, OTHER_ASSET, "exe");
    put(&root, "bin/SOURCE", format!("# comment\n\n{f}\n"));
    ok(fetch(&m, &[]));
    assert_eq!(std::fs::read(&dest).unwrap(), b"exe");
    // bad use
    for w in [&["--target", "macos"][..], &["--from", ""], &["--from"], &["word"]] {
        assert_eq!(fetch(&m, w).0, 2, "{w:?}");
    }
    let lost = Machine { exe: Some(t.0.join("else/q")), ..m.clone() };
    assert_eq!(fetch(&lost, &[]).0, 1, "no bin/");
}

#[test]
fn fetch_of_an_unpublished_binary() {
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let sums = get(&root, "bin/SHA256SUMS");
    let kept: String = sums.lines().filter(|l| !l.ends_with(&format!("  {OTHER}"))).map(|l| format!("{l}\n")).collect();
    put(&root, "bin/SHA256SUMS", kept);
    let from = t.dir("release");
    put(&from, OTHER_ASSET, "exe");
    let (code, text) = q_on(m, &["setup", "fetch", "--from", &from.to_string_lossy()]);
    assert!(code == 1 && text.contains(OTHER_TARGET), "{text}");
    assert!(!root.join("bin").join(OTHER).exists());
}

/// A download from this machine itself; needs the `curl` or `wget` that the command needs.
#[test]
fn fetch_from_a_url() {
    use std::io::{Read, Write};
    if ["curl", "wget"].iter().all(|n| qlib::proc::which(n).is_none()) {
        return;
    }
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/", server.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap() == 1 {
            head.push(byte[0]);
        }
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nexe").unwrap();
        String::from_utf8(head).unwrap()
    });
    ok(q_on(m.clone(), &["setup", "fetch", "--from", &url]));
    assert_eq!(std::fs::read(root.join("bin").join(OTHER)).unwrap(), b"exe");
    assert!(served.join().unwrap().starts_with(&format!("GET /v1/{OTHER_ASSET} ")));
    // the server is gone: the message names the way out for this host
    std::fs::remove_file(root.join("bin").join(OTHER)).unwrap();
    let names = bin_names(&root);
    let fail = |remote: Option<&str>| {
        let m = Machine { remote: remote.map(str::to_owned), ..m.clone() };
        let (code, text) = q_on(m, &["setup", "fetch", "--from", &url]);
        assert_eq!(code, 1, "{text}");
        text
    };
    assert!(fail(Some("true")).contains("release-assets.githubusercontent.com"));
    assert!(fail(None).contains("--from"));
    assert_eq!(bin_names(&root), names);
}

#[test]
fn every_core_message_has_its_three_languages() {
    let l = ["en", "vi", "ja"].map(|c| qlib::i18n::Strings::new(vec![core::strings_folder()], c));
    let table = pyjson::loads(include_str!("../src/data/core-i18n/en.json")).unwrap();
    let fields = |s: &str| {
        let mut f: Vec<String> = s.split('{').skip(1).filter_map(|x| x.split('}').next()).map(str::to_owned).collect();
        f.sort();
        f
    };
    for key in table.as_object().unwrap().keys() {
        for s in &l {
            let (text, code) = s.lookup(key);
            assert_eq!(code.as_ref(), Some(&s.language), "{key}");
            assert_eq!(fields(&text), fields(&l[0].lookup(key).0), "{key} {}", s.language);
        }
    }
}

// ---------------------------------------------------------------- KB config

/// `mixed` keeps the ranking by Vietnamese diacritics; the languages of the pages in kb.config.json are another key.
#[test]
fn a_fresh_kb_index_config_is_mixed_and_an_existing_one_is_kept() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    ok(plugin("kb", &repo, &p, &["--apply"]));
    let kb = |f: &str| json(&p, f)["languages"]["kb_content"].clone();
    assert_eq!((kb(".qkb/config.json"), kb("kb.config.json")), (Value::from("mixed"), Value::from("en")));
    // written by an older version, and edited
    let old = get(&p, ".qkb/config.json").replace("\"mixed\"", "\"en\"");
    put(&p, ".qkb/config.json", &old);
    for _ in 0..2 {
        ok(plugin("kb", &repo, &p, &["--apply"]));
        assert_eq!(get(&p, ".qkb/config.json"), old, "an upgrade leaves the file as it is");
    }
}

/// The language of the pages follows the language the user chose; a config that exists keeps its value.
#[test]
fn the_kb_pages_follow_the_chosen_language() {
    for (chosen, want) in [("vi", "vi"), ("ja", "ja"), ("en", "en"), ("auto", "en")] {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        ok(plugin("kb", &repo, &p, &["--language", chosen, "--apply"]));
        let content = |p: &Path| json(p, "kb.config.json")["languages"]["kb_content"].clone();
        assert_eq!(content(&p), want, "{chosen}");
        let old = get(&p, "kb.config.json").replace(&format!("\"kb_content\": \"{want}\""), "\"kb_content\": \"en\"");
        put(&p, "kb.config.json", &old);
        ok(plugin("kb", &repo, &p, &["--language", "ja", "--apply"]));
        assert_eq!(content(&p), "en", "{chosen}: an existing config stays");
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_owned()).collect()
}

/// A project that has documents: searched as they are, unless `--docs kb` makes them sources of KB pages.
#[test]
fn documents_of_the_project_are_searched_as_they_are() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    for (f, body) in [
        ("README.md", "# Shop\n"),
        ("docs/quy-trình.md", "# Quy trình\n"),
        ("docs/設計.md", "# 設計\n"),
        ("packages/api/docs/api.md", "# API\n"),
        ("node_modules/x/docs/a.md", "# not ours\n"),
        ("projects/shop/web/docs/spec.md", "# taken in by q-kb:update\n"),
        ("assets/docs/logo.txt", "no Markdown here"),
    ] {
        put(&p, f, body);
    }
    let paths = |f: &str| strings(&json(&p, f)["knowledge_paths"]);
    let read = || strings(&json(&p, "kb.config.json")["search"]["read_paths"]);
    let out = ok(plugin("kb", &repo, &p, &["--language", "en"]));
    assert!(out.contains("docs, packages/api/docs, README.md") && out.contains("--docs kb"), "{out}");
    assert!(!p.join("kb.config.json").exists(), "a dry run writes nothing");
    ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    assert_eq!(paths(".qkb/config.json"), ["kb", "docs", "packages/api/docs", "README.md"]);
    assert_eq!(read(), ["kb/", "docs/", "packages/api/docs/", "README.md"]);
    assert!(json(&p, "kb.config.json").get("document_folders").is_none());
    // a second run without the option changes nothing, also when a folder came in between
    put(&p, "wiki/a.md", "# a\n");
    let before = (get(&p, ".qkb/config.json"), get(&p, "kb.config.json"));
    ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    assert_eq!((get(&p, ".qkb/config.json"), get(&p, "kb.config.json")), before);
    // the other way, and back
    let out = ok(plugin("kb", &repo, &p, &["--language", "en", "--docs", "kb", "--apply"]));
    assert!(out.contains("--docs direct"), "{out}");
    assert_eq!((paths(".qkb/config.json"), read()), (vec!["kb".to_owned(), "README.md".to_owned()], vec!["kb/".to_owned(), "README.md".to_owned()]));
    assert_eq!(strings(&json(&p, "kb.config.json")["document_folders"]), ["docs/", "packages/api/docs/", "wiki/"]);
    ok(plugin("kb", &repo, &p, &["--language", "en", "--docs", "direct", "--apply"]));
    assert_eq!(paths(".qkb/config.json"), ["kb", "README.md", "docs", "packages/api/docs", "wiki"]);
    assert!(json(&p, "kb.config.json").get("document_folders").is_none());
}

/// Vietnamese and Japanese names, also with the marks stored apart (NFD) as macOS does. Exact names only.
#[test]
fn document_folders_with_vietnamese_and_japanese_names_are_found() {
    for name in ["tai-lieu", "tailieu", "Tài liệu", "Ta\u{300}i lie\u{323}\u{302}u", "ドキュメント", "ト\u{3099}キュメント", "資料"] {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        put(&p, &format!("web/{name}/a.md"), "# a\n");
        for other in ["tai-lieu-cu", "du-lieu", "資料室", "データ"] {
            put(&p, &format!("{other}/a.md"), "# a\n");
        }
        ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
        // written as the disk has it, so that the index finds it
        assert_eq!(strings(&json(&p, ".qkb/config.json")["knowledge_paths"]), ["kb".to_owned(), format!("web/{name}")]);
        assert_eq!(strings(&json(&p, "kb.config.json")["search"]["read_paths"]), ["kb/".to_owned(), format!("web/{name}/")]);
    }
}

/// The choice counts for config files that the user edited too: these keys change, nothing else.
#[test]
fn the_choice_for_documents_reaches_edited_configs() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    put(&p, "docs/a.md", "# a\n");
    let run = |more: &[&str]| plugin("kb", &repo, &p, &[&["--language", "en"], more].concat());
    ok(run(&["--docs", "kb", "--apply"]));
    put(&p, "kb.config.json", get(&p, "kb.config.json").replace("\"default_scope\": \"all\"", "\"default_scope\": \"demo/main\""));
    put(&p, ".qkb/config.json", get(&p, ".qkb/config.json").replace("\"projects\"\n", "\"projects\",\n    \"src\"\n"));
    let read = || (json(&p, "kb.config.json"), json(&p, ".qkb/config.json"));
    let before = read();
    assert_eq!((&before.0["default_scope"], strings(&before.1["source_paths"]).len()), (&Value::from("demo/main"), 2));
    let out = ok(run(&["--docs", "direct"]));
    assert!(!out.contains("keep your edited file"), "{out}");
    assert_eq!(read(), before, "a dry run writes nothing");
    ok(run(&["--docs", "direct", "--apply"]));
    let (config, index) = read();
    assert_eq!(strings(&config["search"]["read_paths"]), ["kb/", "docs/"]);
    assert_eq!(strings(&index["knowledge_paths"]), ["kb", "docs"]);
    // back: the files are what they were, the edits included
    ok(run(&["--docs", "kb", "--apply"]));
    assert_eq!(read(), before);
    // another option of the same run does not reach the edited file: that version waits in pending/
    put(&p, "kb.config.json", get(&p, "kb.config.json").replace("demo/main", "demo/other"));
    ok(run(&["--docs", "direct", "--mode", "team", "--apply"]));
    let (config, _) = read();
    assert_eq!((&config["mode"], &config["default_scope"]), (&Value::from("solo"), &Value::from("demo/other")));
    assert_eq!(strings(&config["search"]["read_paths"]), ["kb/", "docs/"]);
    assert!(get(&p, ".qkb/pending/kb.config.json").contains("\"mode\": \"team\""));
}

/// A choice that cannot be carried out is said first, and neither file changes.
#[test]
fn a_choice_that_cannot_be_applied_stops() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let run = |more: &[&str]| plugin("kb", &repo, &p, &[&["--language", "en"], more].concat());
    let out = ok(run(&["--docs", "direct", "--apply"]));
    assert!(out.starts_with("--docs direct was not applied: this project has no folder"), "{out}");
    put(&p, "docs/a.md", "# a\n");
    let good = (get(&p, "kb.config.json"), get(&p, ".qkb/config.json"));
    for (config, index, named) in [
        (good.0.clone(), "{broken".to_owned(), ".qkb/config.json"),
        ("{broken".to_owned(), good.1.clone(), "kb.config.json"),
        (good.0.clone(), good.1.replace("knowledge_paths", "other_paths"), ".qkb/config.json"),
        ("{\"search\": {\"read_paths\": \"kb/\"}}".to_owned(), good.1.clone(), "kb.config.json"),
    ] {
        put(&p, "kb.config.json", &config);
        put(&p, ".qkb/config.json", &index);
        let (code, out) = run(&["--docs", "direct", "--apply"]);
        assert_eq!(code, 2, "{out}");
        let first = out.lines().next().unwrap();
        assert!(first.contains("--docs direct was not applied") && first.contains(named), "{out}");
        assert!(!out.contains("searched as they are"), "{out}");
        assert_eq!((get(&p, "kb.config.json"), get(&p, ".qkb/config.json")), (config, index));
    }
}

/// Documents change nothing where the user did not choose: an older install, a KB that has pages, no documents at all.
#[test]
fn documents_leave_an_existing_kb_alone() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let out = ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    assert!(!out.contains("--docs"), "{out}");
    assert_eq!(strings(&json(&p, ".qkb/config.json")["knowledge_paths"]), ["kb"]);
    put(&p, "docs/a.md", "# a\n");
    let before = (get(&p, ".qkb/config.json"), get(&p, "kb.config.json"));
    ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    assert_eq!((get(&p, ".qkb/config.json"), get(&p, "kb.config.json")), before);

    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    put(&p, "docs/a.md", "# a\n");
    put(&p, "kb/shop/overview.md", "# Shop\n");
    ok(plugin("kb", &repo, &p, &["--language", "en", "--apply"]));
    assert_eq!(strings(&json(&p, ".qkb/config.json")["knowledge_paths"]), ["kb"]);
    assert_eq!(strings(&json(&p, "kb.config.json")["document_folders"]), ["docs/"]);
}

#[test]
fn a_pre_tool_use_hook_that_cannot_start_does_not_block() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let hooks_of = |event: &str| -> Vec<Value> {
        let s = json(&p, ".claude/settings.json");
        let groups = s["hooks"][event].as_array().cloned().unwrap_or_default();
        groups.iter().flat_map(|g| g["hooks"].as_array().unwrap().clone()).collect()
    };
    let install = |word: &str, more: &[&str]| ok(plugin(word, &repo, &p, &[&["--language", "en"], more].concat()));
    install("kb", &["--guard", "--apply"]);
    install("flow", &["--folder", "--turnlog", "--apply"]);
    let guards = hooks_of("PreToolUse");
    assert_eq!(guards.len(), 2);
    assert!(guards.iter().all(|h| h["onFailure"].as_str() == Some("continue") && h["timeout"].as_i64() == Some(10)));
    for event in ["SessionStart", "UserPromptSubmit", "PostToolUse", "Stop"] {
        let l = hooks_of(event);
        assert!(!l.is_empty() && l.iter().all(|h| h.get("onFailure").is_none()), "{event}");
    }
    // the same project as the version before wrote it: old command, no onFailure, both in settings and record
    for (word, state, args) in [("kb", ".qkb", "kb-guard pre"), ("flow", ".workflow", "flow-clearguard")] {
        let new = guards.iter().find(|h| h["command"].as_str().unwrap().contains(args)).unwrap();
        let mut old = new.clone();
        old.as_object_mut().unwrap().shift_remove("onFailure");
        old["command"] = Value::from(OLD_FORM.replace("ARGS", args));
        let mut s = json(&p, ".claude/settings.json");
        for g in s["hooks"]["PreToolUse"].as_array_mut().unwrap() {
            g["hooks"].as_array_mut().unwrap().iter_mut().filter(|h| *h == new).for_each(|h| *h = old.clone());
        }
        put(&p, ".claude/settings.json", plug::dump(&s));
        let rec = format!("{state}/install-record.json");
        let text = get(&p, &rec);
        assert!(text.contains(&core::sha256_json(new)));
        put(&p, &rec, text.replace(&core::sha256_json(new), &core::sha256_json(&old)));
        let extra: &[&str] = if word == "flow" { &["--folder"] } else { &[] };
        let text = install(word, extra);
        let lines: Vec<&str> = text.lines().filter(|l| l.contains("PreToolUse")).collect();
        assert!(lines.len() == 1 && lines[0].contains("replace with the new version"), "{word}: {text}");
        install(word, &[extra, &["--apply"]].concat());
        assert!(hooks_of("PreToolUse").contains(new) && hooks_of("PreToolUse").len() == 2, "{word}");
        assert!(!install(word, extra).contains("PreToolUse"), "{word}: a second run changes nothing");
    }
}

// ---------------------------------------------------------------- fetch: not found, run bit, record

/// The source answers, but has no such file: no advice about the network.
#[test]
fn fetch_of_a_file_the_source_does_not_have() {
    use std::io::{Read, Write};
    let curl = qlib::proc::which("curl").is_some();
    if !curl && qlib::proc::which("wget").is_none() {
        return;
    }
    let t = Tmp::new();
    let (root, m) = plugin_bin(&t);
    let names = bin_names(&root);
    for (status, gone) in [("404 Not Found", curl), ("403 Forbidden", false)] {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", server.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap() == 1 {
                head.push(byte[0]);
            }
            write!(s, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        let cloud = Machine { remote: Some("true".into()), ..m.clone() };
        let (code, text) = q_on(cloud, &["setup", "fetch", "--from", &url]);
        served.join().unwrap();
        assert!(code == 1 && text.contains(OTHER_ASSET), "{text}");
        assert_eq!(text.contains("HTTP 404"), gone, "{status}: {text}");
        if curl {
            assert_eq!(text.contains("release-assets.githubusercontent.com"), !gone, "{status}: {text}");
        }
        assert_eq!(bin_names(&root), names);
    }
}

const RUN_BIT: &str = "git update-index --chmod=+x";

/// One line, only on Windows, only in a git work tree, only when a file that needs the bit was written.
#[test]
fn an_install_from_windows_names_the_run_bit() {
    let t = Tmp::new();
    let repo = kit(&t, b"fake");
    for f in ["q.exe", "linux-x64/q"] {
        put(&repo, &format!("plugins/q-core/bin/{f}"), b"fake");
    }
    let r = repo.to_string_lossy().into_owned();
    let on = |os: &str, p: &Path, w: &[&str]| {
        let m = Machine { os: os.into(), arch: "x86_64".into(), ..here() };
        let d = p.to_string_lossy();
        ok(q_on(m, &[w, &["--target", &d, "--source", &r]].concat()))
    };
    let times = |text: &str| text.lines().filter(|l| l.contains(RUN_BIT)).count();
    let kb = ["setup", "plugin", "kb", "--apply"];
    let make = |name: &str, git: bool| {
        let p = t.dir(name);
        if git {
            put(&p, ".git/HEAD", "ref: refs/heads/x\n");
        }
        p
    };
    let p = make("kb", true);
    assert_eq!(times(&on("windows", &p, &kb[..3])), 0, "a dry run writes nothing");
    let text = on("windows", &p, &kb);
    assert_eq!(times(&text), 1, "{text}");
    let line = text.lines().find(|l| l.contains(RUN_BIT)).unwrap();
    assert!(line.ends_with("--chmod=+x .claude/qkit/bin/q .claude/qkit/bin/linux-x64/q"), "{line}");
    assert!(!text.lines().last().unwrap().contains(RUN_BIT), "{text}");
    assert_eq!(times(&on("windows", &p, &kb)), 0, "nothing new was written");
    assert_eq!(times(&on("windows", &make("no-git", false), &kb)), 0);
    assert_eq!(times(&on("linux", &make("linux", true), &kb)), 0);
    for (way, at) in [("folder", ".claude/qkit/bin/linux-x64/q".to_owned()), ("plugin", format!("q-core-v{V}/bin/linux-x64/q"))] {
        let p = make(way, true);
        let w = ["setup", "apply", "--way", way];
        let text = on("windows", &p, &w);
        assert!(times(&text) == 1 && text.contains(&at), "{way}: {text}");
        assert_eq!(times(&on("windows", &p, &w)), 0, "{way}: a second run");
        assert_eq!(times(&on("windows", &make(&format!("{way}-no-git"), false), &w)), 0, "{way}");
    }
}

/// `q setup fetch` of a folder install puts the other binary beside the recorded ones; it belongs to the install.
#[test]
fn a_binary_fetched_into_the_project_leaves_with_the_install() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let theirs = p.join(".claude/qkit/bin").join(OTHER);
    let from = t.dir("release");
    put(&from, OTHER_ASSET, "fake");
    let m = Machine { exe: Some(p.join(".claude/qkit/bin").join(OWN)), ..here() };
    let fetch = || ok(q_on(m.clone(), &["setup", "fetch", "--from", &from.to_string_lossy()]));
    ok(plugin("kb", &repo, &p, &["--apply"]));
    ok(plugin("design", &repo, &p, &["--apply"]));
    fetch();
    assert!(theirs.is_file());
    ok(plugin("kb", &repo, &p, &["--uninstall", "--apply"]));
    assert!(theirs.is_file(), "q-design still uses it");
    let before = tree(&p);
    ok(plugin("design", &repo, &p, &["--uninstall", "--apply"]));
    assert!(!p.join(".claude/qkit").exists());
    let stamp = core::list_backups(&p, ".design").unwrap().pop().unwrap();
    ok(plugin("design", &repo, &p, &["--rollback", &stamp]));
    assert_eq!(tree(&p), before, "the undo brings it back");
    // a file that is not the listed binary is somebody else's
    std::fs::write(&theirs, "mine").unwrap();
    ok(plugin("design", &repo, &p, &["--uninstall", "--apply"]));
    assert_eq!(std::fs::read(&theirs).unwrap(), b"mine");
    // a new version takes the fetched one of the old version away
    std::fs::remove_file(&theirs).unwrap();
    ok(plugin("kb", &repo, &p, &["--apply"]));
    fetch();
    bin(&repo.join("plugins/q-core"), b"newer");
    ok(plugin("kb", &repo, &p, &["--apply"]));
    assert!(!theirs.exists());
}

// ---------------------------------------------------------------- q-flow and q-kb content of 4.0.0

const IGNORE: &str = ".workflow/.gitignore";

/// The record and the file as the version before wrote them: without the lock line.
fn old_ignore(p: &Path) -> String {
    let rec = ".workflow/install-record.json";
    let (now, old) = (get(p, IGNORE), get(p, IGNORE).replace("tasks/.lock\n", ""));
    let sha = |s: &str| core::content_sha(s.as_bytes(), Some(IGNORE));
    let text = get(p, rec);
    assert!(now != old && text.contains(&sha(&now)));
    put(p, rec, text.replace(&sha(&now), &sha(&old)));
    put(p, IGNORE, &old);
    old
}

#[test]
fn flow_gitignore_gets_the_lock_line_and_keeps_the_users_lines() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let flow = |w: &[&str]| ok(plugin("flow", &repo, &p, w));
    flow(&["--apply"]);
    let fresh = get(&p, IGNORE);
    assert_eq!(fresh.lines().filter(|l| *l == "tasks/.lock").count(), 1);
    // not edited: the new content, still ours
    old_ignore(&p);
    flow(&["--apply"]);
    assert_eq!(get(&p, IGNORE), fresh);
    // edited, one time with CRLF and no end of line
    for (mine, want) in [("mine/\n", "mine/\ntasks/.lock\n"), ("\r\nmine/", "\r\nmine/\r\ntasks/.lock\r\n")] {
        let old = old_ignore(&p);
        put(&p, IGNORE, format!("{old}{mine}"));
        flow(&["--apply"]);
        assert_eq!(get(&p, IGNORE), format!("{old}{want}"));
        assert!(!p.join(".workflow/pending/.workflow/.gitignore").exists());
        let before = tree(&p);
        flow(&["--apply"]);
        assert_eq!(tree(&p), before, "a second run changes nothing");
        flow(&["--uninstall", "--apply"]);
        assert_eq!(get(&p, IGNORE), format!("{old}{want}"), "the user's lines stay");
        std::fs::remove_file(p.join(IGNORE)).unwrap();
        flow(&["--apply"]);
        assert_eq!(get(&p, IGNORE), fresh);
    }
    flow(&["--uninstall", "--apply"]);
    assert!(!p.join(IGNORE).exists(), "an unedited one goes");
}

#[test]
fn flow_names_the_skill_as_the_install_has_it() {
    let t = Tmp::new();
    let repo = kit(&t, b"fake");
    let root = repo.join("plugins/q-flow");
    for (i, source) in ["use `flow-card` first\n", "use `q-flow:card` first\n"].iter().enumerate() {
        put(&root, "templates/CLAUDE-fragment.md", source);
        std::fs::remove_file(root.join("MANIFEST.json")).unwrap();
        manifest(&root);
        for lang in ["vi", "en", "ja"] {
            for (extra, want, other) in [(&[][..], "q-flow:card", "flow-card"), (&["--folder"][..], "flow-card", "q-flow:card")] {
                let p = t.dir(&format!("p{i}-{lang}-{want}").replace(':', "-"));
                let text = ok(plugin("flow", &repo, &p, &[extra, &["--language", lang, "--apply"]].concat()));
                let next = text.lines().last().unwrap();
                assert!(next.contains(want) && !next.contains(other), "{lang}: {next}");
                let block = get(&p, "CLAUDE.md");
                assert!(block.contains(&format!("use `{want}` first")), "{lang}: {block}");
            }
        }
    }
    // the template of this repository: one name, and no note about the other install type
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-flow/templates/CLAUDE-fragment.md");
    put(&root, "templates/CLAUDE-fragment.md", std::fs::read_to_string(real).unwrap());
    std::fs::remove_file(root.join("MANIFEST.json")).unwrap();
    manifest(&root);
    for (extra, want) in [(&[][..], "q-flow:card"), (&["--folder"][..], "flow-card")] {
        let p = t.dir(&format!("real-{}", want.replace(':', "-")));
        ok(plugin("flow", &repo, &p, &[extra, &["--apply"]].concat()));
        let block = get(&p, "CLAUDE.md");
        assert!(block.contains(&format!("use the skill `{want}`; one small")), "{block}");
        assert!(block.matches("card`").count() == 1 && !block.contains("folder install"), "{block}");
    }
    // the limit counts the text that is written: 400 fits a folder install, the longer name does not
    let p = t.dir("limit");
    put(&root, "templates/CLAUDE-fragment.md", format!("flow-card{}\n", "x".repeat(391)));
    std::fs::remove_file(root.join("MANIFEST.json")).unwrap();
    manifest(&root);
    ok(plugin("flow", &repo, &p, &["--folder"]));
    assert_eq!(plugin("flow", &repo, &p, &[]).0, 2);
}

/// The real block of this repository, with the longer name.
#[test]
fn the_flow_block_of_this_repository_fits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-flow/templates/CLAUDE-fragment.md");
    let text = std::fs::read_to_string(root).unwrap().trim().replace("q-flow:card", "flow-card");
    assert!(text.contains("flow-card") && text.replace("flow-card", "q-flow:card").chars().count() <= 400);
}

/// The team keys for converting an old config: from the kit's file, else the embedded copy.
#[test]
fn flow_does_not_need_the_team_config_file() {
    let t = Tmp::new();
    let repo = kit(&t, b"fake");
    let root = repo.join("plugins/q-flow");
    let config = ".workflow/workflow.config.json";
    let old = "{\"schema\": 1, \"mode\": \"team\", \"approval_name\": \"Lead\", \"stale\": {\"sent_minutes\": 5},
        \"roles\": {\"LEAD\": {\"session_title\": \"Boss\"}}, \"limits\": {\"start_file_kb\": 3}}";
    let mut seen = Vec::new();
    for with in [false, true] {
        if with {
            put(&root, "config/workflow.config.team.json", include_str!("../src/data/workflow.config.team.json"));
            std::fs::remove_file(root.join("MANIFEST.json")).unwrap();
            manifest(&root);
        }
        for (name, before, extra) in [("new", None, &[][..]), ("new-team", None, &["--mode", "team"][..]), ("old", Some(old), &[][..])] {
            let p = t.dir(&format!("kit-{with}/{name}"));
            if let Some(text) = before {
                put(&p, config, text);
            }
            let text = ok(plugin("flow", &repo, &p, &[extra, &["--apply"]].concat()));
            if before.is_none() {
                assert!(json(&p, config).get("team").is_none(), "{name}: a new config has no `team`");
            }
            // the undo command names the time of the run; Windows prints the folder with its own separators
            let text = text.replace(&format!("kit-{with}"), "kit").replace(|c: char| c.is_ascii_digit(), "#");
            seen.push((with, name, get(&p, config), text));
        }
    }
    let of = |with: bool| seen.iter().filter(|r| r.0 == with).map(|r| (r.1, &r.2, &r.3)).collect::<Vec<_>>();
    assert_eq!(of(false), of(true));
    let old = pyjson::loads(&seen[2].2).unwrap();
    assert!(old.get("roles").is_none() && old.get("stale").is_none(), "{}", seen[2].2);
}

#[test]
fn flow_registers_the_agent_log_with_the_turn_log() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let start = tree(&p);
    let flow = |w: &[&str]| ok(plugin("flow", &repo, &p, &[&["--language", "en"], w].concat()));
    let logs = || -> Vec<Value> {
        let s = json(&p, ".claude/settings.json");
        let groups = s["hooks"].get("SubagentStop").and_then(Value::as_array).cloned().unwrap_or_default();
        groups.into_iter().filter(|g| pyjson::dumps(g, pyjson::Opts::utf8()).contains("hook flow-agentlog")).collect()
    };
    flow(&["--folder", "--apply"]);
    assert!(logs().is_empty(), "only with --turnlog");
    flow(&["--folder", "--turnlog", "--apply"]);
    assert_eq!(logs().len(), 1);
    assert!(logs()[0].get("matcher").is_none(), "{:?}", logs());
    let settings = get(&p, ".claude/settings.json");
    assert!(settings.contains("hook flow-turnlog"));
    let before = tree(&p);
    flow(&["--folder", "--turnlog", "--apply"]);
    assert_eq!(tree(&p), before, "a second run changes nothing");
    flow(&["--uninstall", "--apply"]);
    assert_eq!(json(&p, ".claude/settings.json")["permissions"]["allow"][0], Value::from("Bash(ls)"));
    assert!(logs().is_empty() && !get(&p, ".claude/settings.json").contains("flow-"));
    assert!(start.contains_key(".claude/settings.json"));
}

/// A forked session (`/fork`, `/branch`, `--fork-session`) starts with the KB line too, and an install that still
/// has the matcher without `fork` gets the new one, not a second entry.
#[test]
fn the_kb_session_hook_also_runs_in_a_forked_session() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let starts = || -> Vec<Value> {
        let s = json(&p, ".claude/settings.json");
        let groups = s["hooks"].get("SessionStart").and_then(Value::as_array).cloned().unwrap_or_default();
        groups.into_iter().filter(|g| pyjson::dumps(g, pyjson::Opts::utf8()).contains("hook kb-session")).collect()
    };
    ok(plugin("kb", &repo, &p, &["--apply"]));
    assert_eq!(starts().len(), 1);
    assert_eq!(starts()[0]["matcher"], "startup|clear|compact|fork");
    // as an install before this change left it: the same entry under the old matcher, in the settings and the record
    for file in [".claude/settings.json", ".qkb/install-record.json"] {
        let old = get(&p, file);
        assert!(old.contains("startup|clear|compact|fork"), "{file}");
        put(&p, file, old.replace("startup|clear|compact|fork", "startup|clear|compact"));
    }
    ok(plugin("kb", &repo, &p, &["--apply"]));
    assert_eq!(starts().len(), 1, "{}", get(&p, ".claude/settings.json"));
    assert_eq!(starts()[0]["matcher"], "startup|clear|compact|fork");
}

#[test]
fn an_old_kb_index_config_gets_one_note() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let notes = |lang: &str, w: &[&str]| {
        let text = ok(plugin("kb", &repo, &p, &[&["--language", lang], w].concat()));
        let last = text.lines().last().unwrap().contains("kb_content");
        assert!(!last, "{text}");
        text.lines().filter(|l| l.contains("kb_content") && l.contains("mixed")).count()
    };
    assert_eq!((notes("en", &[]), notes("en", &["--apply"]), notes("en", &[])), (0, 0, 0), "no config, or a new one");
    let old = get(&p, ".qkb/config.json").replace("\"mixed\"", "\"en\"");
    put(&p, ".qkb/config.json", &old);
    for lang in ["en", "vi", "ja"] {
        assert_eq!((notes(lang, &[]), notes(lang, &["--apply"])), (1, 1), "{lang}");
    }
    assert_eq!(get(&p, ".qkb/config.json"), old);
    assert_eq!(notes("en", &["--uninstall"]), 0);
    for other in ["\"mixed\"", "\"vi\"", "7"] {
        put(&p, ".qkb/config.json", old.replace("\"en\"", other));
        assert_eq!(notes("en", &[]), 0, "{other}");
    }
    put(&p, ".qkb/config.json", "not json");
    assert_eq!(notes("en", &[]), 0);
}

#[test]
fn a_fresh_kb_config_has_the_page_keys_and_every_page_template_is_copied() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let root = repo.join("plugins/q-kb");
    for f in ["decision.md", "deep/more.md"] {
        put(&root, &format!("templates/pages/{f}"), f);
    }
    std::fs::remove_file(root.join("MANIFEST.json")).unwrap();
    manifest(&root);
    ok(plugin("kb", &repo, &p, &["--apply"]));
    let want = "{\"decision\": [\"type\", \"status\", \"date\", \"owner\"], \"document\": [\"type\", \"owner\", \"verified\"], \
                \"module\": [\"type\", \"owner\", \"verified\"], \"topic\": [\"type\", \"owner\", \"verified\"]}";
    assert_eq!(json(&p, ".qkb/config.json")["page_frontmatter"], pyjson::loads(want).unwrap());
    let from = tree(&root.join("templates/pages"));
    assert_eq!(from.len(), 3);
    assert_eq!(tree(&p.join(".qkb/engine/templates/pages")), from);
}

#[test]
fn a_plugin_off_by_default_is_optional() {
    let t = Tmp::new();
    let (repo, p) = (kit(&t, b"fake"), project(&t));
    let file = ".claude-plugin/marketplace.json";
    let mut m = json(&repo, file);
    let rows = m["plugins"].as_array_mut().unwrap();
    rows.push(pyjson::loads("{\"name\": \"q-motion\", \"defaultEnabled\": false}").unwrap());
    rows.push(pyjson::loads("{\"name\": \"q-video\", \"defaultEnabled\": true}").unwrap());
    put(&repo, file, plug::dump(&m));
    for n in ["q-motion", "q-video"] {
        put(&repo, &format!("plugins/{n}/.claude-plugin/plugin.json"), format!("{{\"name\": \"{n}\", \"version\": \"{V}\"}}"));
    }
    ok(setup("apply", &repo, &p, &[]));
    let on = json(&p, ".claude/settings.json")["enabledPlugins"].clone();
    assert_eq!(on["q-video@qkit"], Value::Bool(true));
    for n in ["q-motion", "q-lab"] {
        assert!(on.get(format!("{n}@qkit")).is_none(), "{n} stays off");
    }
}

// ---------------------------------------------------------------- links and permission bits (Unix)

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    const SETTINGS: &str = ".claude/settings.json";

    fn mode(p: &Path, rel: &str) -> u32 {
        p.join(rel).metadata().unwrap().permissions().mode() & 0o777
    }
    /// `CLAUDE.md -> docs/A.md`, `.claude/settings.json -> ../conf/s.json` (0600), `.gitignore -> ignore` (0640).
    fn linked(t: &Tmp) -> PathBuf {
        let p = project(t);
        put(&p, ".git/HEAD", "ref: refs/heads/x\n");
        for (link, to, file, bits) in [
            ("CLAUDE.md", "docs/A.md", "docs/A.md", 0o644),
            (SETTINGS, "../conf/s.json", "conf/s.json", 0o600),
            (".gitignore", "ignore", "ignore", 0o640),
        ] {
            let text = std::fs::read_to_string(p.join(link)).unwrap_or_else(|_| "x/\n".into());
            put(&p, file, text);
            std::fs::set_permissions(p.join(file), std::fs::Permissions::from_mode(bits)).unwrap();
            let _ = std::fs::remove_file(p.join(link));
            symlink(to, p.join(link)).unwrap();
        }
        p
    }
    /// `tree` that also takes a link to nothing.
    fn names_and_bytes(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut m = BTreeMap::new();
        qfs::walk(root, &mut |w| {
            m.extend(w.files.iter().map(|f| (qfs::as_posix(&w.dir.join(f)), std::fs::read(w.dir.join(f)).ok())));
        });
        m
    }
    fn check(p: &Path, when: &str) {
        let to = |rel: &str| std::fs::read_link(p.join(rel)).map(|l| l.to_string_lossy().into_owned()).unwrap_or_default();
        let links = (to("CLAUDE.md"), to(SETTINGS), to(".gitignore"));
        assert_eq!(links, ("docs/A.md".into(), "../conf/s.json".into(), "ignore".into()), "{when}");
        assert_eq!((mode(p, "conf/s.json"), mode(p, "ignore")), (0o600, 0o640), "{when}");
    }

    #[test]
    fn links_and_modes_survive_both_kinds_of_undo() {
        let t = Tmp::new();
        let repo = kit(&t, b"fake");
        let p = linked(&t);
        let start = tree(&p);
        for word in ["kb", "flow"] {
            let extra: &[&str] = if word == "flow" { &["--folder"] } else { &[] };
            ok(plugin(word, &repo, &p, &[extra, &["--apply"]].concat()));
            check(&p, word);
            assert!(get(&p, "conf/s.json").contains("hook "), "{word}");
            let state = if word == "kb" { ".qkb" } else { ".workflow" };
            let stamp = core::list_backups(&p, state).unwrap().pop().unwrap();
            ok(plugin(word, &repo, &p, &["--rollback", &stamp]));
            check(&p, word);
            assert_eq!(tree(&p), start, "{word}");
        }
        // `q setup` itself does not touch a linked settings.json; CLAUDE.md is written by the package installers
        let (code, text) = setup("apply", &repo, &p, &[]);
        assert!(code == 1 && text.contains(".claude/settings.json la link"), "{text}");
        assert_eq!(tree(&p), start);
        for (rel, file) in [(SETTINGS, "conf/s.json"), (".gitignore", "ignore")] {
            std::fs::remove_file(p.join(rel)).unwrap();
            std::fs::rename(p.join(file), p.join(rel)).unwrap();
        }
        let start = tree(&p);
        for way in ["plugin", "folder"] {
            for step in ["apply", "rollback"] {
                let words = if step == "apply" { ["--way", way].to_vec() } else { vec!["--apply"] };
                ok(setup(step, &repo, &p, &words));
                assert_eq!(std::fs::read_link(p.join("CLAUDE.md")).unwrap(), Path::new("docs/A.md"), "{way} {step}");
                assert_eq!((mode(&p, SETTINGS), mode(&p, ".gitignore")), (0o600, 0o640), "{way} {step}");
                assert_eq!(tree(&p) == start, step == "rollback", "{way} {step}");
            }
        }
    }

    /// `CLAUDE.md` and `AGENTS.md` are often one file, also through more than one link. (link, target)…
    const ONE_FILE: [&[(&str, &str)]; 9] = [
        &[("AGENTS.md", "CLAUDE.md")],
        &[("CLAUDE.md", "AGENTS.md")],
        &[("CLAUDE.md", ".claude/CLAUDE.md")],
        &[(".claude/CLAUDE.md", "../CLAUDE.md")],
        &[("AGENTS.md", "docs/A.md"), ("docs/A.md", "../docs/B.md"), ("docs/B.md", "../CLAUDE.md")],
        &[("AGENTS.md", "docs/A.md"), ("CLAUDE.md", "docs/A.md"), (".claude/rules/a.md", "../../AGENTS.md")],
        &[("CLAUDE.md", ".claude/rules/main.md"), ("AGENTS.md", "CLAUDE.md")],
        &[(".claude/rules", "../docs"), ("CLAUDE.md", "docs/CLAUDE.md")],
        &[("docs", ".claude/more"), ("CLAUDE.md", "docs/A.md")],
    ];

    /// The links, and the text of `CLAUDE.md` at the end of them (`text` empty: no such file).
    fn one_file(t: &Tmp, name: &str, links: &[(&str, &str)], text: &str) -> PathBuf {
        let p = t.dir(name);
        put(&p, ".claude/rules-of-mine/own.md", "own\n");
        std::fs::create_dir_all(p.join(".claude/more")).unwrap();
        for (link, to) in links {
            std::fs::create_dir_all(p.join(link).parent().unwrap()).unwrap();
            symlink(to, p.join(link)).unwrap();
        }
        for folder in ["docs", ".claude/rules"] {
            let _ = std::fs::create_dir_all(p.join(folder));
        }
        if !text.is_empty() {
            std::fs::write(p.join("CLAUDE.md"), text).unwrap();
        }
        p
    }

    #[test]
    fn claude_and_agents_can_be_one_file() {
        let t = Tmp::new();
        let repo = kit_with_code(&t);
        for (i, links) in ONE_FILE.iter().enumerate() {
            for way in ["plugin", "folder"] {
                let p = one_file(&t, &format!("p{i}{way}"), links, "# mine\n");
                let start = tree(&p);
                let same = |when: &str| {
                    for (link, to) in *links {
                        assert_eq!(std::fs::read_link(p.join(link)).unwrap(), Path::new(to), "{links:?} {way} {when}");
                    }
                };
                ok(setup("plan", &repo, &p, &["--way", way]));
                let out = ok(setup("apply", &repo, &p, &["--way", way]));
                assert!(out.contains("APPLY OK") && get(&p, "CLAUDE.md").contains(GUIDE_BEGIN), "{links:?} {way}: {out}");
                same("apply");
                ok(setup("rollback", &repo, &p, &["--apply"]));
                assert_eq!(tree(&p), start, "{links:?} {way}");
                same("rollback");
                // a note written through the other name is kept
                ok(setup("apply", &repo, &p, &["--way", way]));
                put(&p, "CLAUDE.md", get(&p, "CLAUDE.md") + "later\n");
                ok(setup("rollback", &repo, &p, &["--apply"]));
                assert_eq!(get(&p, "CLAUDE.md").replace("\n\n", "\n"), "# mine\nlater\n", "{links:?} {way}");
                same("second rollback");
                // the block alone, and its uninstall
                put(&p, "CLAUDE.md", "# mine\n");
                ok(plugin("core", &repo, &p, &["--plugins", "q-code", "--apply"]));
                ok(plugin("core", &repo, &p, &["--uninstall", "--apply"]));
                assert_eq!(get(&p, "CLAUDE.md"), "# mine\n", "{links:?}");
                same("uninstall");
            }
        }
    }

    /// `.claude/CLAUDE.md -> ../CLAUDE.md` where the run makes the file.
    #[test]
    fn a_link_to_a_claude_md_that_is_not_there_yet() {
        let t = Tmp::new();
        let repo = kit_with_code(&t);
        let p = one_file(&t, "p", &[(".claude/CLAUDE.md", "../CLAUDE.md"), ("AGENTS.md", "CLAUDE.md")], "");
        let start = names_and_bytes(&p);
        ok(setup("apply", &repo, &p, &[]));
        assert!(get(&p, "AGENTS.md").contains(GUIDE_BEGIN));
        ok(setup("rollback", &repo, &p, &["--apply"]));
        let mut left = names_and_bytes(&p);
        left.retain(|f, _| !f.contains("/.qkit-backup/"));
        assert_eq!(left, start);
    }

    /// Another file that must stay and does not (here a link to the `.gitignore` that the run writes) still stops it.
    #[test]
    fn a_change_of_another_kept_file_still_rolls_back() {
        let t = Tmp::new();
        let repo = kit_with_code(&t);
        for (i, links) in ONE_FILE.iter().enumerate() {
            let p = one_file(&t, &format!("p{i}"), links, "# mine\n");
            put(&p, ".git/HEAD", "ref: refs/heads/x\n");
            put(&p, ".gitignore", "x\n");
            symlink("../.gitignore", p.join(".claude/kept.md")).unwrap();
            let start = tree(&p);
            let (code, out) = setup("apply", &repo, &p, &[]);
            assert!(code == 3 && out.contains("da doi trong luc cai"), "{links:?}: {code} {out}");
            assert_eq!(tree(&p), start, "{links:?}");
        }
    }

    /// `q setup config` writes one file, which may be a link inside the project.
    #[test]
    fn a_linked_flow_config_is_converted_and_undone_in_place() {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        let config = ".workflow/workflow.config.json";
        put(&p, "conf/flow.json", "{\"schema\": 1, \"mode\": \"solo\"}\n");
        std::fs::set_permissions(p.join("conf/flow.json"), std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::create_dir_all(p.join(".workflow")).unwrap();
        symlink("../conf/flow.json", p.join(config)).unwrap();
        let start = tree(&p);
        for step in ["config", "rollback"] {
            ok(setup(step, &repo, &p, &["--apply"]));
            assert_eq!(std::fs::read_link(p.join(config)).unwrap(), Path::new("../conf/flow.json"), "{step}");
            assert_eq!(mode(&p, "conf/flow.json"), 0o600, "{step}");
            assert_eq!(tree(&p) == start, step == "rollback", "{step}");
        }
    }

    #[test]
    fn a_plain_file_keeps_its_mode_through_both_kinds_of_undo() {
        let t = Tmp::new();
        let (repo, p) = (kit(&t, b"fake"), project(&t));
        std::fs::set_permissions(p.join(SETTINGS), std::fs::Permissions::from_mode(0o600)).unwrap();
        ok(plugin("kb", &repo, &p, &["--apply"]));
        assert_eq!(mode(&p, SETTINGS), 0o600);
        let stamp = core::list_backups(&p, ".qkb").unwrap().pop().unwrap();
        ok(plugin("kb", &repo, &p, &["--rollback", &stamp]));
        assert_eq!(mode(&p, SETTINGS), 0o600);
        ok(setup("apply", &repo, &p, &[]));
        assert_eq!(mode(&p, SETTINGS), 0o600);
        ok(setup("rollback", &repo, &p, &["--apply"]));
        assert_eq!(mode(&p, SETTINGS), 0o600);
    }

    /// The settings and the q-flow config are written by `q setup` itself, not by the installer core.
    #[test]
    fn setup_does_not_write_through_a_link_out_of_the_project() {
        let t = Tmp::new();
        let repo = kit(&t, b"fake");
        let theirs = t.dir("theirs");
        for (rel, text, to, cmds) in [
            (SETTINGS, "{}\n", "a.json", &["plan", "apply"][..]),
            (SETTINGS, "", "nothing.json", &["plan", "apply"][..]),
            (".gitignore", "x\n", "b", &["plan", "apply"][..]),
            (".workflow/workflow.config.json", "{\"schema\": 1}\n", "c.json", &["plan", "apply", "config"][..]),
        ] {
            let p = t.dir(&format!("p-{to}"));
            put(&p, ".git/HEAD", "ref: refs/heads/x\n");
            if !text.is_empty() {
                put(&theirs, to, text);
            }
            std::fs::create_dir_all(p.join(rel).parent().unwrap()).unwrap();
            symlink(theirs.join(to), p.join(rel)).unwrap();
            let before = (names_and_bytes(&theirs), names_and_bytes(&p));
            for cmd in cmds {
                let extra: &[&str] = if *cmd == "config" { &["--apply"] } else { &[] };
                let (code, out) = setup(cmd, &repo, &p, extra);
                assert!(code != 0 && out.contains(rel), "{cmd} {rel} -> {to}: {code} {out}");
                assert_eq!((names_and_bytes(&theirs), names_and_bytes(&p)), before, "{cmd} {rel}");
            }
            assert!(std::fs::read_link(p.join(rel)).is_ok());
        }
    }
}

// ---------------------------------------------------------------- the Q Kit block of CLAUDE.md

const GUIDE_BEGIN: &str = "<!-- BEGIN qkit:q-core -->";

/// `kit` and one more plugin, `q-code`.
fn kit_with_code(t: &Tmp) -> PathBuf {
    let repo = kit(t, b"fake");
    let about = format!("{{\"name\": \"q-code\", \"version\": \"{V}\"}}");
    put(&repo, "plugins/q-code/.claude-plugin/plugin.json", about);
    let rel = ".claude-plugin/marketplace.json";
    let list = get(&repo, rel).replace("\"plugins\": [", "\"plugins\": [{\"name\": \"q-code\"}, ");
    put(&repo, rel, list);
    repo
}

#[test]
fn setup_writes_the_block_and_keeps_the_users_text() {
    let t = Tmp::new();
    let (repo, p) = (kit_with_code(&t), project(&t));
    let (start, own) = (tree(&p), get(&p, "CLAUDE.md"));
    let log = t.0.join("plan.log");
    ok(setup("plan", &repo, &p, &["--log", &log.to_string_lossy()]));
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("khoi Q Kit trong CLAUDE.md") && log.contains("khối q-core trong CLAUDE.md"), "{log}");
    assert_eq!(tree(&p), start, "a plan writes nothing");
    ok(setup("apply", &repo, &p, &[]));
    let text = get(&p, "CLAUDE.md");
    assert!(text.starts_with(&own) && text.matches(GUIDE_BEGIN).count() == 1, "{text}");
    for skill in ["`q-code:change`", "`q-code:debug`", "`q-design:web`", "`q-design:deck`"] {
        assert!(text.contains(skill), "{text}");
    }
    // again, from the program alone: nothing to do, one block
    ok(plugin("core", &repo, &p, &["--apply"]));
    assert_eq!(get(&p, "CLAUDE.md"), text);
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
    assert!(!p.join(".qkit").exists());
    ok(setup("apply", &repo, &p, &["--no-claude-md"]));
    assert_eq!(get(&p, "CLAUDE.md"), own);
}

#[test]
fn the_block_names_only_what_is_on() {
    let t = Tmp::new();
    let repo = kit_with_code(&t);
    // folder way: q-design comes as folders with names of their own
    let p = t.dir("folder");
    ok(setup("apply", &repo, &p, &["--way", "folder"]));
    let text = get(&p, "CLAUDE.md");
    assert!(text.contains("`q-code:change`") && text.contains("`design-web`") && !text.contains("q-design:"), "{text}");
    // on its own: what the settings files of the project turn on
    let p = t.dir("own");
    put(&p, ".claude/settings.json", "{\"enabledPlugins\": {\"q-code@qkit\": true, \"q-design@qkit\": false}}");
    ok(plugin("core", &repo, &p, &["--apply"]));
    let text = get(&p, "CLAUDE.md");
    assert!(text.contains("`q-code:debug`") && !text.contains("design"), "{text}");
    // both off later: the block goes, and with it the file that the install made
    put(&p, ".claude/settings.json", "{}");
    ok(plugin("core", &repo, &p, &["--plugins", "q-write", "--apply"]));
    assert!(!p.join("CLAUDE.md").exists());
    let p = t.dir("none");
    assert!(ok(plugin("core", &repo, &p, &["--plugins", "q-kb", "--apply"])).contains("--plugins q-code,q-design"));
    assert_eq!(tree(&p).len(), 0);
}

#[test]
fn the_block_keeps_its_language_and_leaves_with_uninstall() {
    let t = Tmp::new();
    let (repo, p) = (kit_with_code(&t), project(&t));
    let start = tree(&p);
    let on = ["--plugins", "q-code", "--apply"];
    ok(plugin("core", &repo, &p, &[&on[..], &["--language", "ja"]].concat()));
    let text = get(&p, "CLAUDE.md");
    assert!(text.contains("原因不明の不具合 `q-code:debug`"), "{text}");
    ok(plugin("core", &repo, &p, &on));
    assert_eq!(get(&p, "CLAUDE.md"), text, "no setting: the language of the block stays");
    put(&p, ".qkit.json", "{\"language\": \"en\"}");
    ok(plugin("core", &repo, &p, &on));
    assert!(get(&p, "CLAUDE.md").contains(": code change `q-code:change`"));
    // the user's text around the block stays
    put(&p, "CLAUDE.md", format!("{}\nmy last line\n", get(&p, "CLAUDE.md")));
    ok(plugin("core", &repo, &p, &["--uninstall", "--apply"]));
    let text = get(&p, "CLAUDE.md");
    assert!(text.starts_with("# mine") && text.contains("my last line") && !text.contains("qkit:q-core"), "{text}");
    // an edited block is the user's
    let p = t.dir("edited");
    ok(plugin("core", &repo, &p, &on));
    let text = get(&p, "CLAUDE.md").replace("q-code:change", "my-skill");
    put(&p, "CLAUDE.md", &text);
    ok(plugin("core", &repo, &p, &["--plugins", "q-code,q-design", "--apply"]));
    assert_eq!(get(&p, "CLAUDE.md"), text);
    assert!(start.contains_key("CLAUDE.md"));
}

/// A note written into `CLAUDE.md` after the install stays: the way back takes out only the blocks, that of q-core and
/// that of q-flow (folder install).
#[test]
fn rollback_keeps_a_later_note_of_the_user() {
    let t = Tmp::new();
    let repo = kit_with_code(&t);
    for (i, (way, blocks)) in [(&[][..], 1), (&["--way", "folder"][..], 2)].into_iter().enumerate() {
        let p = t.dir(&format!("p{i}"));
        put(&p, "CLAUDE.md", "# mine\n");
        ok(setup("apply", &repo, &p, way));
        let text = get(&p, "CLAUDE.md");
        assert_eq!(text.matches("<!-- BEGIN qkit:").count(), blocks, "{text}");
        put(&p, "CLAUDE.md", format!("{text}\nmy later note\n"));
        let out = ok(setup("rollback", &repo, &p, &["--apply"]));
        let left = get(&p, "CLAUDE.md");
        assert!(left.starts_with("# mine\n\n") && left.ends_with("\nmy later note\n"), "{left}");
        assert!(!left.contains("qkit") && left.lines().count() < 7 && !out.contains("CANH BAO"), "{left}{out}");
    }
}

/// Words written inside the block go away with it: the output and the log name the copy where it is at the end.
#[test]
fn rollback_names_the_copy_of_a_block_the_user_changed() {
    let t = Tmp::new();
    let (repo, p) = (kit_with_code(&t), project(&t));
    let own = get(&p, "CLAUDE.md");
    ok(setup("apply", &repo, &p, &[]));
    let later = get(&p, "CLAUDE.md").replace("<!-- END qkit:q-core -->", "my words\n<!-- END qkit:q-core -->");
    put(&p, "CLAUDE.md", &later);
    let out = ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(get(&p, "CLAUDE.md"), own);
    let line = out.lines().find(|l| l.starts_with("CANH BAO CLAUDE.md: ")).unwrap_or_else(|| panic!("{out}"));
    assert_eq!(get(&p, line.rsplit(' ').next().unwrap()), later);
    let log = out.trim_end().rsplit("log ").next().unwrap().to_owned();
    assert!(std::fs::read_to_string(log).unwrap().contains(line));
}

#[test]
fn a_folder_named_claude_md_is_a_warning() {
    let t = Tmp::new();
    let (repo, p) = (kit_with_code(&t), t.dir("p"));
    put(&p, "CLAUDE.md/notes.md", "mine\n");
    for step in ["plan", "apply"] {
        let out = ok(setup(step, &repo, &p, &[]));
        assert!(out.contains("CANH BAO khoi Q Kit trong CLAUDE.md khong ghi duoc") && out.contains("OK"), "{step}: {out}");
    }
    assert_eq!(get(&p, "CLAUDE.md/notes.md"), "mine\n");
}

/// The block is an extra: what stops it does not stop the kit.
#[test]
fn a_block_that_cannot_be_written_is_a_warning() {
    let t = Tmp::new();
    let (repo, p) = (kit_with_code(&t), project(&t));
    let text = format!("# mine\n{GUIDE_BEGIN}\nsomebody else's\n<!-- END qkit:q-core -->\n");
    put(&p, "CLAUDE.md", &text);
    let out = ok(setup("apply", &repo, &p, &[]));
    assert!(out.contains("CANH BAO khoi Q Kit trong CLAUDE.md khong ghi duoc") && out.contains("APPLY OK"), "{out}");
    assert_eq!(get(&p, "CLAUDE.md"), text);
}
