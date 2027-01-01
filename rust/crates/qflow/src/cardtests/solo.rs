//! test_cards_solo.py: mode solo: role SOLO, tickets to the own role, in-place zones, independent review
//! (--agent 'subagent:<model>'), release --as SOLO with every refusal shown first, release.apply (task-folder zones),
//! paths.tasks, retro cards. `solo_tree` is the example config as shipped; the gate runs on the fake hosts.

use crate::testkit::{
    C, Hand, NewCard, Ran, Ready, TEST_OK, Tree, handoff, json, receipt, release_tree, solo_tree, tree,
};
use qlib::pyjson::Value;

const REL: &str = "release 001-fake --if-safe --as SOLO";
const DRY: &str = "release 001-fake --if-safe --as SOLO --dry-run";
const RELEASED: &str = "docs/cards/001-fake/receipts/release.json";
const CARD: &str = "docs/cards/001-fake/CARD.md";
const BASELINE: &str = "manifest 001-fake --baseline --as SOLO";
const TO_REVIEW: &str = "ticket send 001-fake --as SOLO --to REVIEW --phase REVIEW";
const ACCEPT: &str = "ticket accept 001-fake --as SOLO";
const VERDICT: &str =
    "ticket done 001-fake --as SOLO --agent subagent:test-model --report receipts/review-01.md --note";
const APPROVE_MD: &str = "owner 13/11 16:30: \"ok change the rules file\" -> approves CLAUDE.md";

#[track_caller]
fn fails(t: &Tree, line: &str, pattern: &str) -> Ran {
    let r = t.cmd(line, &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.matches(pattern);
    r
}

#[track_caller]
fn safe(t: &Tree) -> Ran {
    let r = t.cmd(DRY, &[]);
    r.ok().has("DRY RUN: all checks pass");
    r
}

/// How far `solo_card` goes.
#[derive(PartialEq, PartialOrd)]
enum Until {
    Gate,
    Sent,
    Review,
}

/// A solo card (in-place zone src/app) made with the real commands. With CLAUDE.md in the zones, that file changes.
fn solo_card(tag: &str, until: Until, card: NewCard) -> Tree {
    let t = solo_tree(tag);
    t.card(C, card);
    t.write("src/app/a.txt", "v1");
    let rules = card.zones.contains(&"CLAUDE.md");
    if rules {
        std::fs::remove_dir_all(t.p("CLAUDE.md")).unwrap();
        t.write("CLAUDE.md", "rules v1"); // a one-file zone
    }
    t.cmd(BASELINE, &[]).ok();
    t.write("src/app/a.txt", "v2");
    t.write("src/app/b.txt", "new");
    t.write("src/app/tests/test_ok.py", TEST_OK);
    if rules {
        t.write("CLAUDE.md", "rules v2");
    }
    t.gate("SOLO").ok();
    if until >= Until::Sent {
        t.cmd(TO_REVIEW, &[]).ok();
    }
    if until >= Until::Review {
        t.cmd(ACCEPT, &[]).ok();
        t.cmd(VERDICT, &["PASS no findings"]).ok();
    }
    t
}

fn app() -> NewCard<'static> {
    NewCard { zones: &["src/app"], ..NewCard::default() }
}

fn with_rules<'a>(protected: &'a [&'a str], decisions: &'a [&'a str]) -> NewCard<'a> {
    NewCard { zones: &["src/app", "CLAUDE.md"], protected, decisions, ..NewCard::default() }
}

fn add_decision(t: &Tree, line: &str) {
    t.write(CARD, &t.read(CARD).replace("## Decisions\n", &format!("## Decisions\n- {line}\n")));
}

/// The files of the zone, without the card.
fn src(t: &Tree) -> Vec<(String, String)> {
    t.hash().into_iter().filter(|(f, _)| f.starts_with("src/")).collect()
}

#[test]
fn whole_solo_flow() {
    let t = solo_tree("solo-flow");
    t.card(C, app());
    t.write("src/app/a.txt", "v1");
    t.cmd(BASELINE, &[]).ok();
    let base = t.read("docs/cards/001-fake/baseline.manifest");
    let line = qlib::re::Re::new(r"^[0-9a-f]{64}  src/app/a\.txt\n?$", 0).unwrap();
    assert!(line.fullmatch(&base).is_some(), "{base}");
    let other = solo_tree("solo-base-build");
    other.card(C, app());
    // --as BUILD in mode solo keeps the turn rule
    fails(&other, "manifest 001-fake --baseline --as BUILD", "baseline is written by the turn holder");
    for (rel, text) in [
        ("a.txt", "v2"),
        ("b.txt", "new"),
        ("tests/test_ok.py", TEST_OK),
        ("__pycache__/x.pyc", "cache"),
        ("node_modules/dep/index.js", "dep"),
    ] {
        t.write(&format!("src/app/{rel}"), text);
    }
    let r = t.cmd("manifest 001-fake", &[]);
    r.ok().has("entries: 3 (added 2, changed 1, removed 0)").matches("src/app . src/app");
    r.lacks("__pycache__").lacks("node_modules");
    let r = t.cmd("checkpoint 001-fake --as SOLO --done baseline --doing build --next gate --check -", &[]);
    r.ok().has("OK: log.md + 1 line");
    let r = t.cmd("ticket send 001-fake --as SOLO --to SOLO --phase BUILD --note", &["build it"]);
    r.ok().matches(r"OK: H-01 written \(SOLO . SOLO, BUILD, SENT").lacks("[TICKET").lacks("Ring");
    t.cmd(ACCEPT, &[]).ok();
    t.cmd("ticket done 001-fake --as SOLO --note built", &[]).ok();
    assert_eq!(t.json(&handoff(C, 1))["state"], "DONE");
    t.cmd("intake 001-fake", &[]).has("Next: review start 001-fake --as SOLO");
    t.gate("SOLO").ok();
    let g = t.json(&receipt(C));
    assert_eq!((&g["by"], &g["tests"][0]["host"]), (&"SOLO".into(), &"python".into()));
    assert_eq!((g["tests"].as_array().unwrap().len(), g["tests_sha256"].as_str().unwrap().len()), (1, 64));
    let digest = t.digest(C);
    t.cmd(TO_REVIEW, &[]).ok().has("independent read-only sub-agent");
    assert_eq!(t.json(&handoff(C, 2))["manifest_digest"], *digest);
    t.cmd(ACCEPT, &[]).ok();
    let need = "mode solo: a REVIEW verdict is recorded with --agent 'subagent:<model>'";
    for by in ["--as SOLO", "--as SOLO --agent myself", "--as REVIEW"] {
        let r = t.cmd(&format!("ticket done 001-fake {by} --note"), &["PASS looks fine"]);
        assert_eq!(r.exit, 1, "{by}: {}", r.out);
        r.has(need);
        assert_eq!(t.json(&handoff(C, 2))["state"], "ACCEPTED");
    }
    t.cmd(VERDICT, &["PASS no findings"]).ok().has("logged, not proven");
    let two = t.json(&handoff(C, 2));
    let last = two["history"].as_array().unwrap().last().unwrap();
    assert_eq!((&two["state"], &last["agent"]), (&"DONE".into(), &"subagent:test-model".into()));
    assert!(last["note"].as_str().unwrap().starts_with("PASS"));
    let r = t.cmd("intake 001-fake", &[]);
    r.has("Release dry-run: SAFE").has("Next: release 001-fake --if-safe --as SOLO");
    // the release itself
    fails(&t, "release 001-fake --if-safe --as LEAD", "mode solo: release is --as SOLO");
    assert!(t.read(CARD).contains("state: BUILDING"));
    fails(&t, "release 001-fake --as SOLO", "no release without --if-safe");
    let before = src(&t);
    safe(&t).has("review H-02 by subagent:test-model (logged, not proven)");
    assert!(!t.exists(RELEASED));
    let r = t.cmd(REL, &[]);
    r.ok().has("OK: 001-fake RELEASED").has("in-place zones: nothing to copy");
    let card = Ran { exit: 0, out: t.read(CARD) };
    card.has("state: RELEASED");
    card.matches(r"RELEASED . SOLO \(release --if-safe, manifest [0-9a-f]{12}; --as SOLO logged, not proven\)");
    assert_eq!(src(&t), before, "in-place: nothing copied");
    let done = t.json(RELEASED);
    for (key, want) in [
        ("mode", Value::from("solo")),
        ("zones_mode", "in-place".into()),
        ("applied", false.into()),
        ("result", "PASS".into()),
        ("manifest_digest", digest.into()),
        ("review", "H-02 subagent:test-model".into()),
        ("policy_sha256", g["policy_sha256"].clone()),
    ] {
        assert_eq!(done[key], want, "{key}");
    }
    let keys: Vec<&str> = done.as_object().unwrap().keys().map(String::as_str).collect();
    let want = "card manifest_digest policy_sha256 mode zones_mode review applied files not_deleted result by at";
    assert_eq!(keys.join(" "), want);
    r.has(&format!("policy {}", &g["policy_sha256"].as_str().unwrap()[..12]));
    fails(&t, REL, "card is RELEASED");
    assert!(t.read("docs/process/PROGRESS.md").contains("| 001-fake | RELEASED |"));
}

#[test]
fn release_refusals() {
    let t = solo_card("solo-nogate", Until::Review, app());
    t.remove(&receipt(C));
    fails(&t, DRY, "gate receipt missing");
    t.gate("SOLO").ok();
    safe(&t);
    t.write(&receipt(C), &t.read(&receipt(C)).replace(r#""result": "PASS","#, r#""result": "FAIL","#));
    fails(&t, DRY, "gate result is 'FAIL'");
    let t = solo_card("solo-outdated", Until::Review, app());
    t.write("src/app/b.txt", "changed after the gate");
    fails(&t, DRY, "gate receipt OUTDATED").matches(r"reviewed manifest [0-9a-f]{12} != current");
    t.write("src/app/b.txt", "new");
    safe(&t);
}

#[test]
fn independent_review_is_required() {
    let t = solo_card("solo-selfreview", Until::Gate, app());
    let digest = t.digest(C);
    let review =
        |agent| t.ticket(C, 1, "SOLO", "REVIEW", "REVIEW", "DONE", Hand { digest: &digest, agent, ..Hand::default() });
    for agent in ["", "the-same-session"] {
        review(agent);
        fails(&t, DRY, "mode solo: no independent review");
    }
    add_decision(&t, "owner 13/11 16:30: \"skip the review\" -> waives review");
    fails(&t, DRY, "review waiver not allowed: H-01 is a REVIEW ticket DONE");
    review("subagent:test-model");
    safe(&t);
}

#[test]
fn waiver_and_open_review() {
    let t = solo_card("solo-noreview", Until::Gate, app());
    fails(&t, DRY, "no REVIEW ticket DONE");
    add_decision(&t, "owner 13/11 16:30: \"small change, no review\" -> waives review");
    safe(&t).has("review: waived by owner");
    t.write(CARD, &t.read(CARD).replace("- owner 13/11 16:30", "- somebody 13/11 16:30"));
    fails(&t, DRY, "no REVIEW ticket DONE");
    let t = solo_card("solo-fail", Until::Sent, app());
    fails(&t, DRY, "H-01 is open with REVIEW");
    t.cmd(ACCEPT, &[]).ok();
    t.cmd(VERDICT, &["FAIL one finding"]).ok();
    fails(&t, DRY, "REVIEW verdict is 'FAIL'");
    t.cmd("intake 001-fake", &[]).has("Next: fix the findings of H-01");
}

#[test]
fn protected_file_in_a_solo_card() {
    let md = &["CLAUDE.md"];
    let t = solo_card("solo-prot1", Until::Review, with_rules(&[], &[]));
    fails(&t, DRY, r"protected path changed but not in protected_paths: CLAUDE\.md");
    let t = solo_card("solo-prot2", Until::Review, with_rules(md, &[]));
    fails(
        &t,
        DRY,
        r"protected path CLAUDE\.md: no Decisions line with the owner's quoted sentence naming 'CLAUDE\.md'",
    );
    safe(&solo_card("solo-prot3", Until::Review, with_rules(md, &[APPROVE_MD])));
    let waive = [APPROVE_MD, "owner 13/11 16:31: \"no review\" -> waives review"];
    let t = solo_card("solo-prot4", Until::Gate, with_rules(md, &waive));
    fails(&t, DRY, r"review waiver not allowed: shared / protected path changed \(CLAUDE\.md\)");
}

#[test]
fn solo_in_mode_team() {
    let (t, _) = release_tree("solo-in-team", Ready::default());
    let before = t.hash();
    fails(&t, REL, r"release is LEAD only \(--as LEAD\); --as SOLO is only for mode solo");
    assert_eq!(t.hash(), before);
    t.cmd("release 001-fake --if-safe --as LEAD --dry-run", &[]).ok();
    let t = tree("solo-in-team2");
    t.card(C, NewCard::default());
    for line in [
        "ticket send 001-fake --as SOLO --to BUILD --phase BUILD",
        "ticket send 001-fake --as LEAD --to SOLO --phase BUILD",
        "checkpoint 001-fake --as SOLO --done - --doing - --next - --check -",
        BASELINE,
        "gate 001-fake --as SOLO",
    ] {
        fails(&t, line, "SOLO is only for mode solo");
    }
    let own = "ticket send 001-fake --as LEAD --to LEAD --phase BUILD";
    fails(&t, own, "--to must be another role");
    assert!(!t.exists(&handoff(C, 1)));
    let t = solo_tree("solo-own-role");
    t.card(C, app());
    t.cmd(own, &[]).ok(); // mode solo: --to = --as is accepted for any role
    fails(&t, "ticket accept 001-fake --as BUILD", r"only the receiver \(LEAD\)");
}

#[test]
fn in_place_zones() {
    let t = solo_tree("solo-zones");
    for (card, zones, pattern) in [
        (C, &["docs/cards"][..], "overlaps the cards folder 'docs/cards'"),
        ("002-up", &["../outside"], "plain relative path"),
        ("003-two", &["src/app", "src/app/sub"], "zones overlap"),
    ] {
        t.card(card, NewCard { zones, ..NewCard::default() });
        fails(&t, &format!("manifest {card} --baseline --as SOLO"), pattern);
    }
    t.card("004-ign", NewCard { zones: &["lib"], ..NewCard::default() });
    t.write("lib/x.txt", "x");
    t.write("lib/cache/y.txt", "y");
    t.set_cfg(|c| c["zones"]["ignore"] = json(r#"["cache"]"#));
    t.cmd("manifest 004-ign --baseline --as SOLO", &[]).ok().has("1 live target file");
    t.set_cfg(|c| c["zones"]["ignore"] = json(r#"["a/b"]"#));
    t.cmd("manifest 004-ign", &[]).has("zones.ignore holds folder names only");
    let (t, _) = release_tree("solo-team-inplace", Ready::default());
    t.set_cfg(|c| c["zones"]["mode"] = "in-place".into());
    let zone = "2026-11/09_01-fake-task/out/tools/fake";
    t.cmd("manifest 001-fake", &[]).ok().matches(&format!("{zone} . {zone}"));
}

/// A reviewed solo card with a task-folder zone for the live folder tools/fake; the zone.
fn apply_tree(tag: &str, apply: bool, tasks: &str) -> (Tree, String) {
    let t = solo_tree(tag);
    t.set_cfg(|c| {
        c["zones"]["mode"] = "task-folder".into();
        c["release"]["apply"] = apply.into();
        c["paths"]["tasks"] = tasks.into();
    });
    let zone = format!("{tasks}{}2026-11/09_01-fake-task/out/tools/fake", if tasks.is_empty() { "" } else { "/" });
    t.card(C, NewCard { zones: &[&zone], ..NewCard::default() });
    t.write("tools/fake/keep.txt", "keep v1");
    t.write("tools/fake/old.txt", "old");
    t.cmd(BASELINE, &[]).ok();
    t.write(&format!("{zone}/keep.txt"), "keep v2");
    t.write(&format!("{zone}/sub/new.txt"), "new file");
    t.write(&format!("{zone}/tests/test_ok.py"), TEST_OK);
    t.gate("SOLO").ok();
    t.cmd(TO_REVIEW, &[]).ok();
    t.cmd(ACCEPT, &[]).ok();
    t.cmd(VERDICT, &["PASS"]).ok();
    (t, zone)
}

const KEEP: &str = "tools/fake/keep.txt";

#[test]
fn release_applies_the_zone() {
    let (t, zone) = apply_tree("solo-apply", true, "");
    t.cmd(DRY, &[]).ok().has("A real run copies 3 file(s)");
    assert_eq!(t.read(KEEP), "keep v1");
    let r = t.cmd(REL, &[]);
    r.ok().has("applied: 3 file(s) copied");
    r.has("not deleted (removed in the manifest; delete by hand if intended): tools/fake/old.txt");
    for f in ["keep.txt", "sub/new.txt", "tests/test_ok.py"] {
        assert_eq!(t.read(&format!("tools/fake/{f}")), t.read(&format!("{zone}/{f}")));
    }
    let done = t.json(RELEASED);
    assert_eq!((&done["applied"], &done["result"]), (&true.into(), &"PASS".into()));
    let files = done["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    assert!(files.iter().all(|f| f["result"] == "OK" && f["sha256"].as_str().unwrap().len() == 64), "{files:?}");
    assert!(t.p("tools/fake/old.txt").is_file(), "apply never deletes");
    assert_eq!(done["not_deleted"], json(r#"["tools/fake/old.txt"]"#));
}

/// A copy that cannot be verified stops the release (the target path of new.txt is a folder).
#[test]
fn a_stopped_release_can_run_again() {
    let (t, _) = apply_tree("solo-apply-bad", true, "");
    let target = "tools/fake/sub/new.txt";
    std::fs::create_dir_all(t.p(target)).unwrap();
    fails(&t, REL, "ERROR: release stopped");
    assert!(t.read(CARD).contains("state: BUILDING"));
    let done = t.json(RELEASED);
    assert_eq!(done["result"], "FAIL");
    assert_eq!(done["files"].as_array().unwrap().iter().filter(|f| f["result"] == "MISMATCH").count(), 1);
    std::fs::remove_dir(t.p(target)).unwrap();
    t.cmd(REL, &[]).ok();
    assert!(t.read(CARD).contains("state: RELEASED"));
    assert_eq!((t.json(RELEASED)["result"].clone(), t.read(target)), ("PASS".into(), "new file".into()));
}

#[test]
fn release_apply_rules() {
    let (t, _) = apply_tree("solo-apply-drift", true, "");
    t.write(KEEP, "edited by someone else");
    fails(&t, REL, r"live target changed since baseline\.manifest \(tools/fake/keep\.txt\)");
    assert_eq!(t.read(KEEP), "edited by someone else");
    let (t, _) = apply_tree("solo-apply-off", false, "");
    t.cmd(REL, &[]).ok().has("release.apply is false: nothing copied");
    assert_eq!(t.read(KEEP), "keep v1");
    assert!(!t.exists("tools/fake/sub/new.txt"));
    let (t, _) = apply_tree("solo-tasks", true, "work/tasks");
    t.cmd(REL, &[]).ok();
    assert_eq!(t.read(KEEP), "keep v2");
    let t = solo_tree("solo-tasks-bad");
    t.set_cfg(|c| {
        c["zones"]["mode"] = "task-folder".into();
        c["paths"]["tasks"] = "work/tasks".into();
    });
    t.card(C, NewCard::default());
    fails(&t, BASELINE, r"must be work/tasks/<YYYY-MM>/<DD_NN-task>/out/<target path>");
}

#[test]
fn card_names() {
    let t = solo_tree("solo-retro");
    t.card("retro-2031-W07", app());
    t.cmd("ticket send retro-2031-W07 --as SOLO --to SOLO --phase RETRO", &[]).ok();
    assert!(t.exists(&handoff("retro-2031-W07", 1)));
    t.cmd("board", &[]).ok();
    assert!(t.read("docs/process/PROGRESS.md").contains("| retro-2031-W07 |"));
    for bad in ["retro-2031-07", "retro-31-W07", "Retro", "12-short"] {
        fails(&t, &format!("intake {bad}"), r"is not NNN-slug \(or retro-YYYY-Www\)");
    }
}
