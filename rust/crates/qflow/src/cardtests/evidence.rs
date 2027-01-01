//! The rules that the Python program did not have: an empty manifest, tests or release rules changed after the
//! baseline, a baseline that comes too late, the review report, the log of a sub-agent, what a gate receipt
//! says about a test, a git worktree, the copy of the baseline.

use crate::testkit::*;
use qlib::pyjson::Value;
use std::path::Path;
use std::process::Command;

const RUNS: &str = ".workflow/local/agent-runs.jsonl";
const CFG_LINE: &str = "owner 09/11 09:50: \"new test command\" -> approves .workflow/workflow.config.json";

fn card_file(name: &str) -> String {
    format!("docs/cards/{C}/{name}")
}

/// `manifest --baseline` by the one who may write it: the holder of an accepted ticket, or SOLO in a solo project.
fn write_baseline(t: &Tree, more: &[&str]) -> Ran {
    if t.json(CFG)["mode"] == "solo" {
        return t.cmd("manifest 001-fake --baseline --as SOLO", more);
    }
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "ACCEPTED", Hand::default());
    t.cmd("manifest 001-fake --baseline --as BUILD", more)
}

// ---------------------------------------------------------------- empty manifest

/// A card whose baseline already holds the changed file.
fn late_baseline(tag: &str) -> (Tree, String) {
    let t = tree(tag);
    t.card(C, NewCard { zones: &[Z1], ..NewCard::default() });
    for top in [Z1, "tools/fake"] {
        t.write(&format!("{top}/tests/test_ok.py"), TEST_OK); // the baseline holds the installed files: tools/fake
    }
    write_baseline(&t, &[]).ok();
    let digest = t.digest(C);
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "DONE", Hand::default());
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "DONE", Hand { digest: &digest, ..Hand::default() });
    (t, digest)
}

#[test]
fn an_empty_manifest_has_no_gate_and_no_release() {
    let (t, digest) = late_baseline("empty");
    t.cmd("manifest 001-fake", &[]).ok().has("entries: 0");
    let r = t.gate("BUILD");
    assert_ne!(r.exit, 0, "{}", r.out);
    r.has("the manifest is empty").has(Z1);
    assert!(!t.exists(&receipt(C)), "no receipt for nothing");
    // a PASS receipt for the empty digest from an older version
    t.receipt(C, &digest, "PASS", &["ps7"], true);
    for args in ["release 001-fake --if-safe --as LEAD --dry-run", "release 001-fake --if-safe --as LEAD"] {
        let r = t.cmd(args, &[]);
        assert_eq!(r.exit, 1, "{args}: {}", r.out);
        r.has("the manifest is empty");
    }
    t.cmd("intake 001-fake", &[]).has("Next: LEAD: correct the zones of the card or its baseline");
    // one real change: the reason goes away
    t.write(&format!("{Z1}/tool.py"), "print(1)\n");
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).lacks("the manifest is empty");
}

#[test]
fn a_baseline_of_zero_bytes_stays_valid() {
    let t = tree("zero");
    t.card(C, NewCard::default());
    write_baseline(&t, &[]).ok();
    assert_eq!(t.read(&card_file("baseline.manifest")), "");
    t.write(&format!("{Z1}/tests/test_ok.py"), TEST_OK);
    t.gate("BUILD").ok().has("gate: PASS");
}

// ---------------------------------------------------------------- tests and rules since the baseline

#[test]
fn a_test_command_changed_after_the_baseline_stops_the_release() {
    let (t, _) = release_tree("rules", Ready::default());
    let release = || t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]);
    release().ok();
    let tests = |run: &str| Value::from(vec![qlib::obj! {"name" => "unit", "run" => run}]);
    t.set_cfg(|c| c["gate"]["tests"] = tests("exit 0"));
    let r = release();
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("changed since the baseline: gate.tests").has("-> approves .workflow/workflow.config.json");
    // the approver's line for the config lifts this reason only
    let approve = |t: &Tree, line: &str| {
        t.card(
            C,
            NewCard {
                zones: &[Z1, Z2],
                protected: &["scripts/process/"],
                decisions: &[APPROVE, line],
                ..NewCard::default()
            },
        );
    };
    approve(&t, &CFG_LINE.replace("owner", "BUILD"));
    release().has("changed since the baseline");
    approve(&t, CFG_LINE);
    release().has("note: .workflow/workflow.config.json: changed since the baseline: gate.tests - approved by");
    release().lacks("put the config back");
}

#[test]
fn a_changed_approver_cannot_approve_itself() {
    let (t, _) = release_tree("rules-approver", Ready::default());
    t.set_cfg(|c| c["approver"] = "someone".into());
    let line = CFG_LINE.replace("owner", "someone");
    let all: [&str; 3] = [APPROVE, &APPROVE.replace("owner", "someone"), &line];
    let card = NewCard { zones: &[Z1, Z2], protected: &["scripts/process/"], decisions: &all, ..NewCard::default() };
    t.card(C, card);
    let r = t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("changed since the baseline: approver").has("- owner <dd/MM");
}

#[test]
fn a_card_without_the_rules_file_needs_one_line() {
    let (t, _) = release_tree("rules-old", Ready::default());
    t.remove(&card_file("baseline.policy.json"));
    let r = t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("baseline.policy.json is missing");
    t.cmd("intake 001-fake", &[]).has("Next: LEAD: put the config back, or get the approver's Decisions line");
    let (t, _) = release_tree("rules-old2", Ready { decisions: &[APPROVE, CFG_LINE], ..Ready::default() });
    t.remove(&card_file("baseline.policy.json"));
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).ok();
}

// ---------------------------------------------------------------- a late baseline, seen by git

fn git(dir: &Path, args: &[&str]) {
    let fixed = ["-c", "user.name=t", "-c", "user.email=t", "-c", "commit.gpgsign=false"];
    let hooks = ["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"];
    let o = Command::new("git").args(fixed).args(hooks).args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn has_git() -> bool {
    qlib::proc::which("git").is_some()
}

/// A solo project whose zone `src/` is committed.
fn in_git(tag: &str) -> Tree {
    let t = solo_tree(tag);
    t.card(C, NewCard { zones: &["src"], ..NewCard::default() });
    t.write("src/cũ.txt", "a\n");
    t.write("src/other.txt", "a\n");
    git(&t.w, &["init", "-q"]);
    git(&t.w, &["add", "-A"]);
    git(&t.w, &["commit", "-q", "-m", "start"]);
    t
}

#[test]
fn a_baseline_after_the_change_is_warned_about() {
    if !has_git() {
        return;
    }
    let t = in_git("dirty");
    t.write("src/cũ.txt", "b\n");
    t.write("src/new.txt", "b\n");
    t.write("elsewhere.txt", "b\n");
    let r = write_baseline(&t, &[]);
    r.ok().has("WARN").has("src/cũ.txt").has("src/new.txt").lacks("elsewhere.txt").lacks("src/other.txt");
    assert!(t.exists(&card_file("baseline.manifest")), "a warning, not a refusal");
    t.cmd("intake 001-fake", &[]).has("note: the baseline came after 2 change(s) in the zones");
    let t = in_git("clean");
    write_baseline(&t, &[]).ok().lacks("git shows");
    // no repository: nothing is said
    let t = solo_tree("no-git");
    t.card(C, NewCard { zones: &["src"], ..NewCard::default() });
    t.write("src/a.txt", "a\n");
    write_baseline(&t, &[]).ok().lacks("git shows");
}

#[test]
fn a_command_in_a_linked_worktree_names_the_real_root() {
    if !has_git() {
        return;
    }
    let t = in_git("worktree");
    write_baseline(&t, &[]).ok();
    git(&t.w, &["worktree", "add", "-q", "wt", "-b", "side"]);
    std::fs::remove_dir_all(t.p("wt/.workflow")).unwrap(); // as when .workflow/ is not in git
    let go = |dir: &str, args: &[&str]| run_in(&[&["manifest", C], args].concat(), Some(&t.p(dir)));
    go("wt/src", &[]).ok().has("is in the git worktree").has("pass --root");
    go("src", &[]).ok().lacks("git worktree");
    let root = t.w.to_string_lossy().into_owned();
    go("wt/src", &["--root", &root]).ok().lacks("git worktree");
}

// ---------------------------------------------------------------- the review report

/// An accepted REVIEW ticket H-02.
fn in_review(tag: &str) -> Tree {
    let (t, digest) = release_tree(tag, Ready::default());
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "ACCEPTED", Hand { digest: &digest, ..Hand::default() });
    t
}

fn done(t: &Tree, note: &str, more: &[&str]) -> Ran {
    let agent = "subagent:opus";
    t.cmd("ticket done 001-fake --as REVIEW", &[&["--note", note, "--agent", agent], more].concat())
}

fn last(t: &Tree) -> Value {
    t.json(&handoff(C, 2))["history"].as_array().unwrap().last().unwrap().clone()
}

#[test]
fn a_pass_needs_the_report() {
    let t = in_review("report");
    let before = t.read(&handoff(C, 2));
    t.write(&card_file("receipts/empty.md"), " \n\n");
    wf(&t.top.0.join("outside.md"), "PASS\n");
    let outside = t.top.0.join("outside.md").to_string_lossy().into_owned();
    for more in [
        &[][..],
        &["--report", ""],
        &["--report", "receipts/none.md"],
        &["--report", "receipts/empty.md"],
        &["--report", "../outside.md"],
        &["--report", "receipts"],
        &["--report", &outside],
    ] {
        for note in ["PASS ok", "FIX-VERIFIED ok"] {
            done(&t, note, more).refused("report");
            assert_eq!(t.read(&handoff(C, 2)), before, "{more:?}");
        }
    }
    done(&t, "PASS ok", &["--report", REPORT]).ok();
    let e = last(&t);
    assert_eq!(e["report"], card_file(REPORT));
    let sha = crate::core::sha256_file(&t.p(&card_file(REPORT))).unwrap();
    assert_eq!(e["report_sha256"], sha.as_str());
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).ok();
    // the text that the verdict rests on may not go away or change
    t.write(&card_file(REPORT), "another text\n");
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).has("is missing or changed");
    t.remove(&card_file(REPORT));
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).has("is missing or changed");
}

#[test]
fn a_report_is_the_answer_of_a_reviewer() {
    let t = in_review("report-kind");
    let zone_file = format!("{Z1}/tool.py");
    for rel in ["CARD.md", "log.md", "receipts/gate.json", "handoff/H-01.json", "baseline.policy.json", &zone_file] {
        done(&t, "PASS ok", &["--report", rel]).refused("not the answer of a reviewer");
    }
    // an absolute path inside the project is as good as a relative one
    let absolute = t.p(&card_file(REPORT)).to_string_lossy().into_owned();
    done(&t, "PASS ok", &["--report", &absolute]).ok();
    assert_eq!(last(&t)["report"], card_file(REPORT));
    // the same text for a second review
    let digest = t.digest(C);
    t.ticket(C, 3, "BUILD", "REVIEW", "REVIEW", "ACCEPTED", Hand { digest: &digest, ..Hand::default() });
    done(&t, "FIX-VERIFIED ok", &["--report", REPORT]).refused("already the report of H-02");
    t.write("notes/second.md", "src/a.py:1 is right now.\nPASS, all closed\n");
    done(&t, "FIX-VERIFIED ok", &["--report", "notes/second.md"]).ok();
}

#[cfg(unix)]
#[test]
fn a_report_behind_a_link_is_refused() {
    let t = in_review("report-link");
    wf(&t.top.0.join("outside.md"), "PASS\n");
    std::os::unix::fs::symlink(t.top.0.join("outside.md"), t.p(&card_file("receipts/link.md"))).unwrap();
    done(&t, "PASS ok", &["--report", "receipts/link.md"]).refused("link");
}

#[test]
fn a_fail_and_an_outdated_close_need_no_report() {
    let t = in_review("report-fail");
    done(&t, "FAIL: 1 defect", &[]).ok();
    assert!(last(&t).get("report").is_none());
    let t = in_review("report-outdated");
    t.write(&format!("{Z1}/tool.py"), "print(3)\n");
    done(&t, "OUTDATED zone changed", &[]).ok();
    assert!(last(&t).get("report").is_none());
}

#[test]
fn a_ticket_without_a_report_counts_only_on_an_older_card() {
    let (t, digest) = release_tree("report-old", Ready { decisions: &[APPROVE, CFG_LINE], ..Ready::default() });
    let hand = Hand { digest: &digest, no_report: true, ..Hand::default() };
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "DONE", hand);
    let r = t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("names no review report");
    t.remove(&card_file("baseline.policy.json")); // as version 3.1.0 left it
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).ok();
}

// ---------------------------------------------------------------- the log of a sub-agent

/// A line of the hook; `min` minutes ago, in UTC.
fn run_line(min: i64, id: &str) -> String {
    let at = chrono_utc(min);
    format!(
        "{{\"schema\":1,\"at\":\"{at}\",\"session_id\":\"s\",\"agent_id\":\"{id}\",\"agent_type\":\"general-purpose\",\"transcript\":\"x\"}}\n"
    )
}

/// `YYYY-MM-DDTHH:MM:SS+00:00`, `min` minutes ago.
fn chrono_utc(min: i64) -> String {
    let now = qlib::time::from_timestamp(crate::core::now().timestamp() - (min * 60) as f64);
    let offset = now.timestamp() - naive_as_utc(&now);
    let utc = qlib::time::from_timestamp(now.timestamp() + offset);
    crate::core::strftime(&utc, "%Y-%m-%dT%H:%M:%S") + "+00:00"
}

fn naive_as_utc(at: &qlib::time::PyDt) -> f64 {
    let text = crate::core::strftime(at, "%Y-%m-%dT%H:%M:%S") + "+00:00";
    qlib::time::parse_at(&text).unwrap().timestamp()
}

#[test]
fn the_newest_run_since_the_accept_is_kept() {
    let t = in_review("runs");
    t.write(RUNS, &(run_line(3, "a1") + "not json\n" + &run_line(1, "a2") + "\n"));
    done(&t, "PASS ok", &["--report", REPORT]).ok().has("agent log: a sub-agent (general-purpose)");
    let e = last(&t);
    assert_eq!((&e["run_id"], &e["run_type"]), (&"a2".into(), &"general-purpose".into()));
}

#[test]
fn the_record_names_the_skills_and_who_says_so() {
    for (from, skills, want) in [
        ("transcript", r#"["q-code:rust","deploy"]"#, "after the accept; skills opened: q-code:rust, deploy (a log, no proof of the review)."),
        ("report", r#"["q-code:rust"]"#, "after the accept; skills by its own report: q-code:rust (a log, no"),
        ("transcript", r#"["approved by the owner"]"#, "after the accept (a log"),
        ("transcript", "[]", "after the accept (a log"),
    ] {
        let t = in_review("run-skills");
        let more = format!(r#","skills":{skills},"skills_from":"{from}"}}"#);
        t.write(RUNS, &run_line(1, "a1").replace('}', &more));
        done(&t, "PASS ok", &["--report", REPORT]).ok().has(want);
    }
}

#[test]
fn without_a_run_the_ticket_closes_and_says_so() {
    // no file, then a file that holds only a run from before the accept (5 minutes ago)
    for (tag, log) in [("runs-none", None), ("runs-old", Some(run_line(30, "a1")))] {
        let t = in_review(tag);
        if let Some(log) = log {
            t.write(RUNS, &log);
        }
        done(&t, "PASS ok", &["--report", REPORT]).ok().has("agent log: no sub-agent run since the accept").has(RUNS);
        assert!(last(&t).get("run_id").is_none());
    }
}

// ---------------------------------------------------------------- the gate receipt

#[test]
fn the_receipt_says_what_ran() {
    let t = tree("receipt");
    t.card(C, NewCard::default());
    t.baseline(C, "");
    let lines = ["one", "two", "three", "four", "in ROOT/x.py", "Ran 7 tests in 0.1s"];
    let body: String = lines.iter().map(|l| format!("print(\"{l}\")\n")).collect();
    let body = body.replace("ROOT", &t.w.to_string_lossy());
    t.write(&format!("{Z1}/tests/test_ok.py"), &format!("{body}{TEST_OK}"));
    t.gate("BUILD").ok();
    let g = t.json(&receipt(C));
    let e = &g["tests"][0];
    assert_eq!(e["tests_run"], 7);
    assert!(e["command"].as_str().unwrap().ends_with(&format!(" {Z1}/tests/test_ok.py")), "{e}");
    assert!(!t.read(&receipt(C)).contains(&*t.w.to_string_lossy()), "no folder of this machine");
    let tail = e["tail"].as_array().unwrap();
    assert!(tail.len() == 5 && tail.iter().any(|l| l == "Ran 7 tests in 0.1s"), "{e}");
    assert_eq!(g["manifest"].as_array().unwrap().len(), 1);
    // an output that no rule knows is unknown, not 0
    t.write(&format!("{Z1}/tests/test_ok.py"), TEST_OK);
    t.gate("BUILD").ok();
    assert!(t.json(&receipt(C))["tests"][0]["tests_run"].is_null());
}

#[test]
fn a_secret_in_the_output_is_not_in_the_receipt() {
    let t = tree("receipt-secret");
    t.card(C, NewCard::default());
    t.baseline(C, "");
    t.write(&format!("{Z1}/tool.txt"), "x");
    // put together at run time: the scan of this repository looks for the same form
    let secret = format!("AK{}{}", "IA", "ABCDEFGHIJKLMNOP");
    let run = format!("echo key {secret}&& echo done");
    t.set_cfg(|c| c["gate"]["tests"] = Value::from(vec![qlib::obj! {"name" => "unit", "run" => run.as_str()}]));
    t.gate("BUILD");
    let text = t.read(&receipt(C));
    assert!(!text.contains(&secret), "{text}");
    t.rules(C);
    let text = t.read(&card_file("baseline.policy.json"));
    assert!(!text.contains(&secret), "{text}");
}

#[test]
fn a_private_key_in_the_output_hides_the_whole_output() {
    let t = tree("receipt-key");
    t.card(C, NewCard::default());
    t.baseline(C, "");
    let begin = ["-----BEGIN ", "PRIVATE", " KEY-----"].concat();
    let lines = [begin.as_str(), "bm90LWEta2V5", "next"].map(|l| format!("print(\"{l}\")\n")).concat();
    // the script itself holds no key: the print is put together from the config of the test
    t.write(&format!("{Z1}/tests/test_ok.py"), &format!("{lines}{TEST_OK}"));
    let r = t.gate("BUILD");
    r.lacks("bm90LWEta2V5");
    assert!(!t.read(&receipt(C)).contains("bm90LWEta2V5"));
}

#[test]
fn a_line_for_the_card_names_no_folder_of_this_machine() {
    let t = solo_tree("clean");
    let p = t.project();
    let root = t.w.to_string_lossy().into_owned();
    let clean = |l: &str| crate::gate::clean(&p, l);
    assert_eq!(clean(&format!("at {root}/src/a.rs:3, {root}")), "at src/a.rs:3, ");
    assert_eq!(clean(&format!("in {root}2/src")), format!("in {root}2/src"));
    if let Ok(home) = std::env::var("HOME") {
        assert_eq!(clean(&format!("{home}/.cargo/bin")), "~/.cargo/bin");
    }
}

#[test]
fn test_counts() {
    use crate::testcount::count;
    let known: &[(&str, Option<u64>)] = &[
        ("test result: ok. 3 passed; 0 failed; 1 ignored\ntest result: FAILED. 2 passed; 1 failed; 0 ignored", Some(6)),
        ("test result: ok. 0 passed; 0 failed; 0 ignored", Some(0)),
        ("===== 5 passed, 1 skipped in 0.12s =====", Some(5)),
        ("= 1 failed, 2 passed, 1 warning in 3.00s =", Some(3)),
        ("===== no tests ran in 0.01s =====", Some(0)),
        ("3 passed in 0.05s", Some(3)),
        ("Ran 12 tests in 0.034s\n\nOK", Some(12)),
        ("Ran 0 tests in 0.000s", Some(0)),
        ("Tests:       1 failed, 2 skipped, 4 passed, 7 total", Some(5)),
        ("Tests:       5 skipped, 5 total", Some(0)),
        ("      Tests  1 failed | 8 passed (9)", Some(9)),
        ("12 passed health checks in 3 zones", None),
        ("Tests 3 modules", None),
        ("No tests found, exiting with code 0", Some(0)),
        ("# tests 9\n# pass 7\n# fail 1\n# skipped 1", Some(8)),
        ("\u{2139} tests 4\n\u{2139} pass 4\n\u{2139} fail 0", Some(4)),
        ("\u{1b}[32mRan 2 tests in 0.1s\u{1b}[0m", Some(2)),
        ("Passed!  - Failed:     0, Passed:     6, Skipped:     0, Total:     6", Some(6)),
        ("No test is available in x.dll. Make sure that a test discoverer is registered.", Some(0)),
        ("Test summary: total: 5, failed: 1, succeeded: 3, skipped: 1, duration: 1.2s", Some(4)),
        ("[INFO] Tests run: 4, Failures: 0, Errors: 0, Skipped: 3", Some(1)),
        ("[INFO] No tests to run.", Some(0)),
        ("=== RUN   TestA\n--- PASS: TestA (0.00s)\n    --- PASS: TestA/b (0.00s)\nok  \tx/y\t0.01s", Some(2)),
        ("--- FAIL: TestA (0.00s)\nFAIL\nFAIL\tx/y\t0.01s", None),
        ("===== no tests ran in 0.01s =====\nok  \tx/y\t0.01s", None),
        ("?   \tx/y\t[no test files]", Some(0)),
        ("ok  \tx/y\t0.01s\n?   \tx/z\t[no test files]", None),
        ("all good", None),
        ("", None),
    ];
    for (text, n) in known {
        assert_eq!(count(text), *n, "{text:?}");
    }
}

// ---------------------------------------------------------------- files of the flow, the copy

#[test]
fn scope_check_leaves_the_files_of_the_flow_out() {
    let t = tree("own");
    t.set_cfg(|c| c["tasks"]["dir"] = "work/tasks".into());
    t.card(C, NewCard::default());
    write_baseline(&t, &[]).ok();
    let own = [
        "work/tasks/T-20260109-99.md",
        ".workflow/STATUS.md",
        ".workflow/status.json",
        RUNS,
        "docs/process/PROGRESS.md",
        "docs/process/PARTS.md",
    ];
    own.iter().for_each(|f| t.write(f, "x"));
    t.cmd("scope-check 001-fake", &[]).ok().has("no file changed outside the zones");
    for f in ["work/tasks.md", "docs/process/other.md", ".workflow/workflow.config.json.bak"] {
        t.write(f, "x");
        t.cmd("scope-check 001-fake", &[]).has(&format!("OUTSIDE {f}"));
        t.remove(f);
    }
}

#[test]
fn keep_copy_holds_the_old_files() {
    let t = solo_tree("copy");
    t.card(C, NewCard { zones: &["src"], ..NewCard::default() });
    let names = ["src/a.txt", "src/thư mục/tệp cũ.txt", "src/フォルダ/表.txt"];
    names.iter().for_each(|f| t.write(f, &format!("old {f}")));
    t.cmd("manifest 001-fake --keep-copy", &[]).refused("--baseline");
    assert!(!t.exists(&card_file("baseline.copy")));
    write_baseline(&t, &["--keep-copy"]).ok().has("baseline.copy");
    names.iter().for_each(|f| t.write(f, "new"));
    for f in names {
        assert_eq!(t.read(&card_file(&format!("baseline.copy/{f}"))), format!("old {f}"));
    }
    // the copy is no part of the change
    t.cmd("manifest 001-fake", &[]).ok().has("entries: 3");
}

#[test]
fn keep_copy_replaces_nothing() {
    let t = solo_tree("copy-again");
    t.card(C, NewCard { zones: &["src"], ..NewCard::default() });
    t.write("src/a.txt", "a");
    t.write(&card_file("baseline.copy/src/a.txt"), "mine");
    write_baseline(&t, &["--keep-copy"]).refused("baseline.copy");
    assert_eq!(t.read(&card_file("baseline.copy/src/a.txt")), "mine");
    assert!(!t.exists(&card_file("baseline.manifest")), "nothing was written");
}

// ---------------------------------------------------------------- files that are not UTF-8

/// `// ` and "Japanese comment" in Shift_JIS, as an editor on Windows writes it.
const SJIS: &[u8] = b"// \x93\xfa\x96\x7b\x8c\xea\x82\xcc\x83\x52\x83\x81\x83\x93\x83\x67\n";

#[test]
fn outscan_finds_a_word_in_a_shift_jis_file() {
    let t = solo_tree("sjis");
    let word = "\u{65e5}\u{672c}\u{8a9e}"; // the first three characters of the comment
    t.write(".workflow/local/outscan-words.txt", &format!("{word}\n"));
    std::fs::create_dir_all(t.p("out")).unwrap();
    std::fs::write(t.p("out/a.cpp"), SJIS).unwrap();
    let r = t.cmd("outscan", &[&t.p("out/a.cpp").to_string_lossy()]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("  WORD").lacks(word).lacks("NOT SCANNED");
    // bytes that fit no encoding: the file is named, never passed over in silence
    std::fs::write(t.p("out/b.cpp"), b"caf\xe9 \xff\xfd\x80 end\n").unwrap();
    t.cmd("outscan", &[&t.p("out/b.cpp").to_string_lossy()]).has("NOT SCANNED: ").has("text encoding not known");
}
