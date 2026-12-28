//! tests/test_tasks.py: new, claim (atomic between processes), write-set overlap, limits, lease and takeover, fencing
//! token, stop / cancel, done with receipt and choices, status files, tier, two copies of a project, abandoned lock.

use super::*;
use crate::testkit::{Ran, Tree, files_under, run_in, solo_tree, wf};
use std::process::{Child, Command as Process, Stdio};

pub const T0: &str = "2026-12-18T03:00:00Z";
pub const T1: &str = "2026-12-18T04:00:00Z"; // 60 min later: still inside the 120 min lease
const T3: &str = "2026-12-18T06:00:01Z"; // the lease of a claim at T0 is over
const T9: &str = "2026-12-28T03:00:00Z"; // 10 days later

#[test]
fn every_pattern_compiles() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

/// The claim_token in the output of claim / takeover.
#[track_caller]
pub fn token(r: &Ran) -> String {
    let at = r.out.find("TOKEN ").unwrap_or_else(|| panic!("no token: {}", r.out)) + "TOKEN ".len();
    r.out[at..at + 32].to_owned()
}

pub fn multi(tag: &str) -> Tree {
    let t = solo_tree(tag);
    t.set_cfg(|c| c["mode"] = "multi".into());
    t
}

/// `task <line> <more> --now <now>`.
pub fn at(t: &Tree, now: &str, line: &str, more: &[&str]) -> Ran {
    let mut args: Vec<&str> = std::iter::once("task").chain(line.split(' ')).chain(more.iter().copied()).collect();
    args.extend(["--now", now]);
    t.run(&args)
}

#[track_caller]
pub fn new(t: &Tree, id: &str, write_set: &[&str], more: &[&str]) {
    let title = format!("task {id}");
    let mut args = vec!["--title", &title, "--done-when", "tests pass"];
    for w in write_set {
        args.extend(["--write-set", w]);
    }
    args.extend(more);
    at(t, T0, &format!("new {id}"), &args).ok();
}

pub fn claim(t: &Tree, id: &str, worker: &str, now: &str) -> Ran {
    at(t, now, &format!("claim {id} --context 1000 --worker"), &[worker])
}

/// new + claim; the token.
#[track_caller]
pub fn held(t: &Tree, id: &str, write_set: &str) -> String {
    new(t, id, &[write_set], &[]);
    token(claim(t, id, &format!("w-{id}"), T0).ok())
}

fn file(id: &str, name: &str) -> String {
    format!(".workflow/tasks/{id}/{name}")
}

fn history(t: &Tree, id: &str) -> Vec<String> {
    files_under(&t.p(&file(id, "history")))
}

// ---------------------------------------------------------------- new

#[test]
fn new_refuses_what_is_missing_or_wrong_and_writes_nothing() {
    let t = multi("new-no");
    t.write("in/spec.md", "spec\n");
    at(&t, T0, "new T1 --title x", &[]).refused("missing --write-set, --done-when");
    at(&t, T0, "new", &["bad id", "--title", "x", "--write-set", "a", "--done-when", "d"]).refused("must be letters");
    at(&t, T0, "new T1. --title x --write-set a --done-when d", &[]).refused("no '.' at the end");
    let zeros = format!("in/spec.md@{}", "0".repeat(64));
    for (more, why) in [
        (["--write-set", "src/*.py"], "no wildcards"),
        (["--write-set", "../up"], "plain path"),
        (["--write-set", "/etc"], "plain path"),
        (["--write-set", " / "], "an empty path"),
        (["--input", &zeros], "SHA-256 differs"),
        (["--input", "in/spec.md"], "<path>@<sha256 or version>"),
        (["--check-level", "deep"], "must be none, light or full"),
        (["--failed-rounds", "-1"], "must be 0 or more"),
        (["--failed-rounds", "x"], "invalid int value"),
        (["--write-set", "src./a"], "end with '.' or a blank"),
        (["--write-set", "src /a"], "end with '.' or a blank"),
        (["--card", "nope"], "is not a card name"),
        (["--by", "a|b"], "--by 'a|b' must be letters"),
        (["--colour", "red"], "unrecognized arguments"),
    ] {
        at(&t, T0, "new T1 --title x --write-set a --done-when d", &more).refused(why);
    }
    assert!(!t.exists(".workflow/tasks/T1"));
}

#[test]
fn new_writes_the_task_file_and_tier_reads_it() {
    let t = multi("new");
    t.write("in/spec.md", "spec\n");
    let sha = core::sha256_text("spec\n");
    let spec = format!("in/spec.md@{sha}");
    let more = ["--input", &spec, "--input", "kb/x.md@v2", "--label", "scan", "--check-level", "light"];
    let more = more.into_iter().chain(["--spec-complete", "--auto-check", "--card", "001-fake"]);
    let more: Vec<&str> = more.chain(["--skill", "q-code:rust", "--skill", "/q-code:rust"]).collect();
    new(&t, "T1", &["src/a/", "./docs\\b", "src/a"], &more);
    let meta = t.json(&file("T1", "TASK.json"));
    let want = [obj! {"path" => "in/spec.md", "sha256" => sha.as_str()}, obj! {"path" => "kb/x.md", "version" => "v2"}];
    assert_eq!(meta["write_set"], Value::from(vec!["src/a", "./docs/b"]));
    assert_eq!(meta["inputs"], Value::from(want.to_vec()));
    assert_eq!([&meta["check_level"], &meta["created_at"], &meta["card"]], ["light", T0, "001-fake"]);
    assert_eq!(meta["skills"], Value::from(vec!["q-code:rust"]));
    let inputs = obj! {
        "spec_complete" => true, "auto_check" => true, "reversible" => true, "design_open" => false,
        "failed_rounds" => 0,
    };
    assert_eq!(meta["tier_inputs"], inputs);
    at(&t, T0, "new T1 --title x --write-set a --done-when d", &[]).refused("exists already");
    at(&t, T0, "new T9 --title x --write-set z --done-when d --skill q-code:ruby", &[]).refused("does not exist");
    at(&t, T0, "new T9 --title x --write-set z --done-when d --skill a:b:c", &[]).refused("is not a skill name");
    at(&t, T0, "new T9 --title x --write-set z --done-when d --skill q-cod:rust", &[]).refused("there is q-code:rust");
    assert!(!t.exists(&file("T9", "TASK.json")));
    // skills of other plugins and of the project are not in the list: taken as they are, and shown to the worker
    let others = "new T9 --title x --write-set z --done-when d --skill other-plugin:tests --skill deploy";
    at(&t, T0, others, &[]).ok();
    at(&t, T0, "claim T9 --worker w9 --context 5", &[]).ok().has("skills for this task: other-plugin:tests, deploy");
    let r = t.cmd("task tier T1", &[]);
    r.ok().has("tier haiku - effort low").has("rule 4").has("; no model table (.workflow/models.json)");
    r.lacks("check:");
    new(&t, "T2", &["b"], &["--check-level", "full"]);
    t.cmd("task tier T2", &[]).ok().has("; check: opus / high in a fresh context;");
}

// ---------------------------------------------------------------- claim

#[test]
fn claim_checks_state_overlap_worker_and_context() {
    let t = multi("claim");
    new(&t, "T1", &["src/a"], &[]);
    new(&t, "T2", &["src/a/deep/file.py"], &[]);
    new(&t, "T3", &["src/ab"], &[]);
    new(&t, "T4", &["docs"], &[]);
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    let c = t.json(&file("T1", "CLAIM.json"));
    assert_eq!([&c["worker"], &c["claim_token"], &c["lease_until"]], ["w1", tok.as_str(), "2026-12-18T05:00:00Z"]);
    claim(&t, "T1", "w2", T0).refused(r"is CLAIMED \(worker w1\)");
    claim(&t, "T2", "w2", T0).refused("write set 'src/a/deep/file.py' overlaps 'src/a' of task T1");
    claim(&t, "T3", "w2", T0).ok(); // src/ab is not in src/a
    claim(&t, "T4", "W1", T0).refused("already holds T1");
    at(&t, T0, "claim T4 --worker w3 --context 250000", &[]).refused("above context.warn_tokens");
    at(&t, T0, "claim T4 --worker w3 --context soon", &[]).refused("must be a whole number of tokens");
    at(&t, T0, "claim T4 --worker w3", &[]).refused("--context is missing");
    at(&t, T0, "claim T4 --worker w3 --context unknown", &[]).ok();
    claim(&t, "T9", "w9", T0).refused("not found");
    let log = t.read(".workflow/log/models.jsonl");
    assert_eq!(log.lines().count(), 3);
    assert_eq!(crate::testkit::json(log.lines().next().unwrap())["tier_wanted"], "opus");
    assert!(t.read(".workflow/log/tasks.log").contains("claim T1 w1 CLAIMED"));
    at(&t, T0, "list", &[]).ok().has("tasks: 4 shown, 4 in all (OPEN 1, CLAIMED 3)").has("lease 120 min");
}

#[test]
fn worker_label_may_hold_a_slash() {
    let t = multi("worker-slash");
    new(&t, "T1", &["src/a"], &[]);
    claim(&t, "T1", "review/A", T0).ok().has("claimed by review/A");
    assert_eq!(t.json(&file("T1", "CLAIM.json"))["worker"], "review/A");
    new(&t, "T2", &["src/b"], &[]);
    claim(&t, "T2", "/lead", T0).refused("must be letters");
    claim(&t, "T2", "a\\b", T0).refused("must be letters");
}

#[test]
fn unknown_context_needs_a_reason_when_the_project_asks_for_numbers() {
    let t = multi("ctx-number");
    new(&t, "T1", &["src/a"], &[]);
    new(&t, "T2", &["src/b"], &[]);
    at(&t, T0, "claim T1 --worker w1 --context unknown", &[]).ok(); // the key is off by default
    t.set_cfg(|c| c["context"]["require_tokens"] = true.into());
    at(&t, T0, "claim T2 --worker w2 --context unknown", &[]).refused("context.require_tokens is on");
    at(&t, T0, "claim T2 --worker w2 --context unknown", &["--reason", "no meter in this client"]).ok();
    assert_eq!(t.json(&file("T2", "CLAIM.json"))["reason"], "no meter in this client");
    let take = "takeover T1 --worker w3 --checked files --context unknown";
    at(&t, T3, take, &[]).refused("context.require_tokens is on");
    at(&t, T3, take, &["--reason", "no meter"]).ok();
    t.set_cfg(|c| c["context"]["require_tokens"] = "yes".into());
    at(&t, T0, "list", &[]).refused("must be true or false");
}

#[test]
fn letter_case_of_a_write_set_counts_only_where_the_disk_tells_it_apart() {
    let t = multi("case");
    held(&t, "T1", "src/a");
    new(&t, "T2", &["SRC/A/x.py"], &[]);
    assert_eq!(claim(&t, "T2", "w2", T0).exit, i32::from(cfg!(windows)));
}

#[test]
fn the_total_limit_counts_held_tasks() {
    let t = multi("total");
    t.set_cfg(|c| c["tasks"]["max_active_total"] = 1.into());
    held(&t, "T1", "a");
    new(&t, "T2", &["b"], &[]);
    claim(&t, "T2", "w2", T0).refused(r"1 task\(s\) are held \(tasks.max_active_total 1\)");
}

#[test]
fn a_wrong_setting_is_named() {
    let t = multi("cfg");
    for (key, value, why) in [
        ("lease_minutes", Value::from(0), "tasks.lease_minutes must be a positive whole number"),
        ("lease_minutes", 1e300.into(), "tasks.lease_minutes must be a positive whole number"),
        ("lease_minutes", 1e14.into(), "tasks.lease_minutes must be at most"),
        ("max_active_total", (-1).into(), "tasks.max_active_total must be a zero or positive"),
        ("dir", "../x".into(), "must be a plain relative path"),
    ] {
        let old = t.read(crate::testkit::CFG);
        t.set_cfg(|c| c["tasks"][key] = value);
        t.cmd("task list", &[]).refused(why);
        t.write(crate::testkit::CFG, &old);
    }
    at(&t, "yesterday", "list", &[]).refused("--now 'yesterday' is not");
}

const RACE: &str = "QFLOW_TEST_TASK_RACE";

/// One process of the claim races: root, task and worker in RACE; the exit code of the claim + 10.
#[test]
fn race_child() {
    let Ok(line) = std::env::var(RACE) else {
        return;
    };
    let [root, id, worker] = line.split('\n').collect::<Vec<_>>()[..] else { panic!("{line}") };
    let dir = PathBuf::from(root);
    wf(&dir.join(format!("kb/ready-{worker}")), "");
    while !dir.join("kb/go").exists() {
        std::thread::yield_now();
    }
    let more = ["--worker", worker, "--context", "1", "--now", T0, "--hold-ms", "150", "--root", root];
    let r = run_in(&[&["task", "claim", id][..], &more].concat(), None);
    wf(&dir.join(format!("kb/out-{worker}")), &r.out);
    std::process::exit(10 + r.exit);
}

/// Several processes claim at the same moment, one task each: the exit codes (0 won, 1 refused) and all the output.
fn race(t: &Tree, ids: &[&str]) -> (Vec<i32>, String) {
    let _ = std::fs::remove_dir_all(t.p("kb"));
    std::fs::create_dir_all(t.p("kb")).unwrap();
    let start = |(n, id): (usize, &&str)| -> Child {
        Process::new(std::env::current_exe().unwrap())
            .args(["--exact", "tasks::tests::race_child", "--nocapture"])
            .env(RACE, format!("{}\n{id}\np{id}{n}", t.w.display()))
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    let children: Vec<Child> = ids.iter().enumerate().map(start).collect();
    let began = Instant::now();
    while files_under(&t.p("kb")).len() < ids.len() {
        assert!(began.elapsed().as_secs() < 60, "a child did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    t.write("kb/go", "");
    let mut codes: Vec<i32> = children.into_iter().map(|mut c| c.wait().unwrap().code().unwrap() - 10).collect();
    codes.sort_unstable();
    let outs =
        files_under(&t.p("kb")).into_iter().filter(|f| f.starts_with("out-")).map(|f| t.read(&format!("kb/{f}")));
    (codes, outs.collect())
}

#[test]
fn two_processes_claim_one_task_and_one_wins() {
    let t = multi("race");
    for n in 0..4 {
        let id = format!("S{n}");
        new(&t, &id, &[&format!("same/{n}")], &[]);
        let (codes, outs) = race(&t, &[&id, &id]);
        assert_eq!(codes, [0, 1], "{outs}");
        assert_eq!(outs.matches("TOKEN").count(), 1, "{outs}");
        assert!(outs.contains("is CLAIMED"), "{outs}");
    }
    assert!(!t.exists(".workflow/tasks/.lock"));
}

/// Only the lock keeps these apart: each process writes its own CLAIM.json.
#[test]
fn two_processes_claim_overlapping_tasks_and_one_wins() {
    let t = multi("race-set");
    for n in 0..4 {
        let (a, b) = (format!("A{n}"), format!("B{n}"));
        new(&t, &a, &[&format!("lib{n}")], &[]);
        new(&t, &b, &[&format!("lib{n}/x.py")], &[]);
        let (codes, outs) = race(&t, &[&a, &b]);
        assert_eq!(codes, [0, 1], "{outs}");
        assert!(outs.contains("overlaps"), "{outs}");
    }
}

fn abandoned_lock(t: &Tree) {
    let lock = t.p(".workflow/tasks/.lock");
    wf(&lock, "123 old\n");
    let old = std::time::SystemTime::now() - Duration::from_secs(120);
    std::fs::File::options().write(true).open(lock).unwrap().set_modified(old).unwrap();
}

#[test]
fn an_abandoned_lock_is_removed_and_logged() {
    let t = multi("lock");
    new(&t, "T1", &["src"], &[]);
    abandoned_lock(&t);
    claim(&t, "T1", "w1", T0).ok();
    assert!(t.read(".workflow/log/tasks.log").contains("removed an abandoned lock (12"));
    assert_eq!(files_under(&t.p(".workflow/tasks")), ["T1/CLAIM.json", "T1/TASK.json"]);
}

#[test]
fn an_abandoned_lock_does_not_let_two_processes_in() {
    let t = multi("lock-race");
    for n in 0..4 {
        let (a, b) = (format!("A{n}"), format!("B{n}"));
        new(&t, &a, &[&format!("lib{n}")], &[]);
        new(&t, &b, &[&format!("lib{n}/x.py")], &[]);
        abandoned_lock(&t);
        let (codes, outs) = race(&t, &[&a, &b]);
        assert_eq!(codes, [0, 1], "{outs}");
    }
}

/// A holder that was asleep for over 60 seconds: another process took its lock away.
#[test]
fn a_lost_lock_stops_the_writer_and_the_new_lock_stays() {
    let t = multi("lock-lost");
    let ctx = Ctx::new(&t.w, T0).unwrap();
    let words = args::parse(&COMMANDS[1].spec, &[]).unwrap().unwrap();
    let path = t.p(".workflow/tasks/.lock");
    let lock = Lock::take(&ctx, &words).unwrap();
    lock.confirm().unwrap();
    wf(&path, "123 other\n");
    assert!(lock.confirm().unwrap_err().msg.contains("lost the lock"));
    drop(lock);
    assert_eq!(crate::testkit::rf(&path), "123 other\n");
    std::fs::remove_file(&path).unwrap();
    drop(Lock::take(&ctx, &words).unwrap());
    assert!(!path.exists());
}

#[test]
fn the_token_is_printed_when_the_model_log_cannot_be_written() {
    let t = multi("model-log");
    new(&t, "T1", &["src"], &[]);
    std::fs::create_dir_all(t.p(".workflow/log/models.jsonl")).unwrap();
    let r = claim(&t, "T1", "w1", T0);
    token(r.ok().has("models.jsonl not written"));
}

/// Cloud: each session on its own branch. The later push is refused, the session pulls and claims again.
#[test]
fn two_copies_like_two_branches() {
    let (a, b) = (multi("copy-a"), multi("copy-b"));
    new(&a, "T1", &["src"], &[]);
    b.write(&file("T1", "TASK.json"), &a.read(&file("T1", "TASK.json")));
    claim(&a, "T1", "cloud-a", T0).ok();
    claim(&b, "T1", "cloud-b", T0).ok(); // its own copy: allowed until the push
    b.write(&file("T1", "CLAIM.json"), &a.read(&file("T1", "CLAIM.json"))); // the pull
    claim(&b, "T1", "cloud-b", T0).refused(r"is CLAIMED \(worker cloud-a\)");
}

// ---------------------------------------------------------------- lease, takeover, fencing

#[test]
fn takeover_needs_an_expired_lease_and_the_old_token_stops_working() {
    let t = multi("lease");
    let old = held(&t, "T1", "src");
    at(&t, T1, "renew T1 --token", &[&old]).ok();
    assert_eq!(t.json(&file("T1", "CLAIM.json"))["lease_until"], "2026-12-18T06:00:00Z");
    let take = "takeover T1 --worker w2 --context 5";
    at(&t, T1, take, &["--checked", "branch"]).refused("only an EXPIRED task");
    claim(&t, "T1", "w2", T3).refused("is EXPIRED");
    at(&t, T3, take, &[]).refused("--checked is missing");
    let r = at(&t, T3, take, &["--checked", "branch, PR and out/ files of w1"]);
    let new = token(r.ok().has("taken over by w2 from w-T1"));
    assert_eq!(history(&t, "T1"), ["CLAIM-20261218T060001Z.json"]);
    assert_eq!(t.json(&file("T1", "history/CLAIM-20261218T060001Z.json"))["worker"], "w-T1");
    t.write("src/out.txt", "x\n");
    for (line, more) in [
        ("renew", &[][..]),
        ("note", &["--text", "late"]),
        ("release", &[]),
        ("done", &["--file", "src/out.txt", "--report", "late"]),
    ] {
        at(&t, T3, &format!("{line} T1 --token {old}"), more).refused("wrong token");
        at(&t, T3, &format!("{line} T1"), more).refused("--token is missing");
    }
    assert!(!t.exists(&file("T1", "RESULT.json")));
    at(&t, T3, "note T1 --token", &[&new, "--text", "half done"]).ok();
    let c = t.json(&file("T1", "CLAIM.json"));
    assert_eq!([&c["notes"][0]["text"], &c["checked"]], ["half done", "branch, PR and out/ files of w1"]);
    at(&t, T3, "release T1 --token", &[&new]).ok();
    assert_eq!(history(&t, "T1").len(), 2);
    at(&t, T3, "list --open", &[]).matches(r"^T1 +OPEN ");
    claim(&t, "T1", "w3", T3).ok();
}

#[test]
fn a_refused_takeover_leaves_the_old_claim() {
    let t = multi("take-no");
    held(&t, "T1", "src");
    at(&t, T3, "takeover T1 --worker w2 --context 5 --checked x --tier gpt", &[]).refused("--tier 'gpt'");
    assert_eq!(t.json(&file("T1", "CLAIM.json"))["worker"], "w-T1");
}

#[test]
fn token_prints_the_token_again_for_the_holder_only() {
    let t = multi("token-again");
    let tok = held(&t, "T1", "src/a");
    let r = at(&t, T1, "token T1 --worker", &["W-t1"]);
    assert_eq!(token(r.ok()), tok);
    at(&t, T3, "token T1 --worker", &["w-T1"]).ok().has("EXPIRED");
    at(&t, T1, "token T1 --worker", &["other"]).refused("not by other");
    at(&t, T1, "token T1", &[]).refused("--worker is missing");
    new(&t, "T2", &["src/b"], &[]);
    at(&t, T1, "token T2 --worker", &["w-T2"]).refused("nobody holds a token");
    at(&t, T1, "release T1 --token", &[&tok]).ok();
    at(&t, T1, "token T1 --worker", &["w-T1"]).refused("nobody holds a token");
}

/// Any state with a holder prints the token, also one with an order for the holder (exit 4); no file changes.
#[test]
fn token_writes_nothing_and_shows_a_waiting_order() {
    let t = multi("token-order");
    let (stopped, gone) = (held(&t, "T1", "src/a"), held(&t, "T2", "src/b"));
    at(&t, T1, "stop T1 --by coord --reason later", &[]).ok();
    at(&t, T1, "cancel T2 --reason dropped", &[]).ok();
    let before = t.hash();
    let r = at(&t, T1, "token T1 --worker w-T1", &[]);
    assert_eq!((token(r.has("(STOPPED) held by w-T1").has("STOP T1: later")), r.exit), (stopped, 4));
    let r = at(&t, T1, "token T2 --worker w-T2", &[]);
    assert_eq!((token(r.has("(CANCELLED) held by w-T2").has("STOP T2: dropped")), r.exit), (gone.clone(), 4));
    assert_eq!(t.hash(), before);
    at(&t, T1, "release T2 --token", &[&gone]).ok();
    at(&t, T1, "token T2 --worker w-T2", &[]).refused("is CANCELLED; nobody holds a token");
    let tok = held(&t, "T3", "src/c");
    t.write("src/c/x", "x");
    at(&t, T1, "done T3 --file src/c/x --report ok --token", &[&tok]).ok();
    at(&t, T1, "token T3 --worker w-T3", &[]).refused("is DONE; nobody holds a token");
}

// ---------------------------------------------------------------- stop / cancel

#[test]
fn a_stop_order_blocks_done_until_release() {
    let t = multi("stop");
    new(&t, "T1", &["src"], &[]);
    at(&t, T0, "stop T1 --reason x", &[]).refused("use cancel");
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    at(&t, T0, "stop T1 --by coord --reason", &["plan changed"]).ok().has("the holder sees it at the next renew");
    at(&t, T0, "stop T1 --reason x", &[]).refused("has a stop order already");
    let r = at(&t, T1, "renew T1 --token", &[&tok]);
    assert_eq!(r.has("STOP T1: plan changed (stop by coord at 2026-12-18T03:00:00Z)").exit, 4);
    assert_eq!(t.json(&file("T1", "CLAIM.json"))["lease_until"], "2026-12-18T06:00:00Z", "renew still ran");
    t.write("src/out.txt", "x\n");
    let r = at(&t, T1, "done T1 --file src/out.txt --report x --token", &[&tok]);
    assert_eq!(r.has("STOP T1").has("REFUSED: task T1 has a stop order").exit, 4);
    assert!(!t.exists(&file("T1", "RESULT.json")));
    at(&t, T1, "status", &[]).ok().has("STOP T1: plan changed (stop)").has("1 stop order(s)");
    at(&t, T1, "release T1 --token", &[&tok]).ok().has("the stop order is handled");
    assert_eq!(history(&t, "T1"), ["CLAIM-20261218T040000Z.json", "STOP-20261218T040000Z.json"]);
    claim(&t, "T1", "w2", T1).ok();
}

#[test]
fn cancel_is_final() {
    let t = multi("cancel");
    let tok = held(&t, "T1", "src");
    at(&t, T1, "cancel T1", &[]).refused("--reason is missing");
    at(&t, T1, "cancel T1 --reason dropped", &[]).ok();
    at(&t, T1, "list", &[]).has("CANCELLED 1");
    at(&t, T1, "cancel T1 --reason dropped", &[]).refused("nothing to cancel");
    for now in [T1, T9] {
        claim(&t, "T1", "w9", now).refused("cancel order");
        at(&t, now, "takeover T1 --worker w9 --context 1 --checked x", &[]).refused("CANCELLED");
    }
    at(&t, T1, "release T1 --token", &[&tok]).ok();
    claim(&t, "T1", "w9", T1).refused("cancel order");
    at(&t, T1, "takeover T1 --worker w9 --context 1 --checked x", &[]).refused("CANCELLED");
    at(&t, T1, "list", &[]).has("CANCELLED 1");
}

#[test]
fn the_holder_of_a_cancelled_task_writes_a_note_and_releases_it() {
    let t = multi("cancel-note");
    let tok = held(&t, "T1", "src");
    at(&t, T1, "cancel T1 --by coord --reason dropped", &[]).ok();
    at(&t, T1, "renew T1 --token", &[&tok]).refused("is CANCELLED.*note.*release");
    at(&t, T1, "note T1 --text x --token no", &[]).refused("wrong token");
    let r = at(&t, T1, "note T1 --token", &[&tok, "--text", "half done in src/a.py"]);
    assert_eq!(r.has("STOP T1: dropped (cancel by coord at 2026-12-18T04:00:00Z)").exit, 4);
    let c = t.json(&file("T1", "CLAIM.json"));
    assert_eq!(c["notes"][0]["text"], "half done in src/a.py");
    assert_eq!(c["lease_until"], "2026-12-18T05:00:00Z", "a cancelled task is not held longer");
    let stop = t.read(&file("T1", "STOP.json"));
    at(&t, T1, "release T1 --token", &[&tok]).ok().has("stays CANCELLED").lacks("OPEN");
    assert_eq!(t.read(&file("T1", "STOP.json")), stop);
    assert_eq!(history(&t, "T1"), ["CLAIM-20261218T040000Z.json"]);
}

#[test]
fn a_cancelled_task_keeps_its_write_set_until_release_or_the_end_of_the_lease() {
    let t = multi("cancel-set");
    let tok = held(&t, "T1", "src/a.py");
    new(&t, "T2", &["src"], &[]);
    new(&t, "T3", &["docs"], &[]);
    at(&t, T1, "cancel T1 --reason x", &[]).ok();
    claim(&t, "T2", "w2", T1).refused(r"overlaps 'src/a.py' of task T1 \(CANCELLED by w-T1\)");
    claim(&t, "T3", "w-T1", T1).ok(); // only the write set is kept, not the place of the worker
    at(&t, T1, "release T1 --token", &[&tok]).ok();
    claim(&t, "T2", "w2", T1).ok();

    let t = multi("cancel-lease");
    held(&t, "T1", "src/a.py");
    new(&t, "T2", &["src"], &[]);
    at(&t, T1, "cancel T1 --reason x", &[]).ok();
    claim(&t, "T2", "w2", T3).ok();

    let t = multi("cancel-open");
    new(&t, "T1", &["src/a.py"], &[]);
    new(&t, "T2", &["src"], &[]);
    at(&t, T0, "cancel T1 --reason x", &[]).ok();
    claim(&t, "T2", "w2", T0).ok();
}

// ---------------------------------------------------------------- done

#[test]
fn done_checks_files_report_and_choices() {
    let t = multi("done");
    let tok = held(&t, "T1", "src");
    t.write("src/a.py", "print(1)\n");
    t.write("other/b.py", "print(2)\n");
    let done = |more: &[&str]| at(&t, T1, &format!("done T1 --token {tok}"), more);
    done(&["--report", "x"]).refused("--file is missing");
    done(&["--file", "src/a.py"]).refused("--report is missing");
    done(&["--file", "other/b.py", "--report", "x"]).refused("outside the write set");
    done(&["--file", "src/none.py", "--report", "x"]).refused("not found");
    done(&["--file", "src/a.py", "--report", "a\nb\nc"]).refused("more than 2 lines");
    let ok = ["--file", "src/a.py", "--report", "built a\n12/12 tests"];
    for (choice, why) in
        [("kept the old name | fewer changes", "missing: undo"), ("a | b | c | d", r"one '\|' too many")]
    {
        done(&[&ok[..], &["--choice", choice]].concat()).refused(why);
    }
    done(&[&ok[..], &["--choice", "a | b | c", "--choice", "choice-1: a | b | c"]].concat())
        .refused("CHOICE-1 given twice");
    let choices = [
        "--choice",
        "kept the old name | fewer changes | rename in a later task",
        "--choice",
        "CHOICE-7: no cache | simpler | add one",
    ];
    done(&[&ok[..], &choices].concat()).ok().has(r"OK: task T1 DONE (1 file(s), check none, 2 choice(s)).");
    let res = t.json(&file("T1", "RESULT.json"));
    let sum = core::sha256_text("print(1)\n");
    assert_eq!(res["files"], Value::from(vec![obj! {"path" => "src/a.py", "sha256" => sum}]));
    assert_eq!([&res["choices"][0]["id"], &res["choices"][1]["id"]], ["CHOICE-1", "CHOICE-7"]);
    assert_eq!([&res["check"], &res["report"]], ["none", "built a\n12/12 tests"]);
    done(&ok).refused("DONE already");
    at(&t, T1, "release T1 --token", &[&tok]).refused("is DONE");
    assert_eq!(t.read(".workflow/log/models.jsonl").lines().count(), 2);
    claim(&t, "T1", "w2", T1).refused("is DONE");
}

/// A receipt of a check script: `files` with the SHA-256 they have now.
fn light(t: &Tree, files: &[&str]) -> Value {
    let row = |f: &&str| obj! {"path" => *f, "sha256" => core::sha256_file(&t.p(f)).unwrap()};
    obj! {"result" => "PASS", "command" => "q-check src", "files" => files.iter().map(row).collect::<Vec<_>>()}
}

#[test]
fn done_needs_a_receipt_of_the_files_it_hands_in() {
    let t = multi("receipt");
    new(&t, "T1", &["src"], &["--check-level", "full"]);
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    t.write("src/a.py", "print(1)\n");
    t.write("src/b.py", "print(2)\n");
    let done = |more: &[&str]| {
        at(&t, T1, &format!("done T1 --token {tok} --file src/a.py --file ./src/b.py --report x"), more)
    };
    let with = |data: &Value| {
        t.write("r.json", &core::to_json(data));
        done(&["--check", "r.json"])
    };
    done(&[]).refused("check_level full: give --check");
    done(&["--check", "none.json"]).refused("receipt not found");
    done(&["--check", "../r.json"]).refused("plain path relative to the project root");
    t.write("r.json", "PASS");
    done(&["--check", "r.json"]).refused("not a JSON receipt");
    with(&obj! {"result" => "FAIL"}).refused("result is 'FAIL', not PASS / OK");
    // written by hand, or by a gate that did not list its files yet
    with(&obj! {"result" => "PASS"}).refused("names no files.*q flow gate");
    with(&obj! {"result" => "PASS", "manifest_digest" => "0".repeat(64)}).refused("names no files.*q flow gate");
    let good = light(&t, &["src/a.py", "src/b.py"]);
    for (key, value, why) in [
        ("command", Value::from(" "), "'command' is missing"),
        ("files", Value::from("src/a.py"), "names no files"),
        ("files", Value::from(vec!["src/a.py"]), "src/a.py is not in the receipt"),
        ("manifest", Value::Null, "names no files"),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        with(&bad).refused(why);
    }
    with(&light(&t, &["src/a.py"])).refused("src/b.py is not in the receipt");
    t.write("src/b.py", "print(3)\n"); // one byte after the check
    with(&good).refused("src/b.py is not the file that was checked");
    assert!(!t.exists(&file("T1", "RESULT.json")));
    let mut upper = light(&t, &["src/a.py", "src/b.py"]);
    let sum = s(upper["files"][0].get("sha256")).to_uppercase();
    upper["files"][0]["sha256"] = sum.into();
    upper["files"][0]["path"] = r"src\a.py".into();
    with(&upper).ok().has("check r.json");
    assert_eq!(t.json(&file("T1", "RESULT.json"))["check"], "r.json");
}

#[test]
fn a_receipt_is_compared_without_a_check_level_too() {
    let t = multi("receipt-none");
    let tok = held(&t, "T1", "src");
    t.write("src/a.py", "x");
    t.write("r.json", r#"{"result": "PASS"}"#);
    at(&t, T1, "done T1 --file src/a.py --report x --check r.json --token", &[&tok]).refused("names no files");
}

/// Writes r.json: the receipt of `light` with another result.
fn receipt_with(t: &Tree, files: &[&str], result: &str) {
    let mut data = light(t, files);
    data["result"] = result.into();
    t.write("r.json", &core::to_json(&data));
}

#[test]
fn a_check_task_that_found_faults_ends_with_verdict_fail() {
    let t = multi("verdict-fail");
    new(&t, "T1", &["src"], &["--check-level", "light"]);
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    t.write("src/a.py", "print(1)\n");
    let done = |more: &[&str]| at(&t, T1, &format!("done T1 --token {tok} --file src/a.py --report x"), more);
    let fail = ["--check", "r.json", "--verdict", "fail"];
    done(&["--verdict", "maybe"]).refused("--verdict 'maybe' must be pass or fail"); // [6]
    done(&["--verdict", "fail"]).refused("check_level light: give --check"); // [4]
    receipt_with(&t, &["src/a.py"], "PASS");
    done(&fail).refused("result is 'PASS', not FAIL"); // [3]
    receipt_with(&t, &["src/a.py"], "NG");
    done(&fail).refused("result is 'NG', not FAIL"); // only the word FAIL counts
    receipt_with(&t, &["src/a.py"], "FAIL");
    done(&["--check", "r.json"]).refused("result is 'FAIL', not PASS / OK"); // [2]
    done(&["--check", "r.json", "--verdict", "pass"]).refused("result is 'FAIL', not PASS / OK");
    t.write("src/a.py", "print(2)\n"); // one byte after the check
    done(&fail).refused("src/a.py is not the file that was checked"); // [8]
    assert!(!t.exists(&file("T1", "RESULT.json")));
    receipt_with(&t, &["src/a.py"], "FAIL");
    done(&fail).ok().has("OK: task T1 DONE (1 file(s), check r.json, 0 choice(s), verdict fail)."); // [1]
    let res = t.json(&file("T1", "RESULT.json"));
    assert_eq!([&res["verdict"], &res["check"]], ["fail", "r.json"]);
    at(&t, T1, "list", &[]).ok().has("DONE 1");
    assert!(t.read(".workflow/log/tasks.log").contains("DONE 1 file(s), 0 choice(s), verdict fail"));
}

#[test]
fn verdict_fail_needs_no_receipt_without_a_check_level() {
    let t = multi("verdict-none");
    let tok = held(&t, "T1", "src");
    t.write("src/a.py", "x");
    let line = "done T1 --file src/a.py --report x --verdict FAIL --token"; // any case
    at(&t, T1, line, &[&tok]).ok().has("check none, 0 choice(s), verdict fail"); // [5]
    let res = t.json(&file("T1", "RESULT.json"));
    assert_eq!([&res["verdict"], &res["check"]], ["fail", "none"]);
}

#[test]
fn a_passed_task_has_no_verdict_in_its_result() {
    let t = multi("passed");
    for (id, more) in [("T1", &[][..]), ("T2", &["--verdict", "pass"])] {
        let tok = held(&t, id, &format!("p/{id}"));
        t.write(&format!("p/{id}/x"), "x");
        at(&t, T1, &format!("done {id} --file p/{id}/x --report ok --token {tok}"), more).ok().lacks("verdict");
        assert!(t.json(&file(id, "RESULT.json")).get("verdict").is_none(), "{id}"); // [7]
    }
    assert!(!t.read(".workflow/log/tasks.log").contains("verdict"));
}

/// The list `manifest` of receipts/gate.json: `<sha256>  <live path>`, `-` for a deleted file.
fn gate_receipt(t: &Tree, path: &str, content: &str) {
    let lines = vec![format!("-  {path}.old"), format!("{}  {path}", core::sha256_text(content))];
    let data = obj! {"manifest_digest" => "0".repeat(64), "tests" => Vec::<Value>::new(), "result" => "PASS", "manifest" => lines};
    t.write("docs/cards/001-fake/receipts/gate.json", &core::to_json(&data));
}

#[test]
fn done_takes_the_gate_receipt_of_these_files_only() {
    let t = multi("gate-receipt");
    t.card("001-fake", crate::testkit::NewCard { zones: &["src"], ..Default::default() });
    new(&t, "T1", &["src"], &["--check-level", "full", "--card", "001-fake"]);
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    let line = "done T1 --file src/a.py --report x --check docs/cards/001-fake/receipts/gate.json --token";
    t.write("src/a.py", "print(1)\n");
    gate_receipt(&t, "src/a.py", "print(0)\n"); // the gate ran before the last edit
    at(&t, T1, line, &[&tok]).refused("src/a.py is not the file that was checked");
    gate_receipt(&t, "src/b.py", "print(1)\n");
    at(&t, T1, line, &[&tok]).refused("src/a.py is not in the receipt");
    assert!(!t.exists(&file("T1", "RESULT.json")));
    gate_receipt(&t, "src/a.py", "print(1)\n");
    at(&t, T1, line, &[&tok]).ok();
}

#[test]
fn a_file_of_a_task_folder_zone_is_found_under_its_live_path() {
    let t = crate::testkit::tree("gate-zone");
    t.set_cfg(|c| c["mode"] = "multi".into());
    let zone = "2026-11/09_01-x/out/src";
    t.card("001-fake", crate::testkit::NewCard { zones: &[zone], ..Default::default() });
    new(&t, "T1", &["2026-11/09_01-x"], &["--check-level", "full", "--card", "001-fake"]);
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    t.write(&format!("{zone}/a.py"), "print(1)\n");
    t.write("2026-11/09_01-x/note.md", "x\n");
    let check = "--report x --check docs/cards/001-fake/receipts/gate.json --token";
    gate_receipt(&t, "src/a.py", "print(1)\n");
    at(&t, T1, &format!("done T1 --file 2026-11/09_01-x/note.md {check}"), &[&tok]).refused("not in the receipt");
    at(&t, T1, &format!("done T1 --file {zone}/a.py {check}"), &[&tok]).ok();
}

// ---------------------------------------------------------------- close

#[test]
fn close_ends_a_released_task_as_done() {
    let t = multi("close");
    let tok = held(&t, "T1", "src/a");
    t.write("src/a/out.txt", "x\n");
    at(&t, T1, "close T1 --reason", &["handed in"]).refused("close ends an OPEN or SUBMITTED task");
    at(&t, T1, "release T1 --token", &[&tok]).ok();
    at(&t, T1, "close T1", &[]).refused("--reason is missing");
    at(&t, T1, "close T1 --reason ok --file", &["other/out.txt"]).refused("outside the write set");
    let r = at(&t, T1, "close T1 --by lead --worker w-T1 --file src/a/out.txt --reason", &["result accepted by mail"]);
    r.ok().has("DONE (closed by lead, 1 file(s), check none)");
    let res = t.json(&file("T1", "RESULT.json"));
    assert_eq!([&res["closed_by"], &res["worker"], &res["report"]], ["lead", "w-T1", "result accepted by mail"]);
    at(&t, T1, "list", &[]).ok().has("DONE 1");
    at(&t, T1, "close T1 --reason", &["again"]).refused("is DONE");
    claim(&t, "T1", "w2", T1).refused("is DONE");
}

#[test]
fn close_without_a_receipt_says_so_when_the_task_asked_for_a_check() {
    let t = multi("close-level");
    new(&t, "T1", &["src/a"], &["--check-level", "light"]);
    at(&t, T1, "close T1 --reason", &["checked by hand"]).ok().has("NOTE: task T1 has check_level light");
    assert_eq!(t.json(&file("T1", "RESULT.json"))["check"], "closed without receipt (check_level light)");
}

#[test]
fn close_refuses_a_cancelled_task_and_archive_moves_a_closed_one() {
    let t = multi("close-end");
    new(&t, "T1", &["src/a"], &[]);
    new(&t, "T2", &["src/b"], &[]);
    at(&t, T1, "cancel T1 --reason x", &[]).ok();
    at(&t, T1, "close T1 --reason", &["done after all"]).refused("is CANCELLED");
    assert!(!t.exists(&file("T1", "RESULT.json")));
    at(&t, T1, "close T2 --reason", &["handed in"]).ok();
    at(&t, LATER, "archive --apply", &[]).ok().has("moved T2 (DONE, 15 days)");
    assert!(!t.exists(&file("T2", "TASK.json")));
}

/// --check of close is compared like the one of done; a refused close writes nothing, a held task is never closed.
#[test]
fn close_compares_a_receipt_and_leaves_a_held_task() {
    let t = multi("close-receipt");
    new(&t, "T1", &["src/a"], &["--check-level", "full"]);
    t.write("src/a/x", "1\n");
    t.write("r.json", &core::to_json(&light(&t, &["src/a/x"])));
    let close = |more: &[&str]| at(&t, T1, "close T1 --reason ok", more);
    close(&["--check", "r.json"]).refused("--check needs --file");
    close(&["--file", "src/a/none"]).refused("not found");
    close(&["--worker", "a|b"]).refused("--worker 'a|b' must be letters");
    t.write("src/a/x", "2\n");
    close(&["--file", "src/a/x", "--check", "r.json"]).refused("src/a/x is not the file that was checked");
    assert!(!t.exists(&file("T1", "RESULT.json")));
    t.write("r.json", &core::to_json(&light(&t, &["src/a/x"])));
    close(&["--file", "src/a/x", "--check", "r.json"]).ok().has("check r.json").lacks("NOTE");
    assert!(t.read(".workflow/log/tasks.log").contains("close T1 - DONE closed, 1 file(s), check r.json"));
    at(&t, T1, "status", &[]).ok().has("0 item(s) for the owner");
    let tok = held(&t, "T2", "src/b");
    // a receipt of a failed check: the option it names belongs to done, close has none
    receipt_with(&t, &["src/a/x"], "FAIL");
    new(&t, "T3", &["src/a"], &[]);
    at(&t, T1, "close T3 --reason ok --file src/a/x --check r.json", &[]).refused("ends with task done --verdict fail");
    let line = "close T2 --reason x";
    at(&t, T3, line, &[]).refused("is EXPIRED");
    at(&t, T1, "stop T2 --reason x", &[]).ok();
    at(&t, T1, line, &[]).refused("is STOPPED");
    assert!(!t.exists(&file("T2", "RESULT.json")) && t.exists(&file("T2", "CLAIM.json")));
    at(&t, T1, "release T2 --token", &[&tok]).ok();
    at(&t, T1, line, &[]).ok();
}

// ---------------------------------------------------------------- edit

const EDIT_AT: &str = "2027-03-29T15:26:37Z";

/// The name `edit` gives the old TASK.json at `now`: TASK-<compact time>.json.
fn kept_task(now: &str) -> String {
    format!("TASK-{}.json", now.replace(['-', ':'], ""))
}

#[test]
fn edit_replaces_the_write_set_and_keeps_the_old_task_file() {
    let (t, kept) = (multi("edit"), kept_task(EDIT_AT));
    new(&t, "T1", &["src/a"], &[]);
    at(&t, T0, "status --write", &[]).ok();
    let sum = |t: &Tree| s(t.json(".workflow/status.json")["tasks"][0].get("task_sha256"));
    let (before, old_sum) = (t.read(&file("T1", "TASK.json")), sum(&t));
    let r = at(&t, EDIT_AT, "edit T1 --write-set src/a --write-set docs/x --by coord --reason", &["docs too"]); // [1]
    r.ok().has(&format!("write set changed (2 path(s)); the old TASK.json is history/{kept}."));
    let meta = t.json(&file("T1", "TASK.json"));
    assert_eq!(meta["write_set"], Value::from(vec!["src/a", "docs/x"]));
    let edit = &meta["edits"][0];
    assert_eq!(edit["write_set_before"], Value::from(vec!["src/a"]));
    assert_eq!([&edit["at"], &edit["by"], &edit["reason"]], [EDIT_AT, "coord", "docs too"]);
    assert_eq!([&meta["title"], &meta["created_at"]], ["task T1", T0], "the rest of the task stays");
    assert_eq!(history(&t, "T1"), [kept.as_str()]);
    assert_eq!(t.read(&file("T1", &format!("history/{kept}"))), before);
    at(&t, EDIT_AT, "status --write", &[]).ok(); // [7]
    let new_sum = sum(&t);
    assert_ne!(new_sum, old_sum);
    assert!(t.read(".workflow/STATUS.md").contains(core::short(&new_sum)));
    // a second edit in the same second: the list is replaced, not added to; nothing in history/ is overwritten
    at(&t, EDIT_AT, "edit T1 --write-set lib --write-set ./lib/ --reason r", &[]).ok().has("(1 path(s))");
    let meta = t.json(&file("T1", "TASK.json"));
    assert_eq!(meta["write_set"], Value::from(vec!["lib"]));
    assert_eq!(meta["edits"][1]["write_set_before"], Value::from(vec!["src/a", "docs/x"]));
    assert_eq!(history(&t, "T1").len(), 2);
    assert_eq!(t.read(&file("T1", &format!("history/{kept}"))), before);
    // claim counts the new write set
    new(&t, "T2", &["src/a"], &[]);
    claim(&t, "T1", "w1", EDIT_AT).ok();
    claim(&t, "T2", "w2", EDIT_AT).ok();
}

#[test]
fn edit_of_a_held_task_needs_the_token_of_its_holder() {
    let t = multi("edit-held");
    let tok = held(&t, "T1", "src/a");
    t.write("docs/x/note.md", "x\n");
    let done = |now: &str| at(&t, now, "done T1 --file docs/x/note.md --report ok --token", &[&tok]);
    let edit = "edit T1 --write-set src/a --write-set docs/x --reason r";
    done(T1).refused("outside the write set");
    at(&t, T1, edit, &[]).refused("--token is missing"); // [3]
    at(&t, T1, edit, &["--token", &"0".repeat(32)]).refused("wrong token");
    assert!(!t.exists(&file("T1", "history")));
    at(&t, T1, edit, &["--token", &tok]).ok(); // [4]
    done(T1).ok();
    at(&t, T1, edit, &["--token", &tok]).refused("is DONE; its write set is not changed"); // [5]
    // a stop order: the edit is written, and the holder is told to stop
    let tok = held(&t, "T2", "src/b");
    at(&t, T1, "stop T2 --reason x", &[]).ok();
    let r = at(&t, T1, "edit T2 --write-set src/b/c --reason r --token", &[&tok]);
    assert_eq!(r.has("write set changed (1 path(s))").has("STOP T2: x").exit, 4);
}

#[test]
fn a_refused_edit_writes_nothing() {
    let t = multi("edit-no");
    new(&t, "T1", &["src/a"], &[]);
    held(&t, "T2", "docs");
    let before = t.read(&file("T1", "TASK.json"));
    for (line, why) in [
        ("edit T1", "missing --write-set, --reason"),
        ("edit T1 --write-set src/b", "missing --reason"),
        ("edit T1 --write-set src/*.rs --reason r", "no wildcards"), // [6]
        ("edit T1 --write-set ../up --reason r", "plain path"),
        ("edit T1 --write-set docs/x --reason r", r"'docs/x' overlaps 'docs' of task T2 \(CLAIMED by w-T2\)"), // [2]
        ("edit T9 --write-set src/b --reason r", "task T9 not found"),
    ] {
        at(&t, T1, line, &[]).refused(why);
    }
    assert_eq!(t.read(&file("T1", "TASK.json")), before);
    assert!(!t.exists(&file("T1", "history")));
    at(&t, T1, "cancel T1 --reason x", &[]).ok();
    at(&t, T1, "edit T1 --write-set src/b --reason r", &[]).refused("is CANCELLED; its write set is not changed");
    assert_eq!(t.read(&file("T1", "TASK.json")), before);
}

// ---------------------------------------------------------------- archive

const LATER: &str = "2027-01-02T04:00:00Z"; // 15 days after T1

/// Files of a folder of the project with their SHA-256.
fn sums(t: &Tree, dir: &str) -> Vec<(String, String)> {
    files_under(&t.p(dir))
        .into_iter()
        .map(|f| (f.clone(), core::sha256_file(&t.p(&format!("{dir}/{f}"))).unwrap()))
        .collect()
}

/// new, claim and done at T1; `choice` adds one choice without a verdict.
fn finished(t: &Tree, id: &str, choice: bool) {
    let tok = held(t, id, &format!("p/{id}"));
    t.write(&format!("p/{id}/x"), "x");
    let more: &[&str] = if choice { &["--choice", "a | b | c"] } else { &[] };
    at(t, T1, &format!("done {id} --file p/{id}/x --report ok --token {tok}"), more).ok();
}

#[test]
fn archive_moves_old_finished_tasks_and_nothing_else() {
    let t = multi("archive");
    finished(&t, "DONE1", false);
    finished(&t, "WAITS", true);
    new(&t, "GONE", &["g"], &[]);
    at(&t, T1, "cancel GONE --reason x", &[]).ok();
    new(&t, "OPEN1", &["o"], &[]);
    held(&t, "HELD", "h");
    held(&t, "STOPPED", "s");
    at(&t, T1, "stop STOPPED --reason x", &[]).ok();
    at(&t, T9, "archive --apply", &[]).ok().has("archive: 0 task(s)"); // 9 days: too early
    let (before, whole) = (sums(&t, ".workflow/tasks/DONE1"), t.hash());
    let r = at(&t, LATER, "archive", &[]);
    r.ok().has("would move DONE1 (DONE, 15 days)").has("would move GONE (CANCELLED, 15 days)");
    r.has("keep WAITS: CHOICE-1 waits for accept / reject").has("dry run").has("--apply");
    r.lacks("OPEN1").lacks("HELD").lacks("STOPPED");
    assert_eq!(t.hash(), whole, "a dry run writes nothing");
    let r = at(&t, LATER, "archive --apply", &[]);
    r.ok().has("moved DONE1").has("archive: 2 task(s) moved to .workflow/tasks-archive");
    assert_eq!(sums(&t, ".workflow/tasks-archive/DONE1"), before);
    assert!(!t.exists(".workflow/tasks/DONE1") && !t.exists(".workflow/tasks/GONE"));
    for id in ["WAITS", "OPEN1", "HELD", "STOPPED"] {
        assert!(t.exists(&file(id, "TASK.json")), "{id}");
    }
    let (md, json) = (t.read(".workflow/STATUS.md"), t.read(".workflow/status.json"));
    for (id, shown) in [("DONE1", false), ("GONE", false), ("WAITS", true), ("OPEN1", true)] {
        assert_eq!((md.contains(id), json.contains(id)), (shown, shown), "{id}");
    }
    assert!(t.read(".workflow/log/tasks.log").contains("archive DONE1 "));
}

#[test]
fn archive_takes_the_days_and_keeps_a_cancelled_task_that_is_still_held() {
    let t = multi("archive-days");
    let tok = held(&t, "T1", "src");
    at(&t, T1, "cancel T1 --reason x", &[]).ok();
    at(&t, T1, "archive --days 0", &[]).ok().has("keep T1: held by w-T1 until 2026-12-18T05:00:00Z");
    at(&t, T1, "release T1 --token", &[&tok]).ok();
    at(&t, T1, "archive --days 0", &[]).ok().has("would move T1");
    at(&t, T1, "archive --days 1", &[]).ok().lacks("would move");
    at(&t, T1, "archive --days -1", &[]).refused("--days must be 0 or more");
    at(&t, T1, "archive --days x", &[]).refused("invalid int value");
}

#[test]
fn an_archived_id_is_not_used_again() {
    let t = multi("archive-id");
    finished(&t, "T1", false);
    at(&t, T1, "archive --days 0 --apply", &[]).ok();
    at(&t, T1, "new T1 --title x --write-set a --done-when d", &[]).refused("task T1 is archived.*choose another ID");
    claim(&t, "T1", "w1", T1).refused(r"task T1 is archived \(.workflow/tasks-archive/T1\)");
    assert!(!t.exists(".workflow/tasks/T1"));
}

#[test]
fn a_task_that_cannot_be_archived_is_named_and_the_others_move() {
    let t = multi("archive-fail");
    finished(&t, "T1", false);
    finished(&t, "T2", false);
    t.write(".workflow/tasks-archive/T1/old.txt", "x");
    let r = at(&t, T1, "archive --days 0 --apply", &[]);
    assert_eq!(r.has("FAILED T1").has("moved T2").has("1 failed").exit, 1);
    assert!(t.exists(&file("T1", "RESULT.json")) && t.exists(".workflow/tasks-archive/T1/old.txt"));
}

#[cfg(unix)]
#[test]
fn an_archive_folder_behind_a_link_is_refused() {
    let t = multi("archive-link");
    finished(&t, "T1", false);
    let out = t.top.0.join("elsewhere");
    std::fs::create_dir_all(&out).unwrap();
    std::os::unix::fs::symlink(&out, t.p(".workflow/tasks-archive")).unwrap();
    at(&t, T1, "archive --days 0 --apply", &[]).refused("is a link");
    assert!(t.exists(&file("T1", "TASK.json")) && files_under(&out).is_empty());
}

#[test]
fn a_long_status_file_gives_one_note() {
    let t = multi("status-long");
    new(&t, "T1", &["a"], &[]);
    at(&t, T1, "status --write", &[]).ok().lacks("NOTE");
    t.set_cfg(|c| c["limits"]["start_file_kb"] = 0.1.into());
    let r = at(&t, T1, "status --write", &[]);
    r.ok().matches(r"NOTE: .workflow/STATUS.md is \d+\.\d KB, over limits.start_file_kb \(0.1\).*q flow task archive");
    assert_eq!(r.out.matches("NOTE").count(), 1);
    at(&t, T1, "archive --apply", &[]).ok().has("NOTE");
    at(&t, T1, "status", &[]).ok().lacks("NOTE");
    t.set_cfg(|c| c["limits"]["start_file_kb"] = 0.into());
    at(&t, T1, "status --write", &[]).refused("limits.start_file_kb must be a positive number");
}

// ---------------------------------------------------------------- status

#[test]
fn status_files_show_waiting_choices_and_old_tasks() {
    let t = multi("status");
    t.set_cfg(|c| c["report"]["max_waiting_items"] = 2.into());
    for n in 1..5 {
        new(&t, &format!("T{n}"), &[&format!("p{n}")], &[]);
    }
    let tok = token(claim(&t, "T1", "w1", T0).ok());
    t.write("p1/x", "x");
    let choices = ["--choice", "a | b | c", "--choice", "d | e | f"];
    at(&t, T1, &format!("done T1 --file p1/x --report ok --token {tok}"), &choices).ok();
    let row = obj! {"choice" => "CHOICE-1", "verdict" => "accept", "by" => "coord", "at" => T1};
    let made = obj! {"task" => "T1", "decisions" => vec![row]};
    t.write(&file("T1", "DECISIONS.json"), &core::to_json(&made));
    claim(&t, "T2", "w2", T0).ok();
    let r = at(&t, T9, "status --write", &[]);
    r.ok().has("#1 T1 CHOICE-2: accept or reject - d").has("#2 T2: lease over since");
    r.has("status: 4 task(s) (OPEN 2, EXPIRED 1, DONE 1), 0 stop order(s), 2 item(s) for the owner - wrote ");
    let data = t.json(".workflow/status.json");
    assert_eq!(data["generated_at"], T9);
    assert_eq!([&data["decisions"][0]["verdict"], &data["decisions"][1]["verdict"]], ["accept", ""]);
    let old: Vec<String> = items(&data, "old").iter().map(|o| s(o.get("task"))).collect();
    assert_eq!(old, ["T2", "T3", "T4"]);
    assert_eq!(data["tasks"][0]["task_sha256"].as_str().unwrap().len(), 64);
    let md = t.read(".workflow/STATUS.md");
    for part in ["do not edit", "| T1 | CHOICE-1 | a | b | c | accept |", "- #2 T2: lease over", "- T3 (OPEN, 10 days)"]
    {
        assert!(md.contains(part), "{part}: {md}");
    }
}

// ---------------------------------------------------------------- command line

#[test]
fn help_and_wrong_words() {
    let t = multi("words");
    for line in ["task --help", "task claim -h"] {
        t.cmd(line, &[]).ok().has("usage: q flow task <command>");
    }
    assert_eq!(t.cmd("task", &[]).has("usage: q flow task").exit, 1);
    t.cmd("task fly", &[]).refused(r"invalid choice: 'fly' \(choose from 'new', 'list'.*\(q flow task --help\)");
    t.cmd("task --open", &[]).refused("give a task command");
    t.cmd("task list extra", &[]).refused("unrecognized arguments: extra");
    t.cmd("task claim", &["--worker", "w", "--context", "1"]).refused("the task ID is missing");
}

// ---------------------------------------------------------------- submit / resume

/// T1 with the write set src/a, claimed at T0 by w-T1 and handed in at T1 with one file; the token.
#[track_caller]
fn handed_in(t: &Tree, more: &[&str]) -> String {
    new(t, "T1", &["src/a"], more);
    let tok = token(claim(t, "T1", "w-T1", T0).ok());
    t.write("src/a/out.txt", "x\n");
    at(t, T1, "submit T1 --file src/a/out.txt --report r --token", &[&tok]).ok();
    tok
}

#[test]
fn submit_writes_the_files_or_nothing() {
    let t = multi("submit");
    let tok = held(&t, "T1", "src/a");
    t.write("src/a/out.txt", "x\n");
    let submit = |more: &[&str]| at(&t, T1, "submit T1 --token", &[&[tok.as_str()][..], more].concat());
    submit(&["--file", "src/a/out.txt"]).refused("--report is missing");
    submit(&["--report", "r"]).refused("--file is missing");
    submit(&["--report", "r", "--file", "src/a/none.txt"]).refused("not found");
    submit(&["--report", "r", "--file", "other/x"]).refused("outside the write set"); // [10]
    let zeros = "0".repeat(32);
    at(&t, T1, "submit T1 --file src/a/out.txt --report r --token", &[&zeros]).refused("wrong token"); // [10]
    assert!(!t.exists(&file("T1", "SUBMIT.json")));
    at(&t, T1, "resume T1 --token", &[&tok]).refused("is CLAIMED; only a SUBMITTED task is resumed");
    submit(&["--report", "r", "--file", "src/a/out.txt"]).ok().has("OK: task T1 SUBMITTED (1 file(s))"); // [1]
    let data = t.json(&file("T1", "SUBMIT.json"));
    let row = obj! {"path" => "src/a/out.txt", "sha256" => core::sha256_text("x\n")};
    assert_eq!(data["files"], Value::from(vec![row]));
    assert_eq!([&data["worker"], &data["submitted_at"], &data["report"]], ["w-T1", T1, "r"]);
    at(&t, T1, "list", &[]).ok().has("SUBMITTED 1").lacks("lease"); // [1]
    submit(&["--report", "r", "--file", "src/a/out.txt"]).refused("is SUBMITTED; only a held task is handed in");
}

#[test]
fn a_submitted_task_keeps_the_write_set_and_frees_the_worker() {
    let t = multi("submit-place");
    t.set_cfg(|c| c["tasks"]["max_active_total"] = 1.into());
    let tok = handed_in(&t, &[]);
    new(&t, "T2", &["src/b"], &[]);
    new(&t, "T3", &["src/a/deep"], &[]);
    claim(&t, "T3", "w3", T1).refused(r"overlaps 'src/a' of task T1 \(SUBMITTED by w-T1\)"); // [3]
    let other = token(claim(&t, "T2", "w-T1", T1).ok()); // [2] neither the worker's place nor the total is used
    // resume counts the limits again: the worker holds T2 now
    at(&t, T1, "resume T1 --token", &[&tok]).refused("already holds T2"); // [6]
    assert!(t.exists(&file("T1", "SUBMIT.json")));
    t.write("src/b/x", "x");
    at(&t, T1, "done T2 --file src/b/x --report ok --token", &[&other]).ok();
    at(&t, T1, "resume T1 --token", &[&"0".repeat(32)]).refused("wrong token");
    at(&t, T1, "resume T1 --token", &[&tok]).ok().has("resumed, lease until 2026-12-18T06:00:00Z"); // [6]
    assert_eq!(t.json(&file("T1", "CLAIM.json"))["lease_until"], "2026-12-18T06:00:00Z");
    assert_eq!(history(&t, "T1"), ["SUBMIT-20261218T040000Z.json"]);
    at(&t, T1, "list", &[]).ok().has("(OPEN 1, CLAIMED 1, DONE 1)");
    // handed in once more after the fix
    at(&t, T1, "submit T1 --file src/a/out.txt --report again --token", &[&tok]).ok();
}

#[test]
fn a_submitted_task_has_no_lease() {
    let t = multi("submit-lease");
    let tok = handed_in(&t, &[]);
    at(&t, T1, "renew T1 --token", &[&tok]).refused("is SUBMITTED; nothing to renew");
    let no_lease = "is SUBMITTED, no lease runs";
    at(&t, T1, "note T1 --text waiting --token", &[&tok]).ok().has("note written").has(no_lease).lacks("until");
    assert!(t.read(".workflow/log/tasks.log").contains("note T1 w-T1 SUBMITTED, no lease"));
    at(&t, T1, "token T1 --worker w-T1", &[]).ok().has("(SUBMITTED) held by w-T1, no lease runs. TOKEN ").lacks("until");
    let c = t.json(&file("T1", "CLAIM.json"));
    assert_eq!([&c["notes"][0]["text"], &c["lease_until"]], ["waiting", "2026-12-18T05:00:00Z"]);
    at(&t, T3, "list", &[]).ok().has("SUBMITTED 1").lacks("EXPIRED"); // [4]
    let take = "takeover T1 --worker w9 --context 5 --checked files";
    at(&t, T3, take, &[]).refused("was handed in by w-T1 and waits for a check"); // [4]
    at(&t, T3, "edit T1 --write-set src --reason r", &[]).refused("--token is missing");
    // a stop order of the coordinating session, after the old lease: still not taken over
    at(&t, T3, "stop T1 --by coord --reason", &["check failed"]).ok(); // [7]
    at(&t, T3, take, &[]).refused("was handed in by w-T1 and has a stop order: it is not taken over");
    let r = at(&t, T3, "done T1 --file src/a/out.txt --report x --token", &[&tok]);
    assert_eq!(r.has("STOP T1: check failed").exit, 4);
    let r = at(&t, T3, "note T1 --text seen --token", &[&tok]);
    assert_eq!(r.has("STOP T1: check failed (stop by coord at 2026-12-18T06:00:01Z)").exit, 4); // [7]
}

#[test]
fn a_submitted_task_ends_with_done_and_its_receipt() {
    let t = multi("submit-done");
    let tok = handed_in(&t, &["--check-level", "light"]);
    t.write("r.json", &core::to_json(&light(&t, &["src/a/out.txt"])));
    let line = "done T1 --file src/a/out.txt --report ok --token";
    at(&t, T3, line, &[&tok]).refused("check_level light: give --check");
    at(&t, T3, line, &[&tok, "--check", "r.json"]).ok().has("DONE (1 file(s), check r.json"); // [5] after the old lease
    assert!(t.exists(&file("T1", "SUBMIT.json")), "it stays as a record");
    at(&t, T3, "list", &[]).ok().has("(DONE 1)");
    at(&t, T3, "resume T1 --token", &[&tok]).refused("is DONE; only a SUBMITTED task is resumed");
    at(&t, T3, "takeover T1 --worker w9 --context 5 --checked x", &[]).refused("is DONE; only an EXPIRED task");
}

#[test]
fn a_submitted_task_ends_with_close_or_goes_back_with_release() {
    let t = multi("submit-close");
    handed_in(&t, &[]);
    let r = at(&t, T1, "close T1 --by lead --reason", &["checked by hand"]); // [9]
    r.ok().has("DONE (closed by lead, 1 file(s), check none)");
    let res = t.json(&file("T1", "RESULT.json"));
    assert_eq!(res["files"], t.json(&file("T1", "SUBMIT.json"))["files"]);
    assert_eq!([&res["worker"], &res["closed_by"]], ["w-T1", "lead"]);

    let t = multi("submit-release");
    let tok = handed_in(&t, &[]);
    at(&t, T1, "release T1 --token", &[&tok]).ok().has("OPEN again"); // [8]
    assert_eq!(history(&t, "T1"), ["CLAIM-20261218T040000Z.json", "SUBMIT-20261218T040000Z.json"]);
    assert!(!t.exists(&file("T1", "SUBMIT.json")));
    claim(&t, "T1", "w2", T1).ok();
    at(&t, T1, "list", &[]).ok().has("(CLAIMED 1)");
}

#[test]
fn status_names_a_submitted_task_for_the_owner() {
    let t = multi("submit-status");
    handed_in(&t, &[]);
    let r = at(&t, T1, "status --write", &[]); // [11]
    r.ok().has("#1 T1: handed in by w-T1 at 2026-12-18T04:00:00Z - check it, then done (holder) or close");
    r.has("status: 1 task(s) (SUBMITTED 1), 0 stop order(s), 1 item(s) for the owner");
    let data = t.json(".workflow/status.json");
    assert_eq!(data["tasks"][0]["state"], "SUBMITTED");
    assert!(data["tasks"][0]["lease_left_min"].is_null() && items(&data, "old").is_empty());
    let md = t.read(".workflow/STATUS.md");
    assert!(md.contains("| T1 | SUBMITTED | w-T1 | - |") && md.contains("- #1 T1: handed in by w-T1"), "{md}");
    at(&t, T9, "status --write", &[]).ok(); // [12] counted from the hand-in, not from the claim
    let md = t.read(".workflow/STATUS.md");
    assert!(md.contains("- T1 (SUBMITTED, 9 days)"), "{md}");
    at(&t, T9, "archive --days 0", &[]).ok().lacks("T1");
}

/// A task handed in and then stopped is not taken over; every way out that the refusal names works in that state.
#[test]
fn the_refused_takeover_of_a_stopped_submitted_task_names_what_works() {
    let take = "takeover T1 --worker w9 --context 5 --checked files";
    let stopped = |tag: &str| {
        let t = multi(tag);
        let tok = handed_in(&t, &[]);
        at(&t, T1, "stop T1 --reason failed", &[]).ok();
        let r = at(&t, T3, take, &[]);
        r.has("q flow task token T1 --worker \"w-T1\"").has("q flow task release T1 --token <T>");
        r.has("q flow task cancel T1 --reason <t>").lacks("close");
        (t, tok)
    };
    let (t, tok) = stopped("submit-stop-out");
    assert_eq!(token(&at(&t, T3, "token T1 --worker", &["w-T1"])), tok);
    at(&t, T3, "release T1 --token", &[&tok]).ok().has("OPEN again; the stop order is handled");
    claim(&t, "T1", "w9", T3).ok();
    let (t, _) = stopped("submit-stop-cancel");
    at(&t, T3, "cancel T1 --reason dropped", &[]).ok();
    at(&t, T3, "list", &[]).ok().has("(CANCELLED 1)");
}

/// Orders on a submitted task: the holder sees them at resume, note, done; release takes both files to history/.
#[test]
fn stop_and_cancel_reach_the_holder_of_a_submitted_task() {
    let t = multi("submit-stop");
    let tok = handed_in(&t, &[]);
    at(&t, T1, "stop T1 --reason later", &[]).ok();
    let r = at(&t, T1, "resume T1 --token", &[&tok]);
    assert_eq!(r.has("resumed, lease until").has("STOP T1: later").exit, 4);
    let r = at(&t, T1, "submit T1 --file src/a/out.txt --report r --token", &[&tok]);
    assert_eq!(r.has("REFUSED: task T1 has a stop order").exit, 4);
    assert!(!t.exists(&file("T1", "SUBMIT.json")));

    let t = multi("submit-cancel");
    let tok = handed_in(&t, &[]);
    new(&t, "T2", &["src"], &[]);
    at(&t, T1, "cancel T1 --reason dropped", &[]).ok();
    at(&t, T1, "resume T1 --token", &[&tok]).refused("is CANCELLED; write a note, then release it");
    claim(&t, "T2", "w2", T1).refused(r"overlaps 'src/a' of task T1 \(CANCELLED by w-T1\)");
    at(&t, T1, "release T1 --token", &[&tok]).ok().has("stays CANCELLED");
    assert_eq!(history(&t, "T1"), ["CLAIM-20261218T040000Z.json", "SUBMIT-20261218T040000Z.json"]);
    claim(&t, "T2", "w2", T1).ok();
}

/// The old token is what done and resume need, so `token` prints it here too; close takes other files and a worker.
#[test]
fn token_edit_and_close_of_a_submitted_task() {
    let t = multi("submit-more");
    let tok = handed_in(&t, &["--check-level", "light"]);
    assert_eq!(token(at(&t, T3, "token T1 --worker w-T1", &[]).ok().has("(SUBMITTED)")), tok);
    at(&t, T1, "edit T1 --write-set src/a --write-set docs --reason r --token", &[&tok]).ok();
    t.write("docs/x", "x");
    at(&t, T1, "close T1 --reason ok --file docs/none", &[]).refused("not found");
    let r = at(&t, T1, "close T1 --reason ok --worker other --file docs/x", &[]);
    r.ok().has("NOTE: task T1 has check_level light; no receipt was given");
    let res = t.json(&file("T1", "RESULT.json"));
    assert_eq!([&res["worker"], &res["files"][0]["path"]], ["other", "docs/x"]);
    // the holder can hand in after the end of the lease as long as nobody took the task over
    let tok = held(&t, "T2", "src/b");
    t.write("src/b/x", "x");
    at(&t, T3, "submit T2 --file src/b/x --report r --token", &[&tok]).ok().has("SUBMITTED");
}
