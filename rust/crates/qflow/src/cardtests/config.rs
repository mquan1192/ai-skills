//! test_cards_config.py: root detection, refusals, defaults of the schemas, approver, common file.

use crate::testkit::{CFG, EXAMPLE, TEAM, json, run_in, solo_tree, tree};

const TA: &[&str] = &["ticket", "send", "001-fake", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"];
const LEGACY: &str = r#"{ "schema": 1, "project_name": "demo", "owner_name": "project owner", "approval_name": "chief",
"language": "en", "paths": { "cards": "docs/cards", "process_docs": "docs/process", "lead": "lead", "tasks": "" },
"protected_paths": ["scripts/process/"], "shared_paths": ["docs/process/"], "shared_paths_except": [],
"gate": { "hosts": ["ps5", "ps7"] }, "stale": { "sent_minutes": 5, "accepted_hours": 3 } }"#;

#[test]
fn missing_unreadable_wrong() {
    let t = tree("cfg-missing");
    std::fs::remove_file(t.p(CFG)).unwrap();
    t.run(TA).refused("run the flow installer");
    t.write(CFG, r#"{ "schema": 1, "paths": "#);
    t.run(TA).refused("unreadable").has("run the flow installer");
    t.write(CFG, r#"{ "schema": 4 }"#);
    t.run(TA).refused("schema must be 3 .* got '4'");
    t.write(CFG, "[]");
    t.run(TA).refused("schema must be 3 .* got ''");
    for bad in [
        r#"{ "schema": 2, "mode": "duo" }"#,
        r#"{ "schema": 2, "zones": { "mode": "copy" } }"#,
        r#"{ "schema": 2, "solo": { "review": "none" } }"#,
    ] {
        t.write(CFG, bad);
        t.run(TA).refused(r"REFUSED: \.workflow/workflow\.config\.json: (mode|zones\.mode|solo\.review) must be");
    }
}

#[test]
fn root_is_found_from_the_current_folder() {
    let t = solo_tree("cfg-cwd");
    assert_eq!(
        run_in(&["board", "nope"], Some(&t.p("docs/cards"))).out.trim_end(),
        "REFUSED: board knows only 'part' (q flow board --help)."
    );
    run_in(&["board", "nope"], Some(&t.top.0)).refused("no project root .* above the current folder; pass --root");
    let r = run_in(&["board", "nope", "--root", &t.top.0.to_string_lossy()], None);
    r.refused("is not a project root .*run the flow installer");
}

#[test]
fn paths_are_plain_and_relative() {
    let t = tree("cfg-badpath");
    for bad in ["../outside", "a//b", "a/../b", "C:/x"] {
        t.set_cfg(|c| c["paths"]["cards"] = bad.into());
        let e = t.project().rel("cards").unwrap_err().line();
        assert!(e.contains(&format!("paths.cards '{bad}' must be a plain relative path")), "{e}");
    }
    t.set_cfg(|c| c["paths"]["cards"] = "\\work\\cards\\".into());
    assert_eq!(t.project().rel("cards").unwrap(), "work/cards");
    assert_eq!(t.project().path("cards").unwrap(), t.w.join("work").join("cards"));
    for (tasks, prefix) in [("", ""), ("./", ""), ("work/tasks/", "work/tasks/")] {
        t.set_cfg(|c| c["paths"]["tasks"] = tasks.into());
        assert_eq!(t.project().tasks_prefix().unwrap(), prefix);
    }
}

#[test]
fn schema_1() {
    let t = tree("cfg-legacy");
    t.write(CFG, LEGACY);
    let p = t.project();
    assert_eq!(
        (p.mode(), p.zones_mode(), p.rel("scripts")),
        (Ok("multi"), Ok("task-folder"), Ok("scripts/process".into()))
    );
    assert_eq!((p.rel("process_log"), p.rel("trash")), (Ok("process-log".into()), Ok("_trash".into())));
    assert_eq!(p.approver().unwrap(), "chief");
    assert_eq!(p.number("stale", "sent_minutes", 30.0), Ok(5.0));
    assert!(p.old_schema_hint().contains("schema 1"));
    let no_name = LEGACY.replace(r#""approval_name": "chief","#, "");
    t.write(CFG, &no_name.replace("project owner", "lee"));
    assert_eq!(t.project().approver().unwrap(), "lee", "a one-word owner_name is the approver");
    t.write(CFG, &no_name);
    assert_eq!(t.project().approver().unwrap(), "owner", "owner_name with a space is not used");
}

#[test]
fn schema_2_defaults_and_common_file() {
    let t = tree("cfg-min");
    t.write(CFG, r#"{ "schema": 2 }"#);
    let p = t.project();
    assert_eq!((p.mode(), p.zones_mode()), (Ok("solo"), Ok("in-place")));
    assert_eq!((p.rel("scripts"), p.rel("process_log")), (Ok(".workflow/scripts".into()), Ok(".workflow/log".into())));
    assert_eq!(p.approver().unwrap(), "owner");
    t.write(".ai-skills.json", r#"{ "mode": "multi", "approver": "old" }"#);
    let p = t.project();
    assert_eq!((p.mode(), p.approver()), (Ok("multi"), Ok("old".into())), "the common file under its old name");
    t.write(".qkit.json", r#"{ "mode": "team", "approver": "pat" }"#);
    let p = t.project();
    assert_eq!((p.mode(), p.approver()), (Ok("multi"), Ok("pat".into())), "the old value team is read as multi");
    assert!(p.old_schema_hint().contains("schema 2"));
    t.write(CFG, r#"{ "schema": 2, "mode": "solo", "approver": "kim" }"#);
    let p = t.project();
    assert_eq!((p.mode(), p.approver()), (Ok("solo"), Ok("kim".into())), "the project config wins");
    t.write(".qkit.json", r#"{ "mode": "#);
    assert_eq!(t.project().mode(), Ok("solo"), "an unreadable common file is ignored");
}

#[test]
fn example_as_shipped() {
    let t = solo_tree("cfg-example");
    let p = t.project();
    assert_eq!((p.mode(), p.zones_mode()), (Ok("solo"), Ok("in-place")));
    assert!(p.protected(".workflow/scripts/flow.py") && p.protected("CLAUDE.md"));
    assert!(EXAMPLE.is_ascii() && TEAM.is_ascii() && !EXAMPLE.contains("\"team\""));
    assert!(p.get("roles").is_none());
    assert_eq!(p.old_schema_hint(), "", "the example is schema 3");
    assert!(p.shared("docs/process/ROLES.md") && p.shared("CLAUDE.md") && !p.shared("docs/process/STATUS.md"));
    assert_eq!(p.number("stale", "sent_minutes", 30.0), Ok(30.0));
    assert_eq!(p.release_apply(), Ok(true));
    t.set_cfg(|c| {
        c["mode"] = "team".into();
        c["team"] = json(TEAM)["team"].clone();
    });
    let p = t.project();
    assert_eq!(p.mode(), Ok("multi"));
    assert_eq!(p.number("stale", "sent_minutes", 1.0), Ok(30.0));
    assert!(p.shared("docs/process/ROLES.md") && !p.shared("docs/process/STATUS.md"));
    assert!(p.cfg_list("protected_paths").contains(&CFG.to_owned()));
}

#[test]
fn wrong_values_are_refused() {
    let t = tree("cfg-values");
    t.set_cfg(|c| {
        c["approver"] = "two words".into();
        c["release"] = json(r#"{ "apply": "yes" }"#);
        c["zones"]["ignore"] = json(r#"["ok", "a/b"]"#);
        c["team"]["stale"] = json(r#"{ "sent_minutes": 0, "accepted_hours": true, "x": " 2.5 " }"#);
    });
    let p = t.project();
    let said = |r: Result<(), qlib::err::QErr>, what: &str| assert!(r.unwrap_err().line().contains(what), "{what}");
    said(p.approver().map(|_| ()), "approver 'two words' must be one word");
    said(p.release_apply().map(|_| ()), "release.apply must be true or false");
    said(p.zone_ignore().map(|_| ()), "zones.ignore holds folder names only (letters, digits, _ . -), got 'a/b'");
    said(p.number("stale", "sent_minutes", 1.0).map(|_| ()), "stale.sent_minutes must be a positive number");
    said(p.number("stale", "accepted_hours", 1.0).map(|_| ()), "stale.accepted_hours must be a positive number");
    assert_eq!(p.number("stale", "x", 1.0), Ok(2.5));
}

#[test]
fn roles() {
    let (solo, multi) = (solo_tree("roles-solo"), tree("roles-multi"));
    let (solo, multi) = (solo.project(), multi.project());
    assert_eq!((solo.assert_role("solo", "--as"), multi.assert_role("Lead", "--as")), (Ok("SOLO"), Ok("LEAD")));
    for (p, role, why) in [
        (&multi, "SOLO", "--as SOLO is only for mode solo"),
        (&multi, "BOSS", "--as 'BOSS' is not a role (LEAD, DOCS, BUILD, REVIEW, OPS, SOLO)"),
        (&solo, "", "--as is required (one of LEAD, DOCS, BUILD, REVIEW, OPS, SOLO)"),
    ] {
        assert!(p.assert_role(role, "--as").unwrap_err().line().contains(why), "{role}");
    }
    assert_eq!((solo.who("LEAD"), multi.who("LEAD")), ("SOLO", "LEAD"));
}
