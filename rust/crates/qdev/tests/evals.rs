//! `qdev evals …`: the tests of tools/tests/test_evals.py and tools/evals/test_blind_eval.py. No test starts the
//! real `claude`: where a command can start it, PATH holds only a folder with a fake shell script (or nothing).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use qlib::pyjson::{self, Value};
use qlib::{obj, proc};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::RwLock;

/// No repository variables of a git hook: the tests work only in their own temporary folders.
fn no_git(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS {
        c.env_remove(k);
    }
    c
}

/// A script written by one test must not be held open by the fork of another one ("text file busy").
static SPAWN: RwLock<()> = RwLock::new(());

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(qlib::fs::temp_dir("evals-test-").expect("temp"))
    }
    fn at(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.0.clone(), |p, part| p.join(part))
    }
    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let path = self.at(rel);
        write(&path, content);
        path
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, content: &str) {
    let _lock = SPAWN.write().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, content).expect("write");
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn repo() -> PathBuf {
    qlib::fs::abspath(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(".."))
}

fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// (exit code, stdout followed by stderr) of `qdev evals <args>`; `env` sets variables.
fn qdev(args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_qdev"));
    no_git(&mut c);
    c.arg("evals").args(args).env_remove("AI_SKILLS_SOLO_TERMS").stdin(std::process::Stdio::null());
    c.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let child = {
        let _lock = SPAWN.read().unwrap_or_else(|e| e.into_inner());
        c.spawn().expect("qdev")
    };
    let o: Output = child.wait_with_output().expect("wait");
    let both = [o.stdout, o.stderr].concat();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&both).into_owned())
}

fn has(out: &str, part: &str) {
    assert!(out.contains(part), "missing {part:?} in:\n{out}");
}

// ---------------------------------------------------------------- trigger test files

const QUERIES: [(&str, &str, &str); 3] = [
    ("vi", "Làm giúp mình màn hình số {} cho đẹp hơn", "Câu hỏi không liên quan số {} về thời tiết hôm nay"),
    ("en", "Please polish screen number {} of the app", "Unrelated question number {} about the weather"),
    ("ja", "画面{}のデザインを整えてください", "今日の天気について質問{}です"),
];

fn case(skill: &str, lang: &str, kind: &str, n: usize, query: String) -> Value {
    let mut item = obj! {"id" => format!("{skill}-{lang}-{kind}{n:02}"), "lang" => lang,
                         "should_trigger" => kind == "t", "query" => query};
    let map = item.as_object_mut().expect("object");
    if kind == "o" {
        map.insert("on_topic".into(), true.into());
    }
    if kind != "t" {
        map.insert("near".into(), "none".into());
    }
    item
}

fn eval_file(plugin: &str, skill: &str, invocation: &str) -> Value {
    let kind = if invocation == "model" { "t" } else { "o" };
    let mut cases = Vec::new();
    for (lang, good, bad) in QUERIES {
        for (template, k, count) in [(good, kind, 5), (bad, "n", 3)] {
            for i in 1..=count {
                let query = template.replace("{}", &(i + 10 * skill.len()).to_string());
                cases.push(case(skill, lang, k, i, query));
            }
        }
    }
    obj! {"plugin" => plugin, "skill" => skill, "invocation" => invocation, "cases" => cases}
}

fn cases_of(data: &mut Value) -> &mut Vec<Value> {
    data.get_mut("cases").and_then(Value::as_array_mut).expect("cases")
}

fn set(data: &mut Value, index: usize, key: &str, value: impl Into<Value>) {
    cases_of(data)[index][key] = value.into();
}

fn save(t: &Tmp, data: &Value) {
    let (plugin, skill) = (data["plugin"].as_str().expect("plugin"), data["skill"].as_str().expect("skill"));
    let body = pyjson::dumps(data, pyjson::Opts::utf8().indent(2));
    t.write(&format!("repo/plugins/{plugin}/evals/{skill}.triggers.json"), &body);
}

fn skill_md(t: &Tmp, rel: &str, name: &str, manual: bool) {
    let extra = if manual { "disable-model-invocation: true\n" } else { "" };
    let body = format!("---\nname: {name}\ndescription: \"Show things.\"\n{extra}---\n\n# {name}\n");
    t.write(&format!("{rel}/skills/{name}/SKILL.md"), &body);
}

fn plugin_json(t: &Tmp, rel: &str, name: &str) {
    t.write(&format!("{rel}/.claude-plugin/plugin.json"), &format!("{{\"name\": \"{name}\", \"version\": \"1.0.0\"}}\n"));
}

fn configs(t: &Tmp, sets: &[(&str, &[&str])]) {
    let list: Vec<Value> = sets
        .iter()
        .map(|(n, p)| obj! {"name" => *n, "plugins" => p.iter().map(|x| Value::from(*x)).collect::<Vec<_>>()})
        .collect();
    t.write("repo/tools/evals/smoke-configs.json", &pyjson::dumps(&obj! {"configs" => list}, pyjson::Opts::utf8()));
}

/// A repository with plugin 'demo': skill 'show' (model) and 'admin' (manual), and their test files.
fn demo_root() -> (Tmp, String) {
    let t = Tmp::new();
    configs(&t, &[("all", &["demo"])]);
    plugin_json(&t, "repo/plugins/demo", "demo");
    skill_md(&t, "repo/plugins/demo", "show", false);
    skill_md(&t, "repo/plugins/demo", "admin", true);
    save(&t, &eval_file("demo", "show", "model"));
    save(&t, &eval_file("demo", "admin", "manual"));
    let root = s(&t.at("repo"));
    (t, root)
}

fn validate(root: &str) -> (i32, String) {
    qdev(&["trigger", "validate", "--root", root], &[])
}

#[test]
fn repository_test_files_are_valid() {
    let (code, out) = validate(&s(&repo()));
    assert_eq!(code, 0, "{out}");
    has(&out, "validate: OK (");
    assert!(!out.contains("(0 file(s)"));
}

#[test]
fn a_manual_beta_skill_needs_no_cases_yet() {
    let (t, root) = demo_root();
    let beta = |manual: &str| {
        format!("---\nname: new\ndescription: \"Show things.\"\n{manual}metadata:\n  status: beta\n---\n\n# new\n")
    };
    t.write("repo/plugins/demo/skills/new/SKILL.md", &beta("disable-model-invocation: true\n"));
    let (code, out) = validate(&root);
    assert_eq!(code, 0, "{out}");
    has(&out, "demo:new manual, beta: no trigger cases yet");
    // a skill the model may open needs its cases, beta or not
    t.write("repo/plugins/demo/skills/new/SKILL.md", &beta(""));
    let (code, out) = validate(&root);
    assert_eq!(code, 1, "{out}");
    has(&out, "no test file plugins/demo/evals/new.triggers.json");
}

#[test]
fn good_files_pass() {
    let (_t, root) = demo_root();
    let (code, out) = validate(&root);
    assert_eq!(code, 0, "{out}");
    has(&out, "demo:admin manual vi=5/3 en=5/3 ja=5/3");
    has(&out, "validate: OK (2 file(s), 0 error(s))");
}

/// Change the 'demo:show' or 'demo:admin' file and expect one error.
fn refused(skill: &str, invocation: &str, change: impl FnOnce(&mut Value), want: &[&str]) {
    let (t, root) = demo_root();
    let mut data = eval_file("demo", skill, invocation);
    change(&mut data);
    save(&t, &data);
    let (code, out) = validate(&root);
    assert_eq!(code, 1, "{out}");
    for part in want {
        has(&out, part);
    }
}

#[test]
fn bad_trigger_files_are_refused() {
    refused("show", "model", |d| cases_of(d).retain(|c| c["id"] != "show-ja-t05"), &["language ja needs at least"]);
    refused("show", "model", |d| cases_of(d).retain(|c| c["lang"] != "en"), &["language en needs"]);
    refused("admin", "manual", |d| set(d, 0, "should_trigger", true), &["never called by the model"]);
    refused("admin", "model", |_| {}, &["invocation 'model' but SKILL.md says 'manual'"]);
    refused("show", "model", |d| set(d, 0, "query", "Lam giup minh man hinh nay"), &["does not look like Vietnamese"]);
    refused(
        "show",
        "model",
        |d| {
            let first = cases_of(d)[0]["query"].clone();
            set(d, 1, "query", first);
            set(d, 2, "id", "show-en-t03");
        },
        &["same query as", "id must be"],
    );
    refused("show", "model", |d| set(d, 5, "query", "/demo:show please"), &["must not call the skill by name"]);
    refused("show", "model", |d| set(d, 5, "near", "nothing-like-this"), &["near must name a skill"]);
    refused(
        "show",
        "model",
        |d| {
            let mut twice = cases_of(d)[0].clone();
            twice["query"] = "Một câu hỏi khác hẳn để chỉ id bị trùng".into();
            cases_of(d).push(twice);
        },
        &["id also in"],
    );
}

#[test]
fn case_ids_are_unique_per_plugin_only() {
    let (t, root) = demo_root();
    plugin_json(&t, "repo/plugins/other", "other");
    skill_md(&t, "repo/plugins/other", "show", false);
    save(&t, &eval_file("other", "show", "model"));
    let (_, out) = validate(&root);
    assert!(!out.contains("id also in"), "{out}");
}

#[test]
fn missing_unknown_and_unreadable_files() {
    let (t, root) = demo_root();
    std::fs::remove_file(t.at("repo/plugins/demo/evals/show.triggers.json")).expect("remove");
    save(&t, &eval_file("demo", "ghost", "model"));
    t.write("repo/plugins/demo/evals/bad.triggers.json", "{");
    let (code, out) = validate(&root);
    assert_eq!(code, 1);
    has(&out, "no test file plugins/demo/evals/show.triggers.json");
    has(&out, "skill demo:ghost not found");
    has(&out, "bad.triggers.json: not valid JSON (JSONDecodeError)");
}

#[test]
fn repository_sets_and_smoke_specs() {
    let four = ["q-design", "q-write", "q-kb", "q-flow"];
    let text = read(&repo().join("tools").join("evals").join("smoke-configs.json"));
    let data = pyjson::loads(&text).expect("json");
    let mut got: Vec<Vec<String>> = Vec::new();
    let mut names = Vec::new();
    for c in data["configs"].as_array().expect("configs") {
        names.push(c["name"].as_str().expect("name").to_owned());
        let mut p: Vec<String> = c["plugins"].as_array().expect("plugins").iter().map(|v| v.as_str().unwrap_or("").to_owned()).collect();
        p.sort();
        got.push(p);
    }
    let mut want: Vec<Vec<&str>> = four.iter().map(|p| vec![*p]).collect();
    want.extend([four.to_vec(), vec!["q-flow", "q-write"], vec!["q-flow", "q-kb"]]);
    want.iter_mut().for_each(|w| w.sort_unstable());
    got.sort();
    want.sort();
    assert_eq!(got, want);
    assert!(names.iter().any(|n| n == "all"));
    for name in four {
        let spec = pyjson::loads(&read(&repo().join("plugins").join(name).join("tests/smoke/smoke.json"))).expect("spec");
        let checks = spec["claude_checks"].as_array().expect("checks");
        assert!(checks.iter().any(|c| c["id"] == "S0-4"), "{name}");
        for c in checks {
            assert!(!c["prompt"].as_str().unwrap_or("").trim().is_empty() && !c["expect"].as_str().unwrap_or("").is_empty());
        }
    }
}

// ---------------------------------------------------------------- trigger plan, run refusals, score

#[test]
fn plan_counts_and_runs_nothing() {
    let (t, root) = demo_root();
    let empty = s(&t.at("nothing"));
    let (code, out) = qdev(&["trigger", "plan", "--root", &root, "--tokens-per-run", "1000"], &[("PATH", &empty)]);
    assert_eq!(code, 0, "{out}");
    has(&out, "48 case(s) x 3 run(s) = 144 claude run(s); config all (1 plugin(s)); about 144,000 input tokens");
    has(&out, "claude -p \"Please polish screen number 41 of the app\" --output-format stream-json --verbose --max-turns 1 --plugin-dir ");
    let (code, out) = qdev(&["trigger", "plan", "--root", &root, "--config", "nope"], &[]);
    assert_eq!(code, 1);
    has(&out, "unknown --config 'nope' (known: all)");
}

#[test]
fn run_refusals_and_bad_use() {
    let (t, root) = demo_root();
    let empty = s(&t.at("nothing"));
    let env = [("PATH", empty.as_str())];
    let out_file = s(&t.at("r.jsonl"));
    let inside = s(&t.at("repo/r.jsonl"));
    let check = |args: &[&str], want: &str| {
        let (code, out) = qdev(args, &env);
        assert_eq!(code, 2, "{out}");
        has(&out, want);
    };
    check(&["trigger", "run", "--root", &root, "--out", &out_file], "add --yes to start");
    check(&["trigger", "run", "--yes", "--root", &root], "--out <results.json> is required");
    check(&["trigger", "run", "--yes", "--root", &root, "--out", &inside], "outside the repository");
    check(&["trigger", "run", "--yes", "--root", &root, "--out", &out_file], "claude not found on PATH");
    check(&["trigger", "score"], "score needs a results file");
    check(&["trigger", "score", &out_file], "cannot read");
    check(&["trigger", "dance"], "invalid choice");
    check(&["trigger", "plan", "--lang", "xx"], "invalid choice");
    check(&["trigger", "plan", "--min-pass", "x"], "invalid float value");
    assert!(!t.at("r.jsonl").exists() && !t.at("repo/r.jsonl").exists());
}

fn run_of(triggered: bool, skill: &str) -> Value {
    let skills: Vec<Value> = if skill.is_empty() { Vec::new() } else { vec![skill.into()] };
    obj! {"triggered" => triggered, "skills" => skills}
}

fn result_case(id: &str, should: bool, runs: Vec<Value>) -> Value {
    obj! {"plugin" => "d", "skill" => "web", "id" => id, "lang" => "en", "should_trigger" => should, "runs" => runs}
}

#[test]
fn score_counts_rates_wrong_skills_and_invalid_runs() {
    let t = Tmp::new();
    let report = |cases: Vec<Value>| {
        let body = pyjson::dumps(&obj! {"tool" => "trigger_eval", "cases" => cases}, pyjson::Opts::utf8());
        s(&t.write("report.json", &body))
    };
    let file = report(vec![
        result_case("web-en-t01", true, vec![run_of(true, "d:web"), run_of(true, "d:web"), run_of(false, "")]),
        result_case("web-en-n01", false, vec![run_of(true, "d:web"), run_of(true, "d:web"), run_of(false, "d:report")]),
    ]);
    let (code, out) = qdev(&["trigger", "score", &file], &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "FAIL web-en-n01 should_trigger=false rate=0.67");
    has(&out, "other skills called: d:report x1");
    has(&out, "d:web en                         1/2");
    has(&out, "score: FAIL 1/2 case(s) pass (50%, minimum 80%)");
    assert_eq!(qdev(&["trigger", "score", &file, "--min-pass", "0.5"], &[]).0, 0);
    let timeout = obj! {"valid" => false, "error" => "timeout"};
    let good = run_of(true, "d:web");
    let file = report(vec![result_case("web-en-t01", true, vec![good.clone(), good.clone(), good, timeout])]);
    let (code, out) = qdev(&["trigger", "score", &file, "--min-pass", "0.5"], &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "invalid runs: 1");
    has(&out, "score: FAIL 1/1");
}

// ---------------------------------------------------------------- preload measure

fn plugin(t: &Tmp, name: &str, hook: Option<&str>, desc: &str, manual: &str) -> String {
    plugin_json(t, name, name);
    t.write(&format!("{name}/skills/one/SKILL.md"), &format!("---\nname: one\ndescription: \"{desc}\"\n---\n\n# one\n"));
    if !manual.is_empty() {
        let body = format!("---\nname: two\ndescription: \"{manual}\"\ndisable-model-invocation: true\n---\n");
        t.write(&format!("{name}/skills/two/SKILL.md"), &body);
    }
    if let Some(body) = hook {
        t.write(&format!("{name}/hooks/say.sh"), body);
        let command = "bash \"${CLAUDE_PLUGIN_ROOT}/hooks/say.sh\"";
        let hooks = obj! {"hooks" => obj!{"UserPromptSubmit" => vec![obj!{"hooks" => vec![obj!{"type" => "command", "command" => command}]}]}};
        t.write(&format!("{name}/hooks/hooks.json"), &pyjson::dumps(&hooks, pyjson::Opts::utf8()));
        let probe = obj! {"event" => "UserPromptSubmit", "prompt" => "please write the report", "expect" => "line"};
        let spec = obj! {"plugin" => name, "hook_probes" => vec![probe]};
        t.write(&format!("{name}/tests/smoke/smoke.json"), &pyjson::dumps(&spec, pyjson::Opts::utf8()));
    }
    s(&t.at(name))
}

fn measure(folders: &[&str], more: &[&str]) -> (i32, String) {
    let root = s(&repo());
    let mut args = vec!["preload-measure", "--root", root.as_str()];
    for f in folders {
        args.extend(["--plugin-dir", f]);
    }
    args.extend(more);
    qdev(&args, &[])
}

#[test]
fn descriptions_are_counted_and_manual_ones_apart() {
    let t = Tmp::new();
    let p = plugin(&t, "p1", None, &"x".repeat(50), &"y".repeat(30));
    let json = s(&t.at("out.json"));
    let (code, out) = measure(&[&p], &["--json", &json]);
    assert_eq!(code, 0, "{out}");
    has(&out, "static p1             descriptions    50  manual-only    30 (not added)  rules    0");
    let report = pyjson::loads(&read(Path::new(&json))).expect("json");
    assert_eq!((&report["descriptions"], &report["manual_only"], &report["result"]), (&50.into(), &30.into(), &"OK".into()));
}

#[test]
fn description_budget_exceeded() {
    let t = Tmp::new();
    let mut budget = pyjson::loads(&read(&repo().join("tools").join("budget.json"))).expect("budget");
    budget["always_on_all"]["max_description_chars"] = 70.into();
    let budget = s(&t.write("budget.json", &pyjson::dumps(&budget, pyjson::Opts::utf8())));
    let a = plugin(&t, "p1", None, &"x".repeat(50), "");
    let b = plugin(&t, "p2", None, &"z".repeat(50), "");
    let (code, out) = measure(&[&a, &b], &["--budget", &budget]);
    assert_eq!(code, 1, "{out}");
    has(&out, "ERROR descriptions 100 > 70 characters");
}

#[test]
fn preload_bad_use() {
    let t = Tmp::new();
    assert_eq!(measure(&[], &[]).0, 2);
    assert_eq!(measure(&[], &["--config", "nope"]).0, 2);
    assert_eq!(measure(&[&s(&t.at("missing"))], &[]).0, 2);
}

/// The hook tests need bash (Git Bash on Windows); without it they pass with a note, or fail when
/// AI_SKILLS_REQUIRE_BASH=1.
fn bash() -> bool {
    let found = std::env::var_os("AI_SKILLS_BASH").is_some() || proc::which("bash").is_some();
    assert!(found || std::env::var("AI_SKILLS_REQUIRE_BASH").map_or(true, |v| v != "1"), "bash not found");
    if !found {
        eprintln!("SKIP: bash not found");
    }
    found
}

fn line_of<'a>(out: &'a str, case: &str) -> &'a str {
    out.lines().find(|l| l.contains(&format!(" {case} "))).unwrap_or("")
}

#[test]
fn hook_rules() {
    if !bash() {
        return;
    }
    let (code, out) = measure(&[&s(&repo().join("tools").join("sample-plugin"))], &[]);
    assert_eq!(code, 0, "{out}");
    has(line_of(&out, "neutral"), "SessionStart");
    has(line_of(&out, "neutral"), "/hooks/probe.sh neutral     0 / 200 ok");

    // the sample hook speaks once its folder is in the project
    let t = Tmp::new();
    let project = t.at("project");
    std::fs::create_dir_all(project.join(".probe")).expect("mkdir");
    let (code, out) = measure(&[&s(&repo().join("tools").join("sample-plugin"))], &["--project", &s(&project)]);
    assert_eq!(code, 0, "{out}");
    has(line_of(&out, "neutral"), " 48 / 200 ok");
    has(&read(&project.join(".probe").join("hook-runs.log")), "\tsource=startup\n");
    assert!(read(&project.join(".probe").join("hook-last-session.txt")).starts_with("measure-"));

    let once = "#!/bin/sh\nin=$(cat)\ncase \"$in\" in *report*) ;; *) exit 0;; esac\n\
                sid=$(printf '%s' \"$in\" | tr ',' '\\n' | grep session_id | tr -d '\" {}' | cut -d: -f2)\n\
                f=\"$CLAUDE_PROJECT_DIR/.said-$sid\"\n[ -f \"$f\" ] && exit 0\n: > \"$f\"\necho \"Use the writing skill.\"\n";
    let (code, out) = measure(&[&plugin(&t, "p1", Some(once), "Short.", "")], &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, "probe1");
    has(&out, "repeat1");

    let talks = "#!/bin/sh\ncat >/dev/null\necho \"Always here.\"\n";
    let (code, out) = measure(&[&plugin(&t, "p2", Some(talks), "Short.", "")], &[]);
    assert_eq!(code, 1, "{out}");
    for case in ["neutral", "repeat1"] {
        has(line_of(&out, case), "/ 160 FAIL must print nothing in this case");
    }

    let long = "#!/bin/sh\nin=$(cat)\ncase \"$in\" in *report*) printf \"%0200d\\n\" 0;; esac\n";
    let (code, out) = measure(&[&plugin(&t, "p3", Some(long), "Short.", "")], &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "200 characters > 160");

    let exits = "#!/bin/sh\ncat >/dev/null\nexit 3\n";
    let (code, out) = measure(&[&plugin(&t, "p4", Some(exits), "Short.", "")], &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "exit 3 (a hook must always exit 0)");
}

#[test]
fn probes_without_a_hook_are_named() {
    let t = Tmp::new();
    let p = plugin(&t, "p1", Some("#!/bin/sh\n"), "Short.", "");
    std::fs::remove_file(t.at("p1/hooks/hooks.json")).expect("remove");
    let (code, out) = measure(&[&p], &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, "[SKIP] hooks: p1: 1 probe(s) of smoke.json not run, the plugin has no hook for them");
}

// ---------------------------------------------------------------- smoke run

/// The smoke steps run `git init` and, in PRE, the hooks.
#[cfg(unix)]
fn tools() -> bool {
    let ok = proc::which("git").is_some();
    if !ok {
        eprintln!("SKIP: git not found");
    }
    ok && bash()
}

/// Stand-in for `q setup plugin <name>`, given with --q. 'probe' installs a CLAUDE.md and a state file, needs its
/// `--init-data`, and leaves only a backup behind; a dry run of 'bad' writes into CLAUDE.md.
#[cfg(unix)]
const FAKE_Q: &str = r#"#!/bin/sh
[ "$1 $2" = "setup plugin" ] || { echo "not an installer call: $*"; exit 2; }
name=$3; shift 3
apply=; uninstall=; data=; target=; source=
while [ $# -gt 0 ]; do
  case $1 in
    --target) target=$2; shift ;;
    --source) source=$2; shift ;;
    --apply) apply=1 ;;
    --uninstall) uninstall=1 ;;
    --init-data) data=1 ;;
    *) echo "unknown option $1"; exit 2 ;;
  esac
  shift
done
[ -f "$source/plugins/$name/.claude-plugin/plugin.json" ] || { echo "no plugin $name in $source"; exit 1; }
cd "$target" || exit 1
if [ "$name" = bad ]; then
  if [ -z "$apply$uninstall" ] && [ -f CLAUDE.md ]; then echo "changed by a dry run" >> CLAUDE.md; fi
  exit 0
fi
[ -n "$data" ] || { echo "--init-data did not arrive"; exit 2; }
[ -n "$apply" ] || { echo "dry run"; exit 0; }
mkdir -p .probe/backup
if [ -n "$uninstall" ]; then
  echo old > .probe/backup/state.json
  rm CLAUDE.md .probe/state.json
else
  echo "probe: sample plugin" > CLAUDE.md
  echo "{}" > .probe/state.json
fi
"#;

/// Write an executable script.
#[cfg(unix)]
fn script(t: &Tmp, rel: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = t.write(rel, body);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    s(&path)
}

fn smoke_spec(t: &Tmp, keep: &[&str], more_checks: Vec<Value>) {
    let mut checks = vec![obj! {"id" => "S0-4", "prompt" => "List the skills.", "expect" => "probe:probe-hello"}];
    checks.extend(more_checks);
    let keep: Vec<Value> = keep.iter().map(|k| Value::from(*k)).collect();
    let spec = obj! {"plugin" => "probe", "setup" => obj!{"args" => vec![Value::from("--init-data")]},
                     "keep_after_uninstall" => keep, "hook_probes" => Vec::<Value>::new(), "claude_checks" => checks};
    t.write("repo/plugins/probe/tests/smoke/smoke.json", &pyjson::dumps(&spec, pyjson::Opts::utf8()));
}

/// The sample plugin as plugin 'probe' of set 'probe'.
fn sample_root(keep: &[&str]) -> (Tmp, String) {
    let t = Tmp::new();
    qlib::fs::copy_tree(&repo().join("tools").join("sample-plugin"), &t.at("repo/plugins/probe"), false).expect("copy");
    t.write("repo/tools/budget.json", &read(&repo().join("tools").join("budget.json")));
    smoke_spec(&t, keep, Vec::new());
    configs(&t, &[("probe", &["probe"])]);
    let root = s(&t.at("repo"));
    (t, root)
}

fn smoke(root: &str, more: &[&str]) -> (i32, String) {
    let mut args = vec!["smoke-run", "--root", root, "--config", "probe"];
    args.extend(more);
    qdev(&args, &[])
}

/// The same with the stand-in for `q`.
#[cfg(unix)]
fn smoke_fake(t: &Tmp, root: &str, more: &[&str]) -> (i32, String) {
    let q = script(t, "fake/q", FAKE_Q);
    smoke(root, &[&["--q", q.as_str()], more].concat())
}

/// The sample hook writes .probe/hook-runs.log during the PRE step; it is listed here.
#[cfg(unix)]
const KNOWN_LEFT: [&str; 1] = [".probe/*"];

#[cfg(unix)]
#[test]
fn sample_plugin_passes_every_offline_step() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&KNOWN_LEFT);
    let words = s(&t.write("solo.txt", "# test words\nZQXVNEVERUSED\n"));
    let (code, out) = smoke_fake(&t, &root, &["--solo-terms", &words]);
    assert_eq!(code, 0, "{out}");
    for step in ["S0-1", "S0-2", "S0-3", "S0-5", "S0-6", "PRE", "S0-7"] {
        has(&out, &format!("[ok  ] {step}"));
    }
    has(&out, "S0-3 probe: dry run exit 0, nothing written");
    has(&out, "S0-7 probe: --uninstall --apply exit 0");
    has(&out, "S0-7 project back to empty");
    has(&out, "smoke probe: OK");
}

#[cfg(unix)]
#[test]
fn file_left_after_uninstall_fails() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&["CLAUDE.md"]);
    let (code, out) = smoke_fake(&t, &root, &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "[FAIL] S0-7");
    has(&out, ".probe/hook-runs.log");
    assert!(!out.contains(".probe/backup/"), "{out}");
    has(&out, "[SKIP] S0-5 no solo word list");
}

#[cfg(unix)]
#[test]
fn solo_word_in_an_installed_file_fails_and_is_masked() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&[]);
    let words = s(&t.write("solo.txt", "probe\n"));
    let (code, out) = smoke_fake(&t, &root, &["--solo-terms", &words]);
    assert_eq!(code, 1, "{out}");
    has(&out, "[FAIL] S0-5");
    has(&out, "term#1");
    assert!(!out.contains("CLAUDE.md:1: probe"), "{out}");
}

#[test]
fn print_claude_runs_nothing_and_bad_use() {
    let (t, root) = sample_root(&[]);
    let (code, out) = smoke(&root, &["--print-claude"]);
    assert_eq!(code, 0, "{out}");
    has(&out, "== probe\nprobe S0-4\n  (in the project kept by --keep-installed) claude -p \"List the skills.\" --plugin-dir \"");
    has(&out, "expect: probe:probe-hello");
    assert!(!out.contains("S0-1"));
    let missing = s(&t.at("none.txt"));
    for more in [&["--all"][..], &["--solo-terms", &missing], &["--keep", "--keep-installed"]] {
        assert_eq!(smoke(&root, more).0, 2, "{more:?}");
    }
    let (code, out) = qdev(&["smoke-run", "--root", &root, "--config", "nope"], &[]);
    assert_eq!(code, 2);
    has(&out, "unknown set 'nope'");
    let (code, out) = qdev(&["smoke-run", "--root", &root], &[]);
    assert_eq!(code, 2);
    has(&out, "give --config <name> or --all (sets: probe)");
}

#[cfg(unix)]
#[test]
fn keep_installed_keeps_the_project_with_the_check_files() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&[]);
    let files = obj! {"docs/a.md" => "hello\n", ".probe-settings.json" => "{}\n"};
    let more = obj! {"id" => "PR-1", "prompt" => "Read docs/a.md.", "expect" => "its text", "files" => files};
    smoke_spec(&t, &[], vec![more]);
    let (_, out) = smoke_fake(&t, &root, &["--keep-installed"]);
    let kept: Vec<&str> = out.lines().filter_map(|l| l.split_once("kept (installed): ").map(|x| x.1.trim())).collect();
    assert_eq!(kept.len(), 1, "{out}");
    let project = Path::new(kept[0]);
    has(&out, "[SKIP] S0-7 not run: project kept installed");
    assert!(!out.contains("--uninstall"));
    assert_eq!(read(&project.join("docs").join("a.md")), "hello\n");
    assert!(!project.join(".probe-settings.json").exists());
    assert!(!read(&project.join("CLAUDE.md")).trim().is_empty(), "the project is not installed");
    has(&out, &format!("cd \"{}\" && claude -p \"Read docs/a.md.\"", kept[0]));
    has(&out, "create just before this step, remove after it (changes the other steps): .probe-settings.json = \"{}\\n\"");
    std::fs::remove_dir_all(project).expect("remove");
}

#[cfg(unix)]
#[test]
fn dry_run_that_changes_a_file_fails() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&KNOWN_LEFT);
    plugin_json(&t, "repo/plugins/bad", "bad");
    let spec = obj! {"plugin" => "bad", "setup" => obj!{"args" => Vec::<Value>::new()}};
    t.write("repo/plugins/bad/tests/smoke/smoke.json", &pyjson::dumps(&spec, pyjson::Opts::utf8()));
    configs(&t, &[("probe", &["probe", "bad"])]);
    let (code, out) = smoke_fake(&t, &root, &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, "[FAIL] S0-3 bad: dry run exit 0, WROTE: 0 added, 0 removed, 1 changed");
}

/// The reason of an installer that stops is on the step line, words masked.
#[cfg(unix)]
#[test]
fn installer_that_stops_fails_with_its_reason() {
    if !tools() {
        return;
    }
    let (t, root) = sample_root(&[]);
    let q = script(&t, "fake/q", "#!/bin/sh\necho \"stopped: no WORDX here\"\nexit 2\n");
    let words = s(&t.write("solo.txt", "WORDX\n"));
    let (code, out) = smoke(&root, &["--q", &q, "--solo-terms", &words]);
    assert_eq!(code, 1, "{out}");
    has(&out, "[FAIL] S0-3 probe: dry run exit 2, nothing written: stopped: no term#1 here");
    has(&out, "[FAIL] S0-3 probe: --apply exit 2: stopped: no term#1 here");
    assert!(!out.contains("S0-7"), "nothing was installed\n{out}");
}

/// `--q`, else the `q` next to qdev, else one line and exit 2; a set without `setup` needs no `q`.
#[test]
fn the_program_that_installs_is_found_or_named() {
    let (t, root) = sample_root(&[]);
    let (code, out) = smoke(&root, &["--q", &s(&t.at("nothing"))]);
    assert_eq!(code, 2, "{out}");
    has(&out, "smoke_run: --q: no program ");
    let alone = t.at(&format!("alone/qdev{}", std::env::consts::EXE_SUFFIX));
    {
        let _lock = SPAWN.write().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(t.at("alone")).expect("mkdir");
        std::fs::copy(env!("CARGO_BIN_EXE_qdev"), &alone).expect("copy qdev");
    }
    let run = |root: &str| {
        let mut c = Command::new(&alone);
        no_git(&mut c).args(["evals", "smoke-run", "--config", "probe", "--root", root]).env_remove("AI_SKILLS_SOLO_TERMS");
        let _lock = SPAWN.read().unwrap_or_else(|e| e.into_inner());
        let o = c.output().expect("qdev");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
    };
    let (code, out) = run(&root);
    assert_eq!(code, 2, "{out}");
    has(&out, "next to qdev; build it (cargo build -p q) or give --q <path>");
    assert!(!out.contains("S0-1"), "{out}");
    #[cfg(unix)]
    if tools() {
        script(&t, "alone/q", FAKE_Q);
        let (_, out) = run(&root);
        has(&out, "[ok  ] S0-3 probe: --apply exit 0");
        std::fs::remove_file(t.at("alone/q")).expect("remove");
    }
    t.write("repo/plugins/probe/tests/smoke/smoke.json", "{\"plugin\": \"probe\", \"setup\": null}");
    let (_, out) = run(&root);
    has(&out, "[SKIP] S0-3 probe: no project setup (plugin install only)");
}

/// The real installer on the real plugins, every set, when `q` is built next to qdev (`cargo test --workspace`).
#[test]
fn real_installer_on_this_repository() {
    let q = Path::new(env!("CARGO_BIN_EXE_qdev")).with_file_name(format!("q{}", std::env::consts::EXE_SUFFIX));
    if !q.is_file() {
        eprintln!("SKIP: q is not built (cargo build -p q)");
        return;
    }
    let (code, out) = qdev(&["smoke-run", "--all", "--q", &s(&q), "--root", &s(&repo())], &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, "smoke_run: 7 set(s), 0 failed");
    has(&out, "S0-3 q-kb: --apply exit 0");
    has(&out, "S0-3 q-flow: --apply exit 0");
}

// ---------------------------------------------------------------- blind: definition, plan, leaks, tally

const SKILL_TEXT: &str = "# Sample skill\n\nWrite short, plain sentences. Example: the printer in room two jams \
                          every morning and the service contract ends next month.\n";
const JA_SKILL: &str = "例：会議の議事録を本日中に共有してください。\n";
const JUDGE: &str = "Task:\n{task}\n\n=== A ===\n{answer_a}\n=== B ===\n{answer_b}\n\nWhich answer is better?\n";
const NUMBERS: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

struct Blind {
    t: Tmp,
    config: String,
    out: String,
}

impl Blind {
    fn new() -> Blind {
        let t = Tmp::new();
        t.write("skills/rel-old/sample/SKILL.md", SKILL_TEXT);
        t.write("skills/rel-new/sample/SKILL.md", &format!("{SKILL_TEXT}{JA_SKILL}"));
        t.write("prompts/writer.md", "Use the skill in {skill_dir}.\n\nTask:\n{task}\n");
        t.write("prompts/judge.md", JUDGE);
        for (i, n) in NUMBERS.iter().enumerate() {
            let body = format!("Rewrite note number {n} about a todo app release so a new user can follow it.");
            t.write(&format!("tasks/T{:02}.md", i + 1), &body);
        }
        let (config, out) = (s(&t.at("blind.json")), s(&t.at("run-out")));
        let b = Blind { t, config, out };
        b.save(obj! {});
        b
    }

    fn save(&self, extra: Value) {
        let tasks: Vec<Value> = (1..=10)
            .map(|n| obj! {"id" => format!("T{n:02}"), "file" => format!("tasks/T{n:02}.md"), "trap" => [6, 7, 10].contains(&n)})
            .collect();
        let mut data = obj! {"name" => "sample",
            "versions" => obj!{"base" => "skills/rel-old/sample", "candidate" => "skills/rel-new/sample"},
            "tasks" => tasks, "writer_prompt" => "prompts/writer.md", "judge_prompt" => "prompts/judge.md",
            "blind_terms" => vec![Value::from("v9.8.7")],
            "thresholds" => obj!{"min_wins" => 7, "max_aa_decisive" => 1}};
        for (k, v) in extra.as_object().expect("object") {
            data[k.as_str()] = v.clone();
        }
        self.t.write("blind.json", &pyjson::dumps(&data, pyjson::Opts::utf8()));
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let empty = s(&self.t.at("nothing"));
        let mut all = vec!["blind", args[0], self.config.as_str()];
        all.extend(&args[1..]);
        qdev(&all, &[("PATH", &empty)])
    }
}

#[test]
fn plan_counts_and_warning_of_each_level() {
    let b = Blind::new();
    let (code, out) = b.run(&["plan"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.matches("WARNING tokens").count(), 3);
    has(&out, "level minimal (suggested) - 33 sub-agent(s) of model sonnet (21 writer, 11 judge, 1 leak check)");
    has(&out, "level standard - 93 sub-agent(s) of model sonnet (60 writer, 32 judge, 1 leak check); 10 task(s) x 3 round(s) per version + 2 A-A control pair(s)");
    has(&out, "level full - 94 sub-agent(s) of model opus");
    has(&out, "about 3,794,000 tokens (estimate: 30,000 per writer, 58,000 per judge)");
    has(&out, "plan: nothing was run");
    b.save(obj! {"levels" => obj!{"minimal" => obj!{"model" => "haiku"}}});
    has(&b.run(&["plan", "--level", "minimal"]).1, "of model haiku");
    assert_eq!(b.run(&["plan", "--level", "huge"]).0, 2);
}

#[test]
fn bad_definitions_are_refused() {
    let b = Blind::new();
    let check = |extra: Value, want: &str| {
        b.save(extra);
        let (code, out) = b.run(&["validate"]);
        assert_eq!(code, 2, "{out}");
        has(&out, want);
    };
    check(obj! {"versions" => obj!{"base" => "skills/rel-old/sample"}}, "ERROR versions must have exactly the keys");
    check(obj! {"surprise" => 1}, "blind_eval: keys must be ['judge_prompt', 'tasks', 'versions', 'writer_prompt']");
    check(obj! {"thresholds" => obj!{"wins" => 1}}, "thresholds: unknown key(s) ['wins']");
    check(obj! {"levels" => obj!{"full" => obj!{"runs" => 0}}}, "levels.full: runs must be >= 1 and aa >= 0");
    check(obj! {"aa_tasks" => vec![Value::from("T99")]}, "aa_tasks must list task ids");
    check(obj! {"blind_terms" => vec![Value::from(" ")]}, "blind_terms must be a list of non-empty strings");
    b.t.write("blind.json", "{");
    let (code, out) = b.run(&["validate"]);
    assert_eq!(code, 2);
    has(&out, "blind.json: not a readable JSON file (JSONDecodeError)");
}

#[test]
fn leaks_of_tasks_and_versions() {
    let b = Blind::new();
    let (code, out) = b.run(&["validate"]);
    assert_eq!(code, 0, "{out}");
    has(&out, "validate: OK (10 task(s), 0 blinding error(s), 0 task(s) with a leak)");
    b.t.write("tasks/T03.md", "Tell the office that the printer in room two jams every morning.");
    b.t.write("tasks/T04.md", "次の依頼文を直してください：会議の議事録を本日中に共有");
    b.t.write("skills/rel-new/sample/examples.md", "Ticket QA-17 for SampleApp build 2041 in ROOMX.\n");
    b.t.write("tasks/T05.md", "Summarise: SampleApp build 2041 failed QA-17; see ROOMX logs.");
    b.t.write("tasks/T02.md", "Compare this with the rel-new notes for v9.8.7.");
    b.t.write("prompts/judge.md", &format!("{JUDGE}One answer is from v9.8.7.\n"));
    let (code, out) = b.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    has(&out, "LEAK task T03: base SKILL.md");
    has(&out, "LEAK task T04: candidate SKILL.md");
    has(&out, "character Japanese runs");
    has(&out, "LEAK task T05: candidate examples.md");
    has(&out, "shared numbers / codes / names");
    has(&out, "BLINDING task T02 names a version (blind term #");
    has(&out, "BLINDING judge_prompt names a version");
    has(&out, "validate: FAIL");
}

#[test]
fn run_without_level_or_yes_stops() {
    let b = Blind::new();
    let (code, out) = b.run(&["run", "--out", &b.out, "--yes"]);
    assert_eq!(code, 2, "{out}");
    has(&out, "no level chosen: add --level minimal|standard|full");
    let (code, out) = b.run(&["run", "--level", "minimal", "--out", &b.out]);
    assert_eq!(code, 2, "{out}");
    has(&out, "add --yes after reading the warning");
    assert!(!Path::new(&b.out).exists());
    let inner = s(&b.t.at("skills/rel-new/sample/out"));
    let (code, out) = b.run(&["run", "--level", "minimal", "--yes", "--out", &inner]);
    assert_eq!(code, 2);
    has(&out, "--out must be outside both version folders");
    let (code, out) = b.run(&["run", "--level", "minimal", "--yes", "--out", &b.out]);
    assert_eq!(code, 2);
    has(&out, "claude not found on PATH");
}

/// A results folder written by hand: the pairs of `level`, and a verdict per pair from `winner`.
fn tally(level: &str, winner: impl Fn(&str, i64) -> &'static str, change: impl Fn(&mut Vec<(String, Option<Value>)>)) -> (i32, String) {
    let b = Blind::new();
    let runs = if level == "minimal" { 1 } else { 3 };
    let mut pairs = Vec::new();
    let mut verdicts = Vec::new();
    for n in 1..=10i64 {
        for k in 1..=runs {
            let task = format!("T{n:02}");
            let cand_a = (n + k) % 2 == 0;
            let side = |c: bool| vec![Value::from(if c { "candidate" } else { "base" }), task.clone().into(), k.to_string().into()];
            let name = format!("P{n:02}-{k}");
            pairs.push(obj! {"pair" => name.clone(), "task" => task.clone(), "round" => k, "kind" => "ab",
                             "A" => side(cand_a), "B" => side(!cand_a)});
            let want = winner(&task, k);
            let letter = match want {
                "tie" => "tie",
                w if (w == "candidate") == cand_a => "A",
                _ => "B",
            };
            verdicts.push((name, Some(obj! {"winner" => letter, "correct" => obj!{}})));
        }
    }
    for n in 1..=2 {
        let name = format!("AA{n:02}");
        let key = vec![Value::from("candidate"), "T01".into(), "1".into()];
        pairs.push(obj! {"pair" => name.clone(), "task" => "T01", "round" => 0, "kind" => "aa", "A" => key.clone(), "B" => key});
        verdicts.push((name, Some(obj! {"winner" => "tie"})));
    }
    change(&mut verdicts);
    let key = obj! {"level" => level, "pairs" => pairs};
    b.t.write("run-out/key.json", &pyjson::dumps(&key, pyjson::Opts::utf8()));
    for (name, v) in verdicts {
        if let Some(v) = v {
            b.t.write(&format!("run-out/verdicts/{name}.json"), &pyjson::dumps(&v, pyjson::Opts::utf8()));
        }
    }
    b.run(&["tally", "--level", level, "--out", &b.out])
}

#[test]
fn tally_rules() {
    let (code, out) = tally("standard", |_, k| if k < 3 { "candidate" } else { "base" }, |_| {});
    assert_eq!(code, 0, "{out}");
    has(&out, "T01               2-1-0 (candidate-base-tie) -> candidate");
    has(&out, "T06          trap 2-1-0");

    let (code, out) = tally("standard", |_, k| if k == 1 { "candidate" } else { "tie" }, |_| {});
    assert_eq!(code, 1);
    has(&out, "FAIL candidate wins 0 task(s), minimum 7");

    let (code, out) = tally("standard", |t, _| if t == "T06" { "base" } else { "candidate" }, |_| {});
    assert_eq!(code, 1);
    has(&out, "FAIL trap task T06 lost");

    // P01-1: candidate is A
    let (code, out) = tally("standard", |_, _| "candidate", |v| {
        v[0].1 = Some(obj! {"winner" => "A", "correct" => obj!{"A" => false}});
    });
    assert_eq!(code, 1);
    has(&out, "candidate answer judged not correct in P01-1");

    let (code, out) = tally("standard", |_, _| "candidate", |v| {
        let n = v.len();
        for x in &mut v[n - 2..] {
            x.1 = Some(obj! {"winner" => "A"});
        }
    });
    assert_eq!(code, 1);
    has(&out, "A-A control: 2 decisive, maximum 1 (the judge is not stable)");

    let (code, out) = tally("standard", |_, _| "candidate", |v| v[0].1 = None);
    assert_eq!(code, 1);
    has(&out, "1 pair(s) without a valid verdict: P01-1");

    let (code, out) = tally("minimal", |_, _| "candidate", |_| {});
    assert_eq!(code, 0, "{out}");
    has(&out, "blind: PASS level minimal, candidate 10 win(s) / 0 loss(es) / 10 task(s); indicative only");
}

// ---------------------------------------------------------------- with a fake claude

#[cfg(unix)]
mod fake {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    /// A folder that holds only `claude`, a shell script with `body`; `$D` is that folder.
    fn claude(t: &Tmp, body: &str) -> String {
        let script = format!("#!/bin/sh\nPATH=/usr/bin:/bin\nD=$(dirname \"$0\")\necho x >> \"$D/calls\"\n{body}");
        let path = t.write("fake/claude", &script);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        s(&t.at("fake"))
    }

    fn calls(t: &Tmp) -> usize {
        read(&t.at("fake/calls")).lines().count()
    }

    const VALID: &str = "printf '%s\\n' '{\"type\":\"system\",\"subtype\":\"init\"}' \
                         '{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false}'\n";

    struct Run {
        t: Tmp,
        root: String,
        out: String,
    }

    impl Run {
        fn new() -> Run {
            let (t, root) = demo_root();
            configs(&t, &[("all", &["demo"]), ("other", &["demo"])]);
            let out = s(&t.at("results.jsonl"));
            Run { t, root, out }
        }

        /// `trigger run --yes` over the 8 English cases of 'show', one run each.
        fn go(&self, body: &str, more: &[&str]) -> (i32, String) {
            let path = claude(&self.t, body);
            let _ = std::fs::remove_file(self.t.at("fake/calls"));
            let mut args = vec![
                "trigger", "run", "--yes", "--root", &self.root, "--skill", "show", "--lang", "en", "--runs", "1",
                "--out", &self.out,
            ];
            args.extend(more);
            let settings = s(&self.t.at("settings"));
            let temp = s(&self.t.0); // a killed run leaves its work folder here, not in the system temp folder
            qdev(&args, &[("PATH", &path), ("CLAUDE_CONFIG_DIR", &settings), ("TMPDIR", &temp)])
        }

        fn score(&self) -> (i32, String) {
            qdev(&["trigger", "score", &self.out], &[])
        }

        fn stopped_after(&self, n: usize) {
            // the call after the n-th one kills qdev, as an interrupted run
            let body = format!("[ $(wc -l < \"$D/calls\") -gt {n} ] && {{ kill -9 $PPID; exit 1; }}\n{VALID}");
            let (code, out) = self.go(&body, &[]);
            assert_eq!(code, -1, "{out}");
        }
    }

    #[test]
    fn trigger_argument_list_and_verdict() {
        let r = Run::new();
        let hit = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\
                   \"input\":{\"skill\":\"demo:show\"}}]}}";
        let body = format!("printf '%s\\n' \"$@\" > \"$D/argv\"\npwd > \"$D/cwd\"\nprintf '%s\\n' '{hit}'\n{VALID}");
        let (code, out) = r.go(&body, &[]);
        assert_eq!(code, 1, "{out}"); // the 3 should-not cases are triggered too
        has(&out, "[1/8] show-en-t01 x");
        has(&out, "score: FAIL 5/8 case(s)");
        let argv = read(&r.t.at("fake/argv"));
        let want = ["-p", "Unrelated question number 43 about the weather", "--output-format", "stream-json", "--verbose",
                    "--max-turns", "1", "--plugin-dir", &s(&r.t.at("repo/plugins/demo"))];
        assert_eq!(argv.lines().collect::<Vec<_>>(), want);
        assert!(!read(&r.t.at("fake/cwd")).starts_with(&r.root));
        let first = read(Path::new(&r.out));
        has(&first, "{\"tool\": \"trigger_eval\", \"version\": \"1.1.0\", \"config\": \"all\", \"runs\": 1, \"at\": \"");
        has(&first, "{\"plugin\": \"demo\", \"skill\": \"show\", \"id\": \"show-en-t01\", \"lang\": \"en\", \"should_trigger\": true, \
                     \"runs\": [{\"exit\": 0, \"skills\": [\"demo:show\"], \"valid\": true, \"triggered\": true}]}");
    }

    #[test]
    fn invalid_runs_are_counted_apart_and_fail_the_score() {
        let r = Run::new();
        let (code, out) = r.go("exit 1\n", &[]);
        assert_eq!(code, 1, "{out}");
        has(&out, "invalid runs: 8");
        has(&out, "score: FAIL 0/8");
        has(&read(Path::new(&r.out)), "\"exit\": 1, \"skills\": [], \"valid\": false, \"triggered\": false, \"error\": \"no result event\"");
        has(&r.score().1, "invalid runs: 8");
    }

    #[test]
    fn a_time_limit_holds_even_when_a_grandchild_keeps_the_pipe() {
        let r = Run::new();
        let start = Instant::now();
        let (code, out) = r.go("sleep 20\necho late\n", &["--timeout", "1", "--skill", "show", "--runs", "1"]);
        assert_eq!(code, 1, "{out}");
        assert!(start.elapsed().as_secs() < 18, "{:?}", start.elapsed());
        has(&out, "invalid runs: 8");
        has(&read(Path::new(&r.out)), "{\"exit\": null, \"skills\": [], \"triggered\": false, \"valid\": false, \"error\": \"timeout\"}");
    }

    #[test]
    fn results_are_saved_per_case_and_resume_runs_only_the_rest() {
        let r = Run::new();
        r.stopped_after(3);
        let lines: Vec<String> = read(Path::new(&r.out)).lines().map(str::to_owned).collect();
        assert_eq!(lines.len(), 4); // header + the 3 cases paid before the stop
        let (code, out) = r.go(VALID, &[]);
        assert_eq!((code, calls(&r.t)), (2, 0), "{out}"); // never overwritten
        has(&out, "add --resume to continue it");
        let (code, out) = r.go(VALID, &["--resume", "--config", "other"]);
        assert_eq!((code, calls(&r.t)), (2, 0), "{out}");
        has(&out, "was run with --config all, not other");
        let (_, out) = r.go(VALID, &["--resume"]);
        assert_eq!(calls(&r.t), 5, "{out}");
        has(&out, "resume: 3 case(s) already complete, 5 to run");
        has(&out, "score: FAIL 3/8 case(s)"); // no skill called: only the 3 should-not cases pass
    }

    #[test]
    fn a_cut_last_line_is_skipped_and_its_case_runs_again() {
        let r = Run::new();
        r.stopped_after(3);
        let body = read(Path::new(&r.out));
        write(Path::new(&r.out), &body[..body.len() - 25]);
        let (code, out) = r.score();
        assert_ne!(code, 2, "{out}");
        has(&out, "1 unreadable line(s) in results.jsonl skipped");
        let (_, out) = r.go(VALID, &["--resume"]);
        assert_eq!(calls(&r.t), 6, "{out}");
        has(&out, "resume: 2 case(s) already complete, 6 to run");
        has(&r.score().1, "score: FAIL 3/8 case(s)");
    }

    /// Stands in for a sub-agent: reads prompt.md and writes the result file.
    fn agent(leak: bool, answer_extra: &str) -> String {
        format!(
            "printf '%s\\n' \"$@\" > \"$D/argv\"\n\
             if grep -q 'file leak.json' prompt.md; then\n  echo '{{\"leak\": {leak}, \"items\": []}}' > leak.json\n\
             elif grep -q 'file answer.md' prompt.md; then\n\
             \x20 if grep -q rel-new prompt.md; then echo 'GOOD short answer.{answer_extra}' > answer.md\n\
             \x20 else echo 'Plain answer.' > answer.md; fi\n\
             else\n  cat prompt.md >> \"$D/judged\"\n\
             \x20 a=$(awk '/^=== B ===/{{f=0}} f && /GOOD/{{g=1}} /^=== A ===/{{f=1}} END{{print g+0}}' prompt.md)\n\
             \x20 b=$(awk 'f && /GOOD/{{g=1}} /^=== B ===/{{f=1}} END{{print g+0}}' prompt.md)\n\
             \x20 w=tie; [ $a -gt $b ] && w=A; [ $b -gt $a ] && w=B\n\
             \x20 echo \"{{\\\"winner\\\": \\\"$w\\\", \\\"correct\\\": {{\\\"A\\\": true, \\\"B\\\": true}}}}\" > verdict.json\nfi\n"
        )
    }

    fn blind(b: &Blind, body: &str) -> (i32, String) {
        let path = claude(&b.t, body);
        let _ = std::fs::remove_file(b.t.at("fake/calls"));
        qdev(&["blind", "run", &b.config, "--level", "minimal", "--yes", "--out", &b.out], &[("PATH", &path)])
    }

    #[test]
    fn leaks_stop_a_run() {
        let b = Blind::new();
        let (code, out) = blind(&b, &agent(true, ""));
        assert_eq!((code, calls(&b.t)), (1, 1), "{out}"); // the leak check only
        has(&out, "leak check layer 2: the sub-agent found a leak");

        let b = Blind::new();
        let (code, out) = blind(&b, &agent(false, " (rel-new)"));
        assert_eq!(code, 1, "{out}");
        has(&out, "ANSWER-LEAK answers/candidate/T01-1.md names a version");
        assert!(!Path::new(&b.out).join("verdicts").exists());

        let b = Blind::new();
        b.t.write("tasks/T03.md", "Tell the office that the printer in room two jams every morning.");
        let (code, out) = blind(&b, &agent(false, ""));
        assert_eq!((code, calls(&b.t)), (1, 0), "{out}");
        has(&out, "LEAK task T03");

        let b = Blind::new();
        let (code, out) = blind(&b, "exit 1\n");
        assert_eq!((code, calls(&b.t)), (1, 1), "{out}");
        has(&out, "leak check layer 2: no valid result");
    }

    #[test]
    fn full_run_argument_list_resume_and_tally() {
        let b = Blind::new();
        let (code, out) = blind(&b, &agent(false, ""));
        assert_eq!(code, 0, "{out}");
        has(&out, "[writer 1/21] candidate-T01-1 ok");
        has(&out, "blind: PASS level minimal, candidate 10 win(s)");
        assert_eq!(calls(&b.t), 33);
        // the last call is a judge: no folder is added
        let argv = read(&b.t.at("fake/argv"));
        let want = ["-p", "Read prompt.md in the current folder and follow it.", "--model", "sonnet", "--permission-mode",
                    "acceptEdits", "--allowedTools", "Read,Write,Glob,Grep", "--output-format", "text"];
        assert_eq!(argv.lines().collect::<Vec<_>>(), want);
        let judged = read(&b.t.at("fake/judged"));
        for word in ["rel-old", "rel-new", "base", "candidate", "key.json", &b.out] {
            assert!(!judged.contains(word), "{word}");
        }
        has(&judged, "Write only this JSON to the file verdict.json");
        let key = pyjson::loads(&read(&Path::new(&b.out).join("key.json"))).expect("key");
        assert_eq!(key["level"], "minimal");
        let pairs = key["pairs"].as_array().expect("pairs");
        assert_eq!(pairs.len(), 11);
        for (i, p) in pairs.iter().take(10).enumerate() {
            let cand_a = (i + 2) % 2 == 0;
            assert_eq!(p["A"][0] == "candidate", cand_a, "{p}");
            assert_ne!(p["A"][0], p["B"][0]);
        }
        assert_eq!((&pairs[10]["pair"], &pairs[10]["A"][2], &pairs[10]["B"][2]), (&"AA01".into(), &"1".into(), &"aa".into()));
        let (code, out) = blind(&b, &agent(false, ""));
        assert_eq!((code, calls(&b.t)), (0, 0), "{out}"); // nothing paid twice
        let (code, out) = b.run(&["tally", "--level", "minimal", "--out", &b.out]);
        assert_eq!(code, 0, "{out}");
        let (code, out) = b.run(&["tally", "--level", "full", "--out", &b.out]);
        assert_eq!(code, 2);
        has(&out, "--out was run at level minimal, not full");
    }
}
