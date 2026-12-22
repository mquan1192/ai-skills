//! tests/test_ci.py, class CiCheck, on a fake project with its own gate.tests.

use super::*;
use crate::testkit::{Tree, fake_command, solo_tree, wf};

/// A fake key, put together here.
fn key() -> String {
    format!("sk-ant-{}{}{}", "api03-", "Q".repeat(24), "sampleOnly")
}

/// A project whose gate.tests run the scripts `checks/<name>.py`.
fn tree(tag: &str, tests: &[(&str, &str)]) -> Tree {
    let t = solo_tree(tag);
    let row = |(name, body): &(&str, &str)| {
        t.write(&format!("checks/{name}.py"), body);
        obj! {"name" => *name, "run" => fake_command(&format!("checks/{name}.py")), "cwd" => ".", "timeout_s" => 60}
    };
    let rows: Vec<Value> = tests.iter().map(row).collect();
    t.set_cfg(|c| c["gate"]["tests"] = rows.into());
    t
}

const OK: (&str, &str) = ("unit", "print(\"1\")\n");

#[test]
fn passing_tests_pass_and_nothing_is_written() {
    let t = tree("ci-ok", &[OK, ("lint", "exit(0)\n")]);
    let before = t.hash();
    t.cmd("ci-check", &[]).ok().has("ci-check: PASS · secrets 0 · tests 2/2 PASS");
    assert_eq!(t.hash(), before);
}

#[test]
fn a_project_without_tests_fails_with_the_fix() {
    let t = tree("ci-none", &[]);
    let r = t.cmd("ci-check", &[]);
    assert_eq!(r.has("no gate.tests command").has("--allow-no-tests").exit, 1);
    t.cmd("ci-check --allow-no-tests", &[]).ok().has("ci-check: PASS");
}

#[test]
fn a_failing_test_is_named_with_its_last_lines() {
    let t = tree("ci-fail", &[OK, ("broken", "print(\"SAMPLE-boom\")\nexit(3)\n")]);
    let r = t.cmd("ci-check", &[]);
    assert_eq!(r.has("TEST FAIL broken (exit 3)").has("   SAMPLE-boom").has("tests 1/2 PASS").exit, 1);
}

#[test]
fn a_secret_is_reported_without_its_value() {
    let t = tree("ci-key", &[OK]);
    t.write("notes/leak.md", &format!("line one\nkey {}\n", key()));
    let r = t.cmd("ci-check", &[]);
    r.has("SECRET notes/leak.md:2 (anthropic-key) - value not shown").lacks(&key());
    assert_eq!(r.exit, 1);
    let r = t.cmd("ci-check --json", &[]);
    let want = obj! {"file" => "notes/leak.md", "line" => 2, "rule" => "anthropic-key"};
    let data = crate::testkit::json(&r.lacks(&key()).out);
    assert_eq!((&data["secrets"][0], &data["result"]), (&want, &"FAIL".into()));
    assert_eq!(data["tests"][0], obj! {"name" => "unit", "exit" => 0, "result" => "PASS"});
}

/// The last byte of a Shift_JIS letter can be an ASCII letter: read as UTF-8 it would stand right before the key.
#[test]
fn a_secret_behind_shift_jis_text_is_found() {
    let t = tree("ci-sjis", &[OK]);
    let mut data = b"\x83\x4c\x81\x5b\x81\x46".to_vec(); // "key:" in Japanese, its colon ends in the byte of "F"
    data.extend(key().bytes());
    data.extend(b"\n");
    std::fs::create_dir_all(t.p("notes")).unwrap();
    std::fs::write(t.p("notes/jp.txt"), &data).unwrap();
    let r = t.cmd("ci-check", &[]);
    assert_eq!(r.has("SECRET notes/jp.txt:1 (anthropic-key)").lacks("SKIPPED").exit, 1);
}

#[test]
fn a_file_of_unknown_encoding_is_named_and_its_ascii_text_scanned() {
    let t = tree("ci-enc", &[OK]);
    let mut data = b"\xff\x81\xfd \xa0\xff\n".to_vec();
    data.extend(key().bytes());
    std::fs::create_dir_all(t.p("notes")).unwrap();
    std::fs::write(t.p("notes/odd.txt"), &data).unwrap();
    let r = t.cmd("ci-check", &[]);
    r.has("SKIPPED notes/odd.txt (unknown encoding: only its ASCII text was scanned)");
    assert_eq!(r.has("SECRET notes/odd.txt:2 (anthropic-key)").exit, 1);
}

#[test]
fn ignored_folders_trash_and_log_are_not_scanned() {
    let t = tree("ci-skip", &[OK]);
    for rel in ["node_modules/pkg/a.js", ".workflow/log/a.log", ".workflow/trash/x/a.md"] {
        t.write(rel, &key());
    }
    wf(&t.p("notes/sample.bin"), &format!("\0\u{1}{}", key()));
    t.cmd("ci-check", &[]).ok().has("SKIPPED notes/sample.bin (binary)");
}

#[test]
fn a_secret_in_the_output_of_a_test_is_masked() {
    let t = tree("ci-mask", &[]);
    // the key comes from the script, so the script itself is a finding: keep it in an ignored folder
    t.write("node_modules/x.py", &format!("print(\"{}\")\nexit(1)\n", key()));
    let row = obj! {"name" => "broken", "run" => fake_command("node_modules/x.py"), "cwd" => ".", "timeout_s" => 60};
    t.set_cfg(|c| c["gate"]["tests"] = vec![row].into());
    let r = t.cmd("ci-check", &[]);
    assert_eq!(r.has("[MASKED line]").has("secrets 0").lacks(&key()).exit, 1);
}

#[test]
fn wrong_input_is_exit_2() {
    let t = tree("ci-bad", &[OK]);
    t.set_cfg(|c| c["gate"]["tests"][0]["name"] = "bad name!".into());
    assert_eq!(t.cmd("ci-check", &[]).has("gate.tests").exit, 2);
    assert_eq!(t.cmd("ci-check --colour", &[]).exit, 2);
    let r = crate::testkit::run_in(&["ci-check", "--root", "no-such-folder"], None);
    assert_eq!(r.has("is not a project root").exit, 2);
    t.cmd("ci-check --help", &[]).ok().has("usage: q flow ci-check");
}
