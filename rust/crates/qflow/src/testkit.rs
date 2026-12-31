//! Shared helpers of the q-flow tests (tests/cardtest.py). Only in test builds.
//!
//! Every test works on a FAKE project in a temporary folder (the project folder name holds a space and Japanese /
//! Vietnamese letters) with `.workflow/workflow.config.json`, a copy of the shipped example. `tree` sets mode team +
//! task-folder zones (the full role flow) and the team keys; `solo_tree` keeps the example as shipped (mode solo,
//! in-place zones). Fake secrets are put together at run time, so that no source file matches the secret scan.

use crate::core::{DOT, join};
use qlib::pyjson::{self, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub const EXAMPLE: &str = include_str!("../../qsetup/src/data/workflow.config.example.json");
pub const TEAM: &str = include_str!("../../qsetup/src/data/workflow.config.team.json");
pub const CFG: &str = ".workflow/workflow.config.json";

/// `out::capture` and the current folder belong to the whole process: one command at a time.
static ONE: Mutex<()> = Mutex::new(());

pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A temporary folder, removed at the end of the test.
pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new(tag: &str) -> Temp {
        Temp(qlib::fs::temp_dir(&format!("qflow-{tag}-")).unwrap())
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fake project; `w` is its root.
pub struct Tree {
    pub w: PathBuf,
    pub top: Temp,
}

impl Tree {
    pub fn p(&self, rel: &str) -> PathBuf {
        join(&self.w, rel)
    }
    pub fn write(&self, rel: &str, t: &str) {
        wf(&self.p(rel), t);
    }
    pub fn read(&self, rel: &str) -> String {
        rf(&self.p(rel))
    }
    pub fn json(&self, rel: &str) -> Value {
        json(&self.read(rel))
    }
    /// Edits the fake project's config in place.
    pub fn set_cfg(&self, change: impl FnOnce(&mut Value)) {
        let mut c = self.json(CFG);
        change(&mut c);
        self.write(CFG, &pyjson::dumps(&c, pyjson::Opts::default()));
    }
    /// One `q flow` command with `--root` of this project.
    pub fn run(&self, args: &[&str]) -> Ran {
        let mut a = args.to_vec();
        let root = self.w.to_string_lossy().into_owned();
        a.extend(["--root", &root]);
        run_in(&a, None)
    }
    /// `q flow <words of line> <more>`: `line` holds only words without a blank.
    pub fn cmd(&self, line: &str, more: &[&str]) -> Ran {
        self.run(&line.split(' ').chain(more.iter().copied()).collect::<Vec<_>>())
    }
    pub fn project(&self) -> crate::core::Project {
        crate::core::Project::new(&self.w).unwrap()
    }
    pub fn exists(&self, rel: &str) -> bool {
        crate::core::lexists(&self.p(rel))
    }
    pub fn remove(&self, rel: &str) {
        std::fs::remove_file(self.p(rel)).unwrap();
    }
    /// A card folder made by hand: CARD.md, log.md, handoff/ and a folder for each zone.
    pub fn card(&self, name: &str, c: NewCard) {
        let decisions = c.decisions.iter().map(|d| format!("- {d}")).collect::<Vec<_>>().join("\n");
        let folder = format!("docs/cards/{name}");
        self.write(
            &format!("{folder}/CARD.md"),
            &format!(
                "---\ncard: {name}\ntitle: fake card\ntask: T-20260109-99\nzones: [{}]   # comment, with: [brackets]\n\
                 state: {}\nrisk_class: low\nprotected_paths: [{}]\n---\n\n# fake card\n\n## Decisions\n{decisions}\n\n\
                 ## Takeover\n- x\n\n## State log\n- 09/11 09:00 DRAFT - LEAD\n\n## NEXT\n- x\n",
                c.zones.join(", "),
                c.state,
                c.protected.join(", "),
            ),
        );
        self.write(
            &format!("{folder}/log.md"),
            &format!(
                "# log - {name}\n\n- 09/11 09:00 LEAD {DOT} done: card {DOT} doing: - {DOT} next: - {DOT} check: -\n"
            ),
        );
        std::fs::create_dir_all(self.p(&format!("{folder}/handoff"))).unwrap();
        self.write(&format!("{folder}/{REPORT}"), "| AC-1 | Met | src/a.py:1 |\n\nNo findings.\nPASS\n");
        for z in c.zones {
            let _ = std::fs::create_dir_all(self.p(z)); // a wrong test zone gets no folder
        }
    }
    /// `baseline.manifest` made by hand, with the tests and release rules of the config now.
    pub fn baseline(&self, card: &str, lines: &str) {
        self.write(&format!("docs/cards/{card}/baseline.manifest"), lines);
        self.rules(card);
    }
    /// As if the baseline was written with the config of now.
    pub fn rules(&self, card: &str) {
        let p = self.project();
        crate::baseline::write_rules(&p, &crate::cards::get_card(&p, card).unwrap(), &[]).unwrap();
    }
    /// A ticket made by hand, as LEAD writes it.
    #[allow(clippy::too_many_arguments)] // the columns of a ticket, as one line in a test
    pub fn ticket(&self, card: &str, n: u32, from: &str, to: &str, phase: &str, state: &str, t: Hand) {
        let at = ago(5);
        let mut steps: Vec<(String, String, String, String, String)> = Vec::new();
        let mut add = |at: &str, by: &str, state: &str, note: &str, agent: &str| {
            steps.push((at.into(), by.into(), state.into(), note.into(), agent.into()));
        };
        if t.steps.is_empty() {
            add(&at, from, "SENT", "sent", "");
            let done = state == "DONE";
            if done {
                add(&at, to, "ACCEPTED", "ok", "");
            }
            if state != "SENT" {
                let note = if done && to == "REVIEW" { format!("{} reviewed", t.verdict) } else { "x".into() };
                add(&at, to, state, &note, if done { t.agent } else { "" });
            }
        }
        for [at, by, state, note] in t.steps {
            add(at, by, state, note, "");
        }
        let history: Vec<Value> = steps
            .iter()
            .map(|(at, by, state, note, agent)| {
                let mut e = qlib::obj! {"at" => at.as_str(), "by" => by.as_str(), "state" => state.as_str(), "note" => note.as_str()};
                if !agent.is_empty() {
                    e["agent"] = agent.as_str().into();
                }
                e
            })
            .collect();
        let mut history = history;
        // the report that `card` wrote, as `ticket done --report` records it
        if to == "REVIEW" && state == "DONE" && !t.no_report {
            let rel = format!("docs/cards/{card}/{REPORT}");
            let sha = crate::core::sha256_file(&self.p(&rel)).unwrap_or_default();
            for e in history.iter_mut().filter(|e| e["state"] == "DONE" && !sha.is_empty()) {
                e["report"] = rel.as_str().into();
                e["report_sha256"] = sha.as_str().into();
            }
        }
        let data = qlib::obj! {
            "card" => card, "n" => n, "from" => from, "to" => to, "phase" => phase, "manifest_digest" => t.digest,
            "state" => state, "agent" => "test", "history" => history,
        };
        self.write(&handoff(card, n), &pyjson::dumps(&data, pyjson::Opts::default()));
    }
    /// The digest that `q flow manifest <card>` prints.
    #[track_caller]
    pub fn digest(&self, card: &str) -> String {
        let r = self.run(&["manifest", card]);
        let at = r.out.find("digest: ").unwrap_or_else(|| panic!("no digest: {}", r.out)) + "digest: ".len();
        r.out[at..at + 64].to_owned()
    }
    /// A receipt made by hand: one PASS entry for each test file under `2026-11/`: test_*.py on host python,
    /// *.Tests.ps1 on each host of `ps`. The receipt holds the release rules of the config now.
    pub fn receipt(&self, card: &str, digest: &str, result: &str, ps: &[&str], python: bool) {
        self.write(
            &receipt(card),
            &pyjson::dumps(&self.receipt_value(digest, result, ps, python), pyjson::Opts::default()),
        );
    }
    pub fn receipt_value(&self, digest: &str, result: &str, ps: &[&str], python: bool) -> Value {
        let mut tests: Vec<Value> = Vec::new();
        for file in files_under(&self.p("2026-11")) {
            let rel = format!("2026-11/{file}");
            let hosts: &[&str] = match crate::gate::test_kind(&rel) {
                "python" if python => &["python"],
                "ps" => ps,
                _ => &[],
            };
            for h in hosts {
                tests.push(qlib::obj! {"file" => rel.as_str(), "host" => *h, "version" => "x", "exit" => 0, "result" => "PASS"});
            }
        }
        let policy = crate::gate::policy_hash(&self.project()).unwrap();
        qlib::obj! {
            "manifest_digest" => digest, "tests" => tests, "policy_sha256" => policy, "result" => result,
            "at" => "2026-11-09T10:00",
        }
    }
    /// Every file with its SHA-256: two equal answers = nothing was written.
    pub fn hash(&self) -> Vec<(String, String)> {
        let sum = |f: &String| crate::core::sha256_file(&self.p(f)).unwrap();
        files_under(&self.w).into_iter().map(|f| (f.clone(), sum(&f))).collect()
    }
}

/// `docs/cards/<card>/handoff/H-<n>.json`.
pub fn handoff(card: &str, n: u32) -> String {
    format!("docs/cards/{card}/handoff/H-{n:02}.json")
}

pub fn receipt(card: &str) -> String {
    format!("docs/cards/{card}/receipts/gate.json")
}

/// The time `min` minutes ago as tickets write it.
pub fn ago(min: i64) -> String {
    let at = qlib::time::from_timestamp(crate::core::now().timestamp() - (min * 60) as f64);
    crate::core::now_text(&at)
}

/// The files under `dir`, relative, `/`, sorted.
pub fn files_under(dir: &Path) -> Vec<String> {
    crate::core::path_list_under(dir, &[]).unwrap().into_iter().map(|e| e.rel).collect()
}

/// The front matter and decisions of `Tree::card`.
#[derive(Clone, Copy)]
pub struct NewCard<'a> {
    pub zones: &'a [&'a str],
    pub protected: &'a [&'a str],
    pub decisions: &'a [&'a str],
    pub state: &'a str,
}

impl Default for NewCard<'_> {
    fn default() -> Self {
        NewCard { zones: &[Z1], protected: &[], decisions: &[], state: "BUILDING" }
    }
}

/// The rest of a hand-made ticket; `steps`: at, by, state, note (empty = a usual history for the state).
#[derive(Clone, Copy)]
pub struct Hand<'a> {
    pub digest: &'a str,
    pub steps: &'a [[&'a str; 4]],
    pub verdict: &'a str,
    pub agent: &'a str,
    pub no_report: bool,
}

impl Default for Hand<'_> {
    fn default() -> Self {
        Hand { digest: "", steps: &[], verdict: "PASS", agent: "", no_report: false }
    }
}

/// The review report of a card, for `ticket done … --report`.
pub const REPORT: &str = "receipts/review-01.md";
pub const C: &str = "001-fake";
pub const Z1: &str = "2026-11/09_01-fake-task/out/tools/fake";
pub const Z2: &str = "2026-11/09_01-fake-task/out/scripts/process";
pub const APPROVE: &str = "owner 09/11 09:40: \"ok, build and install it\" -> approves scripts/process/";
pub const TEST_OK: &str = "import sys\n\nif __name__ == \"__main__\":\n    sys.exit(0)\n";

/// What `release_tree` changes against a card that may be released.
pub struct Ready<'a> {
    pub protected: &'a [&'a str],
    pub decisions: &'a [&'a str],
    pub gate: bool,
    pub verdict: &'a str,
}

impl Default for Ready<'_> {
    fn default() -> Self {
        Ready { protected: &["scripts/process/"], decisions: &[APPROVE], gate: true, verdict: "PASS" }
    }
}

/// A team card ready for release, with its digest: zones tools/fake + scripts/process, empty baseline, H-01 DONE,
/// H-02 REVIEW DONE `verdict`, gate PASS.
pub fn release_tree(tag: &str, r: Ready) -> (Tree, String) {
    let t = tree(tag);
    t.card(C, NewCard { zones: &[Z1, Z2], protected: r.protected, decisions: r.decisions, ..NewCard::default() });
    t.baseline(C, "");
    t.write(&format!("{Z1}/tool.py"), "print(1)\n");
    t.write(&format!("{Z2}/a.py"), "print(2)\n");
    t.write(&format!("{Z2}/tests/test_ok.py"), TEST_OK);
    let digest = t.digest(C);
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "DONE", Hand::default());
    t.ticket(
        C,
        2,
        "BUILD",
        "REVIEW",
        "REVIEW",
        "DONE",
        Hand { digest: &digest, verdict: r.verdict, ..Hand::default() },
    );
    if r.gate {
        t.receipt(C, &digest, "PASS", &["ps7"], true);
    }
    (t, digest)
}

/// Exit code and stdout + stderr of one command.
#[derive(Debug)]
pub struct Ran {
    pub exit: i32,
    pub out: String,
}

impl Ran {
    #[track_caller]
    pub fn ok(&self) -> &Ran {
        assert_eq!(self.exit, 0, "{}", self.out);
        self
    }
    #[track_caller]
    pub fn has(&self, part: &str) -> &Ran {
        assert!(self.out.contains(part), "{part:?} is not in: {}", self.out);
        self
    }
    #[track_caller]
    pub fn lacks(&self, part: &str) -> &Ran {
        assert!(!self.out.contains(part), "{part:?} is in: {}", self.out);
        self
    }
    #[track_caller]
    pub fn matches(&self, pattern: &str) -> &Ran {
        assert!(qlib::re::Re::new(pattern, 0).unwrap().is_match(&self.out), "{pattern:?} does not match: {}", self.out);
        self
    }
    /// Exit 1 and a REFUSED line that matches `pattern`.
    #[track_caller]
    pub fn refused(&self, pattern: &str) -> &Ran {
        assert_eq!(self.exit, 1, "{}", self.out);
        self.has("REFUSED").matches(pattern)
    }
    /// The lines `  - …` (reasons of a release).
    pub fn reasons(&self) -> Vec<String> {
        self.out.lines().filter(|l| l.starts_with("  - ")).map(|l| l.trim().to_owned()).collect()
    }
}

/// `q flow <args>` in this process, from the folder `cwd` when given.
pub fn run_in(args: &[&str], cwd: Option<&Path>) -> Ran {
    let _one = one_at_a_time();
    let argv: Vec<String> = std::iter::once("flow").chain(args.iter().copied()).map(str::to_owned).collect();
    let old = std::env::current_dir().unwrap();
    if let Some(d) = cwd {
        std::env::set_current_dir(d).unwrap();
    }
    let (o, e, exit) = qlib::out::capture(|| crate::dispatch(&argv));
    std::env::set_current_dir(old).unwrap();
    Ran { exit, out: o + &e }
}

pub fn wf(path: &Path, t: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, t).unwrap();
}

pub fn rf(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

pub fn json(t: &str) -> Value {
    pyjson::loads(t).unwrap()
}

/// The example as shipped: mode solo, in-place zones, no team keys.
pub fn solo_tree(tag: &str) -> Tree {
    let top = Temp::new(tag);
    let w = top.0.join("Proj Work \u{30c6}\u{1ea1}");
    for d in ["kb", "docs/cards", "docs/process", "lead", ".workflow"] {
        std::fs::create_dir_all(join(&w, d)).unwrap();
    }
    wf(&join(&w, CFG), EXAMPLE);
    Tree { w, top }
}

/// Mode team + task-folder zones, with the paths and lists of the full role flow.
pub fn tree(tag: &str) -> Tree {
    let t = solo_tree(tag);
    t.set_cfg(|c| {
        if c.get("team").is_none() {
            c["team"] = json(TEAM)["team"].clone();
        }
        c["mode"] = "team".into();
        c["zones"]["mode"] = "task-folder".into();
        c["paths"]["scripts"] = "scripts/process".into();
        c["paths"]["process_log"] = "process-log".into();
        c["paths"]["trash"] = "_trash".into();
        c["protected_paths"] = json(
            r#"["AGENTS.md", "CLAUDE.md", ".claude/", "scripts/process/", ".github/workflows/", "hooks/", "migrations/"]"#,
        );
    });
    t
}

// gate tests
// `*.py` / `*.ps1` tests of a fake project run on a fake host: this test binary, started again with only
// `fake_program` and the script as its last word. No Python or PowerShell is needed.

const FAKE_ARGS: [&str; 3] = ["--exact", "testkit::fake_program", "--nocapture"];

/// The interpreter behind `fake_host` and `fake_command`. It does what a line of the script asks for: `print("x")`,
/// `sleep(n)`, a write to `out.txt` beside the script, `exit(n)` / `exit n`. In a normal test run it does nothing.
#[test]
fn fake_program() {
    let script = PathBuf::from(std::env::args().next_back().unwrap());
    if !script.extension().is_some_and(|x| x == "py" || x == "ps1") {
        return;
    }
    let Ok(t) = std::fs::read_to_string(&script) else { std::process::exit(2) };
    let first = |pattern: &str, line: &str| {
        qlib::re::Re::new(pattern, 0).unwrap().search(line).map(|m| m.group_str(1).to_owned())
    };
    for line in t.lines() {
        if let Some(x) = first(r#"print\("(.*?)"\)"#, line) {
            println!("{x}");
        }
        if let Some(n) = first(r"sleep\((\d+)\)", line) {
            std::thread::sleep(std::time::Duration::from_secs(n.parse().unwrap()));
        }
        if line.contains("out.txt") {
            std::fs::write(script.with_file_name("out.txt"), "x").unwrap();
        }
        if let Some(n) = first(r"\bexit[ (](\d+)", line) {
            std::process::exit(n.parse().unwrap());
        }
    }
    std::process::exit(0);
}

/// Every host is installed.
pub fn fake_host(name: &str) -> Option<crate::gate::Host> {
    let version = if name == "python" { "3.12.0" } else { "7.4.0" };
    Some(crate::gate::Host { exe: std::env::current_exe().unwrap(), args: FAKE_ARGS.to_vec(), version: version.into() })
}

/// A gate.tests command line for both shells that runs `script` (relative to the cwd of the command).
pub fn fake_command(script: &str) -> String {
    format!("\"{}\" {} {script}", std::env::current_exe().unwrap().display(), FAKE_ARGS.join(" "))
}

impl Tree {
    /// `q flow gate 001-fake --as <as_>` on the fake hosts.
    pub fn gate(&self, as_: &str) -> Ran {
        self.gate_on(as_, None, &fake_host)
    }
    pub fn gate_on(
        &self,
        as_: &str,
        hosts: Option<&[&str]>,
        resolve: &dyn Fn(&str) -> Option<crate::gate::Host>,
    ) -> Ran {
        let _one = one_at_a_time();
        let hosts: Option<Vec<String>> = hosts.map(|h| h.iter().map(|h| (*h).to_owned()).collect());
        let (o, e, exit) = qlib::out::capture(|| {
            let p = crate::core::Project::new(&self.w);
            p.and_then(|p| crate::gate::gate_with(&p, C, as_, hosts.as_deref(), resolve)).unwrap_or_else(|e| {
                crate::core::out(crate::core::message_of(&e));
                e.exit_code()
            })
        });
        Ran { exit, out: o + &e }
    }
}
