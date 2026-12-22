//! test_cards_gate.py: secret scan (value never shown), test files of the zones on their hosts, PARTIAL,
//! receipts/gate.json, OUTDATED after a change. The hosts are fake (`testkit::fake_host`).

use crate::gate::{self, hosts_needed, resolve_host};
use crate::testkit::{C, NewCard, TEST_OK, Tree, Z1, fake_host, json, receipt, tree, wf};
use qlib::pyjson::Value;

const TEST_FAIL: &str = "import sys\n\nif __name__ == \"__main__\":\n    print(\"boom\")\n    sys.exit(3)\n";

/// A card with one zone: tool.py and a passing tests/test_ok.py.
fn card_tree(tag: &str) -> Tree {
    let t = tree(tag);
    t.card(C, NewCard::default());
    t.baseline(C, "");
    t.write(&z("tool.py"), "print(1)\n");
    t.write(&z("tests/test_ok.py"), TEST_OK);
    t
}

fn z(rel: &str) -> String {
    format!("{Z1}/{rel}")
}

fn rec(t: &Tree) -> Value {
    t.json(&receipt(C))
}

/// `(file, host, result)` of every test entry.
fn entries(g: &Value) -> Vec<(&str, &str, &str)> {
    fn text<'a>(t: &'a Value, key: &str) -> &'a str {
        t[key].as_str().unwrap()
    }
    g["tests"].as_array().unwrap().iter().map(|t| (text(t, "file"), text(t, "host"), text(t, "result"))).collect()
}

fn no_powershell(name: &str) -> Option<gate::Host> {
    if name == "python" { fake_host(name) } else { None }
}

#[test]
fn pass_receipt_and_partial() {
    let t = card_tree("gate-pass");
    t.gate("BUILD").ok().has("gate: PASS").has("tests 1/1 PASS (python)");
    let g = rec(&t);
    assert_eq!(
        (g["manifest_digest"].as_str().unwrap(), &g["result"], &g["by"]),
        (&*t.digest(C), &"PASS".into(), &"BUILD".into())
    );
    assert_eq!(entries(&g), [(&*z("tests/test_ok.py"), "python", "PASS")]);
    assert_eq!((&g["tests"][0]["version"], &g["tests"][0]["exit"]), (&"3.12.0".into(), &0.into()));
    assert!(qlib::re::Re::new(r"^\d{4}-\d\d-\d\dT\d{2}:\d{2}$", 0).unwrap().is_match(g["at"].as_str().unwrap()));
    let keys: Vec<&String> = g.as_object().unwrap().keys().collect();
    let want = "manifest_digest tests tests_sha256 policy_sha256 secrets skipped result by at manifest";
    assert_eq!(keys.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" "), want);
    // fewer hosts than a test file needs -> PARTIAL, never PASS
    let r = t.cmd("gate 001-fake --hosts ps7", &[]);
    assert_eq!(r.exit, 1);
    r.has("gate: PARTIAL").has("test_ok.py on python");
    assert_eq!(rec(&t)["result"], "PARTIAL");
    t.cmd("gate 001-fake --hosts nope", &[]).refused("unknown host 'nope'");
    t.cmd("gate 001-fake --as BOSS", &[]).refused("--as 'BOSS' is not a role");
    let r = t.gate_on("", None, &|_| None);
    assert_eq!(r.exit, 1);
    r.has("host python not installed: 1 test file(s) cannot run").has("tests 0/1 PASS (-)");
    t.card(C, NewCard { state: "RELEASED", ..NewCard::default() });
    t.gate("BUILD").refused("card '001-fake' is RELEASED");
}

#[test]
fn failing_missing_and_mainless_tests() {
    let t = card_tree("gate-fail");
    t.write(&z("tests/test_bad.py"), TEST_FAIL);
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.matches(r"test FAIL: .*test_bad\.py on python \(exit 3\)").matches(r"last lines of .*test_bad\.py on python:");
    r.has("     boom\n");
    assert_eq!(rec(&t)["result"], "FAIL");
    t.remove(&z("tests/test_bad.py"));
    let no_main = "import unittest\n\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.fail()\n";
    t.write(&z("tests/test_nomain.py"), no_main);
    let r = t.gate("");
    assert_eq!(r.exit, 1, "a test file that runs nothing when started is not a PASS: {}", r.out);
    r.has("test_nomain.py on python").has("runs no test when started");
    t.remove(&z("tests/test_nomain.py"));
    t.remove(&z("tests/test_ok.py"));
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.has("no tests: no test_*.py or *.Tests.ps1");
}

#[test]
fn a_test_that_writes_into_the_zone() {
    let t = card_tree("gate-writer");
    let writer = "import os, sys\n\nif __name__ == \"__main__\":\n    \
                  open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'out.txt'), 'w').write('x')\n    sys.exit(0)\n";
    t.write(&z("tests/test_writer.py"), writer);
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.has("zone changed during the gate run").has("tests 2/2 PASS");
    assert!(t.exists(&z("tests/out.txt")));
}

#[test]
fn planted_secrets() {
    let t = card_tree("gate-secrets");
    let (v1, v2) = (["Zq", "x9Lm2Pw7Rt"].concat(), ["AK", "IA", "QWERTYUIOPASDFGH"].concat());
    let v3 = ["MIIEow", "IBAAKCAQEA7x"].concat();
    let (word, key) = (["pass", "word"].concat(), ["api", "_key"].concat());
    t.write(&z("conf.py"), &format!("a = 1\ncfg = {{'{word}': '{v1}'}}\n# key: {v2}\n"));
    let kind = "RSA PRIVATE KEY-----";
    t.write(&z("id_rsa.txt"), &format!("-----BEGIN {kind}\n{v3}\n-----END {kind}\n"));
    let wide = format!("\u{feff}x\r\n{key}=\"{v1}\"\r\n");
    std::fs::write(t.p(&z("utf16.txt")), wide.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    std::fs::write(t.p(&z("blob.bin")), [0, 1, 2, 0, 255, 0]).unwrap();
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.has("gate: FAIL").matches(r"skipped \(binary or unknown encoding, not fully scanned\): .*blob\.bin");
    for place in ["conf.py:2 ", "conf.py:3 ", "id_rsa.txt:1 ", "utf16.txt:2 "] {
        r.has(place);
    }
    for v in [&v1, &v2, &v3] {
        assert!(!r.out.contains(v.as_str()), "secret value in stdout");
        assert!(!t.read(&receipt(C)).contains(v.as_str()), "secret value in gate.json");
    }
    for name in ["conf.py", "id_rsa.txt", "utf16.txt", "blob.bin"] {
        t.remove(&z(name));
    }
    // unquoted forms are caught; placeholders / variables are not
    let v4 = ["Hn4", "tR8wQ2zL"].concat();
    let (upper, token) = (key.to_uppercase(), ["to", "ken"].concat());
    let unquoted = format!(
        "{word}={v4}\n$env:{upper} = {v4}\nServer=db;User Id=sa;{}={v4};\n{token}: {v4}\n",
        ["Pass", "word"].concat()
    );
    t.write(&z("unquoted.txt"), &unquoted);
    let fine = format!("{word} = $env:DB_PASS\n{token}: <your-token>\n{key}=[MASKED]\n{word}: (Get-Secret db)\n");
    t.write(&z("placeholders.txt"), &fine);
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    for n in 1..5 {
        r.has(&format!("unquoted.txt:{n} "));
    }
    r.lacks("placeholders.txt").lacks(&v4);
    assert!(!t.read(&receipt(C)).contains(&v4));
    t.remove(&z("unquoted.txt"));
    t.remove(&z("placeholders.txt"));
    // session IDs are flagged too
    t.write(&z("ring.txt"), &["send to local", "_", "0f8fad5b-d9cb-469f-", "a165-70867728950e"].concat());
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.has("session-id");
    t.remove(&z("ring.txt"));
    t.gate("").ok().lacks("SECRET ").lacks("test FAIL");
    // a file changed after the gate -> intake shows OUTDATED
    t.write(&z("tool.py"), "print(2)\n");
    t.cmd("intake 001-fake", &[]).has("Gate: OUTDATED");
}

#[test]
fn missing_powershell_fails_a_powershell_test() {
    let t = card_tree("gate-nops");
    t.write(&z("tests/old.Tests.ps1"), "exit 0");
    let r = t.gate_on("", None, &no_powershell);
    assert_eq!(r.exit, 1);
    r.has("host ps7 not installed: 1 test file(s) cannot run");
    let missing = json(r#"{"file": "-", "host": "ps7", "version": "", "exit": -1, "result": "MISSING"}"#);
    assert!(rec(&t)["tests"].as_array().unwrap().contains(&missing));
    // a project with gate.hosts ps7 (a 2.0 config) and no PowerShell test needs no PowerShell
    t.remove(&z("tests/old.Tests.ps1"));
    t.set_cfg(|c| c["gate"]["hosts"] = json(r#"["ps7"]"#));
    t.gate_on("", None, &no_powershell).ok();
}

/// Which hosts a *.Tests.ps1 needs.
#[test]
fn hosts_of_powershell_tests() {
    let t = card_tree("gate-hosts");
    let full = t.p(&z("x.Tests.ps1"));
    let need = |path: &str| hosts_needed(&t.project(), path, &full).unwrap();
    let (tool, script) = ("tools/fake/tests/x.Tests.ps1", "scripts/process/tests/p.Tests.ps1");
    wf(&full, "#Requires -Version 7\nexit 0\n");
    assert_eq!(need(tool), ["ps7"], "default gate.hosts python: PowerShell tests need ps7");
    t.set_cfg(|c| c["gate"]["hosts"] = json(r#"["ps5", "ps7"]"#));
    assert_eq!(need(tool), ["ps5", "ps7"], "the #Requires line outside paths.scripts does not drop the ps5 run");
    assert_eq!(need(script), ["ps7"], "under paths.scripts with '#Requires -Version 7': ps7 only");
    wf(&full, "exit 0\n");
    assert_eq!(need(script), ["ps5", "ps7"], "under paths.scripts without the line: both");
    assert_eq!(hosts_needed(&t.project(), "a/test_x.py", "".as_ref()).unwrap(), ["python"]);
    assert_eq!(gate::default_run_hosts(&t.project()).unwrap(), ["python", "ps5", "ps7"]);
    t.set_cfg(|c| c["gate"]["hosts"] = json(r#"["current"]"#));
    t.gate("").refused(r"gate\.hosts may hold only python, ps5, ps7");
}

#[test]
fn powershell_test_runs_on_its_hosts() {
    let t = card_tree("gate-ps");
    t.remove(&z("tests/test_ok.py"));
    t.write(&z("tests/ok.Tests.ps1"), "Write-Output 'fine'; exit 0");
    t.gate("").ok();
    let g = rec(&t);
    assert_eq!(entries(&g), [(&*z("tests/ok.Tests.ps1"), "ps7", "PASS")]);
    assert!(g["tests"][0]["version"].as_str().unwrap().starts_with("7."));
    t.write(&z("tests/ok.Tests.ps1"), "Write-Output 'boom'; exit 3");
    let r = t.gate("");
    assert_eq!(r.exit, 1);
    r.matches(r"test FAIL: .*ok\.Tests\.ps1 on ps7 \(exit 3\)");
    t.set_cfg(|c| c["gate"]["hosts"] = json(r#"["ps5", "ps7"]"#));
    t.write(&z("tests/ok.Tests.ps1"), "#Requires -Version 7\nexit 0");
    let r = t.gate_on("", Some(&["python", "ps7"]), &fake_host);
    assert_eq!(r.exit, 1);
    r.has("gate: PARTIAL").matches(r"not run: .*ok\.Tests\.ps1 on ps5");
}

/// The hosts of this machine, when it has them: the words before the test file are right for the real program.
#[test]
fn installed_hosts_run_a_test() {
    for (name, file, body) in
        [("python", "tests/test_bad.py", TEST_FAIL), ("ps7", "tests/bad.Tests.ps1", "Write-Output 'boom'; exit 3")]
    {
        let Some(host) = resolve_host(name) else { continue };
        assert!(host.version.starts_with(if name == "python" { "3." } else { "7." }), "{host:?}");
        let t = card_tree("gate-real");
        t.write(&z(file), body);
        let r = t.gate_on("", Some(&[name]), &|_| Some(host.clone()));
        assert_eq!(r.exit, 1);
        r.has(&format!("{file} on {name} (exit 3)")).has("     boom\n");
        assert_eq!(rec(&t)["tests"].as_array().unwrap().len(), if name == "python" { 2 } else { 1 });
    }
}
