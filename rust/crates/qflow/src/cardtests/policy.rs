//! test_cards_policy.py: policy_sha256, the release rules of the config bound to the gate receipt. A rule changed after
//! the gate (or a receipt made before this check) -> release refused until gate runs again. Other keys and the layout
//! of the file do not count. The hash is the one flow 2.0 wrote, so 2.0 receipts stay valid.

use crate::gate::{gate_tests, policy_hash, tests_hash};
use crate::testkit::{C, CFG, EXAMPLE, Ready, Tree, json, receipt, release_tree, tree};
use qlib::pyjson::{Opts, Value, dumps};

const DRY: &str = "release 001-fake --if-safe --as LEAD --dry-run";
const CHANGED: &str =
    r"policy keys changed since the gate \(receipt [0-9a-f]{12} != config [0-9a-f]{12}\) - run gate again";

/// A card ready for release whose receipt was written by the gate; its policy_sha256.
fn gated(tag: &str) -> (Tree, String) {
    let (t, _) = release_tree(tag, Ready { gate: false, ..Ready::default() });
    t.gate("BUILD").ok();
    let policy = t.json(&receipt(C))["policy_sha256"].as_str().unwrap().to_owned();
    (t, policy)
}

#[track_caller]
fn safe(t: &Tree) {
    t.cmd(DRY, &[]).ok().has("DRY RUN: all checks pass");
}

#[track_caller]
fn refused(t: &Tree, line: &str, pattern: &str) {
    let r = t.cmd(line, &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.matches(pattern);
}

#[test]
fn gate_writes_release_shows() {
    let (t, policy) = gated("pol-shows");
    assert!(policy.len() == 64 && policy.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "{policy}");
    t.cmd(DRY, &[]).ok().has(&format!("policy {}", &policy[..12]));
}

#[test]
fn rule_changes_after_the_gate() {
    let (t, _) = gated("pol-rules");
    let orig = t.read(CFG);
    let solo = DRY.replace("LEAD", "SOLO");
    for (path, value, line) in [
        ("protected_paths", r#"["AGENTS.md"]"#, DRY),
        ("zones/ignore", r#"[".git", "node_modules", "tools"]"#, DRY),
        ("mode", r#""solo""#, &solo),
        ("approver", r#""someone""#, DRY),
        ("team/shared_paths", r#"["docs/"]"#, DRY),
        ("gate/hosts", r#"["python", "ps7"]"#, DRY),
        ("release/apply", "false", DRY),
    ] {
        t.set_cfg(|c| *path.split('/').fold(c, |at, key| &mut at[key]) = json(value));
        refused(&t, line, CHANGED);
        t.write(CFG, &orig);
        safe(&t);
    }
}

#[test]
fn other_keys_and_layout_do_not_count() {
    let (t, _) = gated("pol-layout");
    let orig = t.json(CFG);
    t.set_cfg(|c| {
        c["project_name"] = "other name".into();
        c["language"] = "vi".into();
    });
    safe(&t);
    t.write(CFG, &dumps(&orig, Opts::default().compact()));
    safe(&t);
    let turned: Value = orig.as_object().unwrap().iter().rev().map(|(k, v)| (k.clone(), v.clone())).collect();
    t.write(CFG, &dumps(&turned, Opts::default().indent(4)));
    assert_ne!(t.json(CFG).as_object().unwrap().keys().next(), orig.as_object().unwrap().keys().next());
    safe(&t);
}

#[test]
fn receipts() {
    let (t, policy) = gated("pol-receipts");
    let good = t.read(&receipt(C));
    let line = good.split_inclusive('\n').find(|l| l.contains("policy_sha256")).unwrap();
    t.write(&receipt(C), &good.replace(line, ""));
    refused(&t, DRY, r"gate receipt has no policy_sha256 \(made before the policy check\)");
    t.write(&receipt(C), &good.replace(&policy, &"0".repeat(64)));
    refused(&t, DRY, CHANGED);
    t.write(&receipt(C), &good);
    safe(&t);
    t.set_cfg(|c| c["protected_paths"] = json(r#"["AGENTS.md", "scripts/process/"]"#));
    t.gate("BUILD").ok();
    assert_ne!(t.json(&receipt(C))["policy_sha256"], policy);
    refused(&t, DRY, "changed since the baseline: protected_paths");
    t.rules(C);
    safe(&t);
}

/// Hashes computed by the 2.0 PowerShell scripts for fixed configs (the formula must not drift). The first one is the
/// shipped example, whose keys moved with schema 3.
#[test]
fn same_hash_as_flow_2_0() {
    let t = tree("pol-hash");
    let example = EXAMPLE.replace(r#""hosts": ["python"]"#, r#""hosts": ["ps7"]"#);
    let team = r#"{"schema": 2, "mode": "team", "zones": {"mode": "task-folder", "Ignore": ["b", "a"]},
        "gate": {"tests": [{"name": "unit", "run": "exit 0"},
                           {"name": "x", "run": "py -c 1", "cwd": "./sub/", "timeout_s": 12.0}]},
        "release": {"apply": false, "x": 1.5}, "team": {"shared_paths": ["docs/"]}, "approver": "two words"}"#;
    // schema 3 mode multi hashes like schema 2 mode team: a receipt made before the upgrade stays valid
    let mut moved = json(team);
    moved["schema"] = 3.into();
    moved["mode"] = "multi".into();
    moved["shared_paths"] = json(r#"["docs/"]"#);
    moved.as_object_mut().unwrap().shift_remove("team");
    let moved = dumps(&moved, Opts::default());
    let team_hash = "50e47777fe90a96ad4058c4eef772b28b162b788d4c74e4706e67c4428192dc8";
    for (config, want) in [
        (&*example, "7b571c6eb87e909c729b624b1262fa221bbcbd3d590768f3994bf5c0968909c6"),
        (
            r#"{"schema": 1, "approval_name": "chief", "protected_paths": ["scripts/process/"]}"#,
            "8e644726fe500627522f3ca24b813e70570bc7524df63be3974364518b256dca",
        ),
        (
            r#"{"schema": 2, "gate": {"hosts": []}, "zones": {"mode": "in-place", "ignore": null},
                "solo": {"review": "SubAgent"}, "release": {"apply": true}}"#,
            "6fd5f4fdd34647a3435101e378a8e204c439f118830602f4ea482fd7ea959e52",
        ),
        (&moved, team_hash),
        (team, team_hash),
    ] {
        t.write(CFG, config);
        assert_eq!(policy_hash(&t.project()).unwrap(), want, "{config}");
    }
    let tests = gate_tests(&t.project()).unwrap();
    assert_eq!(tests_hash(&tests), "dc7ddc33936988af16ddd0eb573e2810b8919d4daeeb06b2d6c3e1278d892206");
    assert_eq!(tests_hash(&[]), "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945");
}

#[test]
fn default_protects_the_config() {
    assert!(json(EXAMPLE)["protected_paths"].as_array().unwrap().contains(&CFG.into()));
}
