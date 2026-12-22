//! test_cards_declared.py: gate.tests, the declared test commands of the config: run by gate through the platform
//! shell, listed in the receipt as cmd:<name>, required by release with the same list (tests_sha256).

use crate::testkit::{
    C, Hand, NewCard, Ran, Ready, TEST_OK, Tree, Z1, fake_command, json, receipt, release_tree, tree,
};
use qlib::obj;
use qlib::pyjson::Value;

const DRY: &str = "release 001-fake --if-safe --as LEAD --dry-run";

fn set_tests(t: &Tree, tests: Value) {
    t.set_cfg(|c| {
        c["gate"]["hosts"] = json(r#"["python"]"#);
        c["gate"]["tests"] = tests;
    });
}

/// `[{name, run}, …]`
fn cmds(tests: &[(&str, &str)]) -> Value {
    tests.iter().map(|(name, run)| obj! {"name" => *name, "run" => *run}).collect()
}

/// A team card whose zone holds only tool.txt.
fn cmd_tree(tag: &str, tests: Value) -> Tree {
    let t = tree(tag);
    t.card(C, NewCard::default());
    t.write(&format!("docs/cards/{C}/baseline.manifest"), "");
    t.write(&format!("{Z1}/tool.txt"), "a deliverable without any test file");
    set_tests(&t, tests);
    t
}

/// The gate through the command line: a declared command needs no host.
fn gate(t: &Tree) -> Ran {
    t.cmd("gate 001-fake --as BUILD", &[])
}

#[track_caller]
fn fails(t: &Tree, parts: &[&str]) {
    let r = gate(t);
    assert_eq!(r.exit, 1, "{}", r.out);
    parts.iter().for_each(|p| {
        r.has(p);
    });
}

#[test]
fn gate_runs_declared_commands() {
    let t = cmd_tree("decl-none", cmds(&[]));
    let none = "no tests: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command";
    fails(&t, &["gate: FAIL", none]);
    set_tests(&t, cmds(&[("unit", "exit 0")]));
    gate(&t).ok().has("gate: PASS").has("tests 1/1 PASS (cmd)");
    let g = t.json(&receipt(C));
    assert_eq!(g["tests"].as_array().unwrap().len(), 1);
    let entry = |g: &Value| ["file", "host", "exit", "result"].map(|k| crate::core::s(Some(&g["tests"][0][k])));
    assert_eq!(entry(&g), ["cmd:unit", "cmd", "0", "PASS"]);
    let sha = g["tests_sha256"].as_str().unwrap();
    assert!(sha.len() == 64 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "{sha}");
    assert!(!t.read(&receipt(C)).contains("exit 0"), "the receipt has no command line");
    set_tests(&t, cmds(&[("unit", "exit 3")]));
    fails(&t, &["test FAIL: cmd:unit (exit 3)"]);
    let g = t.json(&receipt(C));
    assert_eq!((&g["result"], entry(&g)), (&"FAIL".into(), ["cmd:unit", "cmd", "3", "FAIL"].map(str::to_owned)));
    assert_ne!(g["tests_sha256"], sha, "tests_sha256 follows the gate.tests list");
    // a native program with a quoted path: its exit code and its output
    t.write("five.py", "exit(5)\n");
    set_tests(&t, cmds(&[("native", &fake_command("five.py"))]));
    fails(&t, &["test FAIL: cmd:native (exit 5)"]);
    set_tests(&t, cmds(&[("err", "echo line one&& echo boom>&2&& exit 1")]));
    fails(&t, &["test FAIL: cmd:err", "last lines of cmd:err", "line one", "boom"]);
}

#[test]
fn cwd_of_a_command() {
    let t = cmd_tree("decl-cwd", cmds(&[]));
    // the script is found only from its own folder
    t.write("sub dir/here.py", "exit(0)\n");
    t.write(".workflow/top.py", "exit(0)\n");
    let run = fake_command("here.py");
    let mut tests = cmds(&[("where", &run)]);
    set_tests(&t, tests.clone());
    fails(&t, &["test FAIL: cmd:where (exit 2)"]);
    for cwd in ["sub dir", "./sub dir/", "sub dir\\"] {
        tests[0]["cwd"] = cwd.into();
        set_tests(&t, tests.clone());
        gate(&t).ok();
    }
    set_tests(&t, cmds(&[("root", &fake_command(".workflow/top.py"))]));
    gate(&t).ok();
    set_tests(&t, json(r#"[{"name": "gone", "run": "exit 0", "cwd": "no/such/folder"}]"#));
    fails(&t, &["test FAIL: cmd:gone (exit -1)", "cwd 'no/such/folder' not found in the project"]);
}

#[test]
fn timeout_kills_the_command() {
    let t = cmd_tree("decl-slow", cmds(&[]));
    t.write("slow.py", "print(\"started\")\nsleep(60)\n");
    set_tests(&t, Value::Array(vec![obj! {"name" => "slow", "run" => fake_command("slow.py"), "timeout_s" => 2}]));
    let t0 = std::time::Instant::now();
    fails(&t, &["test TIMEOUT: cmd:slow (exit -1)", "started", "(killed after 2 s)"]);
    assert!(t0.elapsed().as_secs() < 40, "a 60 s command is killed after timeout_s");
    assert_eq!(t.json(&receipt(C))["tests"][0]["result"], "TIMEOUT");
}

#[test]
fn refused_lists() {
    let t = cmd_tree("decl-bad", cmds(&[]));
    for (tests, pattern) in [
        (
            r#"[{"name": "a", "run": "exit 0", "cwd": "../outside"}]"#,
            r"cwd '\.\./outside' must be a plain relative path",
        ),
        (r#"[{"name": "a", "run": "exit 0", "cwd": "C:/Windows"}]"#, "must be a plain relative path"),
        (r#"[{"name": "a", "run": "exit 0", "cwd": "/rooted"}]"#, "must be a plain relative path"),
        (r#"[{"name": "two words", "run": "exit 0"}]"#, r"gate\.tests name 'two words'"),
        (r#"[{"name": "a", "run": "exit 0"}, {"name": "A", "run": "exit 0"}]"#, "holds the name 'A' twice"),
        (r#"[{"name": "a", "run": " "}]"#, r"gate\.tests 'a' has no run command"),
        (r#"[{"name": "a", "run": "exit 0", "timeout_s": 0}]"#, r"timeout_s must be 1\.\.86400"),
        (r#"[{"name": "a", "run": "exit 0", "timeout_s": true}]"#, r"timeout_s must be 1\.\.86400"),
    ] {
        set_tests(&t, json(tests));
        gate(&t).refused(pattern);
    }
    assert!(!t.exists(&receipt(C)));
}

#[test]
fn test_file_and_two_commands() {
    let t = cmd_tree("decl-both", cmds(&[("unit", "exit 0"), ("lint", "exit 0")]));
    t.write(&format!("{Z1}/tests/test_ok.py"), TEST_OK);
    t.gate("").ok().has("tests 3/3 PASS (python, cmd)");
    let g = t.json(&receipt(C));
    let files: Vec<&str> = g["tests"].as_array().unwrap().iter().map(|t| t["file"].as_str().unwrap()).collect();
    assert_eq!(files, [&*format!("{Z1}/tests/test_ok.py"), "cmd:unit", "cmd:lint"]);
    set_tests(&t, cmds(&[("unit", "exit 0"), ("lint", "exit 1")]));
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.has("test FAIL: cmd:lint").has("tests 2/3 PASS");
}

/// Every refusal is a check that would let a wrong receipt pass if it were gone.
#[test]
fn release_needs_the_declared_tests_of_the_current_config() {
    let unit = || cmds(&[("unit", "exit 0")]);
    let t = cmd_tree("decl-rel", unit());
    let digest = t.digest(C);
    t.ticket(C, 1, "LEAD", "BUILD", "BUILD", "DONE", Hand::default());
    t.ticket(C, 2, "BUILD", "REVIEW", "REVIEW", "DONE", Hand { digest: &digest, ..Hand::default() });
    gate(&t).ok();
    let good = t.read(&receipt(C));
    let safe = || {
        t.cmd(DRY, &[]).ok().has("DRY RUN: all checks pass");
    };
    let refused = |parts: &[&str]| {
        let r = t.cmd(DRY, &[]);
        assert_eq!(r.exit, 1, "{}", r.out);
        parts.iter().for_each(|p| {
            r.has(p);
        });
    };
    let changed = "gate.tests changed since the gate";
    safe(); // a project without test files can be released
    set_tests(&t, cmds(&[("unit", "exit 0 & rem edited after the gate")]));
    refused(&[changed]);
    set_tests(&t, cmds(&[("unit", "exit 0"), ("extra", "exit 0")]));
    refused(&["gate receipt has no PASS for the declared test 'extra' (cmd:extra)", changed]);
    set_tests(&t, cmds(&[]));
    refused(&[changed]);
    set_tests(&t, unit());
    safe();
    let edited = |from: &str, to: &str| {
        assert!(good.contains(from), "{from} is not in: {good}");
        t.write(&receipt(C), &good.replace(from, to));
    };
    let no_pass = "gate receipt has no PASS for the declared test 'unit'";
    edited(r#""file": "cmd:unit""#, r#""file": "cmd:other""#);
    refused(&[no_pass]);
    let line = good.split_inclusive('\n').find(|l| l.contains("tests_sha256")).unwrap();
    edited(line, "");
    refused(&[changed]);
    edited(r#""host": "cmd""#, r#""host": "python""#);
    refused(&[no_pass]);
    t.write(&receipt(C), &good);
    safe();
    set_tests(&t, json(r#"[{"name": "unit", "run": "exit 0", "cwd": "../x"}]"#));
    refused(&["gate.tests: REFUSED"]);
}

#[test]
fn old_receipt_without_tests_hash() {
    let (t, _) = release_tree("decl-old-receipt", Ready::default());
    assert!(!t.read(&receipt(C)).contains("tests_sha256"));
    t.cmd(DRY, &[]).ok();
}
