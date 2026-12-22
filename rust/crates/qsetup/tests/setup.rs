//! `q setup` end to end on scratch projects: a small Q Kit source tree with a stand-in `bin/`, no network, no real `q`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use qlib::hash::sha256_hex;
use qlib::pyjson::{self, Value};
use qlib::time::Clock;
use qlib::{fs as qfs, out, zipx};
use qsetup::core::{self, InstallError, Package, Src};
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

/// The `bin/` layout of 03-commands § 5.1 with `exe` as the program of every platform.
fn bin(root: &Path, exe: &[u8]) {
    let files = ["q", "q.exe", "linux-x64/q", "linux-arm64/q"];
    let mut sums = String::new();
    for f in files {
        put(root, &format!("bin/{f}"), exe);
        sums += &format!("{}  {f}\n", sha256_hex(exe));
    }
    put(root, "bin/SHA256SUMS", sums);
}

const PLUGINS: [(&str, &[&str]); 5] = [
    ("q-core", &["doctor"]),
    ("q-kb", &["search", "update", "index", "request"]),
    ("q-flow", &["card", "team"]),
    ("q-write", &["edit", "digest"]),
    ("q-design", &["web", "chart"]),
];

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
    let hook = "{\"hooks\": [{\"type\": \"command\", \"command\": \"exec x/bin/q.exe hook --plugin q-core\"}]}";
    let events: Vec<String> = ["SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure"]
        .iter()
        .map(|e| format!("\"{e}\": [{hook}]"))
        .collect();
    put(&core_dir, "hooks/hooks.json", format!("{{\"hooks\": {{{}}}}}", events.join(", ")));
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

/// Run `q <words…>`: exit code and everything printed. One at a time: `qlib::out` has one buffer per process.
fn q(words: &[&str]) -> (i32, String) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let argv: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let (o, e, code) = out::capture(|| qsetup::dispatch(&argv));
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

/// A project with a script install of `ver` (3.x) that has q-core, q-kb on and q-flow off.
fn with_3x(p: &Path, ver: &str) {
    let rel = if ver == "3.0.1" { ".claude/ai-skills/v3.0.1" } else { ".claude/qkit/v3.1.0" };
    let dir = p.join(rel);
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
    assert!(p.join(&v).join(format!("q-core-v{V}/bin/q.exe")).is_file());
    assert!(ok(setup("plan", &repo, &p, &[])).contains("DA CAI"));
    assert!(ok(setup("backups", &repo, &p, &[])).contains("buoc done"));
    assert!(ok(setup("rollback", &repo, &p, &[])).contains("DRYRUN"));
    assert!(p.join(&v).is_dir(), "a rollback without --apply writes nothing");
    ok(setup("rollback", &repo, &p, &["--apply"]));
    assert_eq!(tree(&p), start);
    assert!(!p.join(".claude/qkit").exists());
    assert_eq!(setup("rollback", &repo, &p, &["--apply"]).0, 1, "nothing left to undo");
}

#[test]
fn upgrade_from_3x_keeps_switches_and_the_old_version() {
    for ver in ["3.0.1", "3.1.0"] {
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
        for (k, h) in mid.iter().filter(|(k, _)| !k.contains("install-record") && !k.starts_with(".qkit-backup/")) {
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
    let own = if cfg!(windows) { "q.exe" } else { "linux-x64/q" }; // one file only: hashing it is slow in a debug build
    let core_dir = repo.join("plugins/q-core");
    let sums = get(&core_dir, "bin/SHA256SUMS").replace(
        &format!("{}  {own}\n", sha256_hex(b"fake")),
        &format!("{}  {own}\n", sha256_hex(&exe)),
    );
    put(&core_dir, "bin/SHA256SUMS", sums);
    put(&core_dir, &format!("bin/{own}"), &exe);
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
    put(&repo, "plugins/q-core/bin/linux-x64/q", "changed");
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
        assert!(one.contains_key(".claude/qkit/bin/q.exe"), "{word}");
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
    assert!(p.join(".claude/qkit/bin/q.exe").is_file());
    ok(plugin("design", &repo, &p, &["--uninstall", "--apply"]));
    assert!(!p.join(".claude/qkit/bin/q.exe").exists());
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
    assert!(code == 2 && text.contains("Upgrade to Q Kit 3.0.1 first"), "{text}");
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

fn zip_plugin(repo: &Path, bundle: &Path, name: &str, evil: bool) -> String {
    let (root, stem) = (repo.join("plugins").join(name), format!("{name}-v{V}"));
    let member = |n: String, data: Vec<u8>| zipx::Member { name: n, data, deflate: true, mode: Some(0o644) };
    let mut l: Vec<zipx::Member> = tree(&root)
        .into_keys()
        .map(|rel| member(format!("{stem}/{rel}"), std::fs::read(root.join(&rel)).unwrap()))
        .collect();
    if evil {
        l.push(member(format!("{stem}/../../evil"), b"x".to_vec()));
    }
    let data = zipx::to_bytes(&l).unwrap();
    std::fs::write(bundle.join(format!("{stem}.zip")), &data).unwrap();
    format!("{}  {stem}.zip\n", sha256_hex(&data))
}

fn bundle(t: &Tmp, repo: &Path, evil: Option<&str>) -> PathBuf {
    let b = t.dir("bundle");
    let sums: String = PLUGINS.iter().map(|(n, _)| zip_plugin(repo, &b, n, evil == Some(*n))).collect();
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
    let b = bundle(&t, &repo, Some("q-flow"));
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
