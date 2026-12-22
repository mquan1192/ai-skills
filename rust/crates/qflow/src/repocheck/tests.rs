//! tests/test_ci.py, class RepoCheck: answers like GitHub in four cases, no gh, every call a read, bad input.

use super::*;
use crate::testkit::{Ran, json, one_at_a_time, solo_tree};
use std::cell::RefCell;

#[test]
fn every_pattern_compiles() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

/// Answers of GitHub: "full" access, "403", "404", rules "nochecks", no rule at all "none".
pub fn github(case: &'static str) -> impl Fn(&str) -> Answer {
    move |path| {
        let http = |code: &str| Err(why(&format!("gh: some text (HTTP {code})")));
        let mut repo = obj! {
            "full_name" => "demo-owner/sample", "default_branch" => "main", "allow_auto_merge" => true,
            "delete_branch_on_merge" => true,
        };
        let part = ["/rules/", "/protection/"].iter().position(|p| path.contains(p));
        match (case, part) {
            ("403", None) => repo["allow_auto_merge"] = false.into(),
            ("nochecks", None) => repo["delete_branch_on_merge"] = false.into(),
            (_, None) => {}
            ("403", _) => return http("403"),
            ("404", _) | ("nochecks", Some(1)) => return http("404"),
            ("nochecks", _) => return Ok(json(r#"[{"type": "pull_request", "ruleset_id": 7}]"#)),
            ("none", Some(0)) => return Ok(json("[]")),
            ("none", _) => return Ok(json(r#"{"contexts": [], "checks": []}"#)),
            (_, Some(0)) => {
                return Ok(json(
                    r#"[{"type": "required_status_checks", "parameters":
                        {"required_status_checks": [{"context": "qkit-check (ubuntu-latest)"}]}}]"#,
                ));
            }
            _ => {
                return Ok(json(r#"{"contexts": ["qkit-check (windows-latest)"], "checks": []}"#));
            }
        }
        Ok(repo)
    }
}

fn go(argv: &[&str], ask: Option<&dyn Fn(&str) -> Answer>) -> Ran {
    let _one = one_at_a_time();
    let argv: Vec<String> = argv.iter().map(|w| (*w).to_owned()).collect();
    let (o, e, exit) = qlib::out::capture(|| run(&argv, ask).unwrap_or_else(|e| e.exit_code()));
    Ran { exit, out: o + &e }
}

fn states(f: &Found) -> Vec<&'static str> {
    f.items.iter().map(|i| i.state.name()).collect()
}

const REPO: [&str; 2] = ["--repo", "demo-owner/sample"];

#[test]
fn full_access_is_ok_and_auto_merge_is_allowed() {
    let r = go(&REPO, Some(&github("full")));
    r.ok().has("OK      auto_merge: allow_auto_merge is on").has("OK      rulesets: 1 rule(s) on main");
    r.has("required on main: qkit-check (ubuntu-latest), qkit-check (windows-latest)");
    r.has("repo-check: OK 4 · WARN 0 · UNKNOWN 0 · auto-merge allowed: yes");
}

#[test]
fn no_access_is_unknown_never_assumed() {
    let f = check(&github("403"), "", "");
    assert_eq!(states(&f), ["WARN", "OK", "UNKNOWN", "UNKNOWN"]);
    assert_eq!(f.items[2].reason, "HTTP 403 (no access to this setting)");
    assert!(!f.auto_merge_allowed());
    let r = go(&[&REPO[..], &["--json"]].concat(), Some(&github("404")));
    assert_eq!(r.exit, 1);
    let data = json(&r.out);
    assert_eq!([&data["branch"], &data["items"][3]["state"]], ["main", "UNKNOWN"]);
    assert_eq!(data["auto_merge_allowed"], false);
    assert!(data["items"][3]["reason"].as_str().unwrap().contains("HTTP 404"));
}

#[test]
fn a_rule_without_a_required_check_does_not_allow_a_merge() {
    let f = check(&github("nochecks"), "", "");
    // the protection answered 404: not read as "none"
    assert_eq!(states(&f), ["OK", "WARN", "OK", "UNKNOWN"]);
    let f = check(&github("none"), "", "");
    assert_eq!(states(&f), ["OK", "OK", "WARN", "WARN"]);
    assert!(!f.auto_merge_allowed());
}

#[test]
fn a_strange_answer_is_unknown() {
    let f = check(&|_| Ok(json("[1]")), "", "");
    assert_eq!(states(&f), ["UNKNOWN"; 4]);
    assert_eq!(f.items[3].reason, "gh answer is not a repository");
    let f = check(&|_| Ok(json(r#"{"default_branch": "../x"}"#)), "", "");
    assert_eq!(states(&f), ["UNKNOWN"; 4]);
    assert_eq!(f.items[3].reason, "default branch not in the answer");
}

#[test]
fn it_asks_for_the_repository_then_the_branch() {
    let calls = RefCell::new(Vec::new());
    let ask = |path: &str| {
        calls.borrow_mut().push(path.to_owned());
        github("full")(path)
    };
    check(&ask, "", "");
    check(&ask, "o/n", "dev");
    assert_eq!(calls.borrow()[0], "repos/{owner}/{repo}");
    let last = "repos/o/n/branches/dev/protection/required_status_checks";
    assert_eq!(calls.borrow()[3..], ["repos/o/n", "repos/o/n/rules/branches/dev", last]);
}

#[test]
fn no_gh_makes_every_item_unknown() {
    let t = solo_tree("repo-gh");
    let gh = t.p("no-gh").display().to_string();
    let r = t.run(&["repo-check", "--gh", &gh]);
    assert_eq!(r.has("gh not found").has("UNKNOWN 4").exit, 1);
}

#[test]
fn wrong_input_is_exit_2() {
    for argv in [["--repo", "no-slash"], ["--branch", "../x"], ["--root", "no-such-folder"], ["--colour", "x"]] {
        assert_eq!(go(&argv, Some(&github("full"))).exit, 2, "{argv:?}");
    }
    let r = go(&["--help"], None);
    r.ok().has("usage: q flow repo-check");
}

/// Every call is `gh api --method GET`, with no field: those would make it a write.
#[cfg(unix)]
#[test]
fn the_program_gets_a_read_only_call_and_its_errors_are_masked() {
    use crate::testkit::{Temp, wf};
    use std::os::unix::fs::PermissionsExt;
    let top = Temp::new("fake-gh");
    let (gh, log) = (top.0.join("gh"), top.0.join("args"));
    let key = format!("sk-ant-{}{}", "api03-", "Q".repeat(24));
    let script = |body: &str| {
        wf(&gh, &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\n{body}\n", log.display()));
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    script("echo '{\"a\": 1}'");
    assert_eq!(ask_gh(Some(&gh), &top.0, "repos/o/n").unwrap(), json(r#"{"a": 1}"#));
    let args = crate::testkit::rf(&log);
    assert_eq!(args, "api\n--method\nGET\n-H\nAccept: application/vnd.github+json\nrepos/o/n\n");
    script(&format!("echo 'token {key} (HTTP 500)' >&2; exit 1"));
    assert_eq!(ask_gh(Some(&gh), &top.0, "x").unwrap_err(), "HTTP 500");
    script(&format!("echo 'token {key}' >&2; exit 1"));
    assert_eq!(ask_gh(Some(&gh), &top.0, "x").unwrap_err(), "gh: [MASKED]");
    script("echo no json");
    assert_eq!(ask_gh(Some(&gh), &top.0, "x").unwrap_err(), "gh answer is not JSON");
    script("exit 1");
    assert_eq!(ask_gh(Some(&gh), &top.0, "x").unwrap_err(), "gh gave no answer");
}
