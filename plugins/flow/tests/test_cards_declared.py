"""test_cards_declared.py - gate.tests, the declared test commands of the config: run by gate through the platform
shell, listed in the receipt as cmd:<name>, required by release with the same list (tests_sha256). A project without
any test file can pass the gate with a declared command; without any test it cannot. Fake projects only.
Run: python -I -B tests/test_cards_declared.py"""
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import (PY, TEST_OK, Z1, CardCase, P, add_ticket, digest, main, new_card, rf, rj, run,  # noqa: E402
                      set_cfg, wf)

C = "001-fake"
DRY = [C, "--if-safe", "--as", "LEAD", "--dry-run"]


def set_tests(w, tests):
    def change(c):
        c["gate"]["hosts"] = ["python"]
        c["gate"]["tests"] = list(tests)
    set_cfg(w, change)


def receipt(w):
    return rj(P(w, "docs/cards/%s/receipts/gate.json" % C))


def py(code):
    return '%s -c "%s"' % (PY, code)


class Declared(CardCase):
    def cmd_tree(self, tag, tests=(), with_test_file=False):
        w = self.tree(tag)
        cd = new_card(w, C, (Z1,))
        wf(os.path.join(cd, "baseline.manifest"), "")
        wf(os.path.join(P(w, Z1), "tool.txt"), "a deliverable without any test file")
        if with_test_file:
            wf(os.path.join(P(w, Z1), "tests", "test_ok.py"), TEST_OK)
        set_tests(w, tests)
        return w

    def test_gate_runs_declared_commands(self):
        w = self.cmd_tree("decl-none")
        r = run("gate", [C, "--as", "BUILD"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("gate: FAIL", r.out)
        self.assertIn("no tests: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command", r.out)
        set_tests(w, [{"name": "unit", "run": "exit 0"}])
        r = run("gate", [C, "--as", "BUILD"], w)
        g = receipt(w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("gate: PASS", r.out)
        self.assertIn("tests 1/1 PASS (cmd)", r.out)
        self.assertEqual(len(g["tests"]), 1)
        self.assertEqual((g["tests"][0]["file"], g["tests"][0]["host"], g["tests"][0]["exit"], g["tests"][0]["result"]),
                         ("cmd:unit", "cmd", 0, "PASS"))
        self.assertRegex(g["tests_sha256"], "^[0-9a-f]{64}$")
        self.assertNotIn("exit 0", rf(P(w, "docs/cards/%s/receipts/gate.json" % C)), "the receipt has no command line")
        h1 = g["tests_sha256"]
        set_tests(w, [{"name": "unit", "run": "exit 3"}])
        r = run("gate", [C, "--as", "BUILD"], w)
        g = receipt(w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test FAIL: cmd:unit (exit 3)", r.out)
        self.assertEqual((g["result"], g["tests"][0]["exit"], g["tests"][0]["result"]), ("FAIL", 3, "FAIL"))
        self.assertNotEqual(g["tests_sha256"], h1, "tests_sha256 follows the gate.tests list")
        set_tests(w, [{"name": "native", "run": py("raise SystemExit(5)")}])
        r = run("gate", [C], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test FAIL: cmd:native (exit 5)", r.out)
        set_tests(w, [{"name": "err", "run": py("print('line one'); raise RuntimeError('boom')")}])
        r = run("gate", [C], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test FAIL: cmd:err", r.out)
        self.assertIn("last lines of cmd:err", r.out)
        self.assertIn("boom", r.out)
        # cwd
        wf(P(w, "sub dir/marker.txt"), "here")
        set_tests(w, [{"name": "where", "run": py("import os,sys; sys.exit(0 if os.path.isfile('marker.txt') else 1)"),
                       "cwd": "sub dir"}])
        r = run("gate", [C], w)
        self.assertEqual(r.exit, 0, "cwd: the command runs in <project root>/<cwd> (path with a space): " + r.out)
        set_tests(w, [{"name": "root", "run": py("import os,sys; sys.exit(0 if os.path.isfile("
                                                  "'.workflow/workflow.config.json') else 1)")}])
        self.assertEqual(run("gate", [C], w).exit, 0, "no cwd: the command runs in the project root")
        set_tests(w, [{"name": "gone", "run": "exit 0", "cwd": "no/such/folder"}])
        r = run("gate", [C], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test FAIL: cmd:gone", r.out)
        self.assertIn("not found in the project", r.out)

    def test_timeout_kills_the_command(self):
        w = self.cmd_tree("decl-slow", [{"name": "slow", "run": py("import time; time.sleep(60)"), "timeout_s": 2}])
        t0 = time.time()
        r = run("gate", [C], w)
        took = time.time() - t0
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test TIMEOUT: cmd:slow", r.out)
        self.assertEqual(receipt(w)["tests"][0]["result"], "TIMEOUT")
        self.assertLess(took, 40, "a 60 s command is killed after timeout_s")

    def test_refused_lists(self):
        w = self.cmd_tree("decl-bad")
        for name, tests, pattern in (
                ('cwd with ".."', [{"name": "a", "run": "exit 0", "cwd": "../outside"}],
                 r"cwd '\.\./outside' must be a plain relative path"),
                ("rooted cwd", [{"name": "a", "run": "exit 0", "cwd": "C:/Windows"}], "must be a plain relative path"),
                ("name with a space", [{"name": "two words", "run": "exit 0"}], r"gate\.tests name 'two words'"),
                ("same name twice", [{"name": "a", "run": "exit 0"}, {"name": "A", "run": "exit 0"}],
                 "holds the name 'A' twice"),
                ("no run", [{"name": "a", "run": " "}], r"gate\.tests 'a' has no run command"),
                ("timeout 0", [{"name": "a", "run": "exit 0", "timeout_s": 0}], r"timeout_s must be 1\.\.86400")):
            set_tests(w, tests)
            r = run("gate", [C], w)
            self.assertEqual(r.exit, 1, name + ": " + r.out)
            self.assertIn("REFUSED", r.out, name)
            self.assertRegex(r.out, pattern, name)

    def test_test_file_and_two_commands(self):
        w = self.cmd_tree("decl-both", [{"name": "unit", "run": "exit 0"}, {"name": "lint", "run": "exit 0"}], True)
        r = run("gate", [C], w)
        g = receipt(w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(g["tests"]), 3)
        self.assertRegex("|".join(t["file"] for t in g["tests"]), r"test_ok\.py\|cmd:unit\|cmd:lint")
        set_tests(w, [{"name": "unit", "run": "exit 0"}, {"name": "lint", "run": "exit 1"}])
        r = run("gate", [C], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("test FAIL: cmd:lint", r.out)
        self.assertIn("tests 2/3 PASS", r.out)

    def test_release_needs_the_declared_tests_of_the_current_config(self):
        t1 = [{"name": "unit", "run": "exit 0"}]
        w = self.cmd_tree("decl-rel", t1)
        dg = digest(w)
        add_ticket(w, C, 1, "LEAD", "BUILD", "BUILD", "DONE")
        add_ticket(w, C, 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg)
        self.assertEqual(run("gate", [C, "--as", "BUILD"], w).exit, 0)
        rec = P(w, "docs/cards/%s/receipts/gate.json" % C)
        good = rf(rec)

        def safe(name):
            r = run("release", DRY, w)
            self.assertEqual(r.exit, 0, name + ": " + r.out)
            self.assertIn("DRY RUN: all checks pass", r.out)

        def refused(name, pattern):
            r = run("release", DRY, w)
            self.assertEqual(r.exit, 1, name + ": " + r.out)
            self.assertRegex(r.out, pattern, name)

        safe("declared command only, gate PASS, review PASS (a project without test files can be released)")
        set_tests(w, [{"name": "unit", "run": "exit 0 & rem edited after the gate"}])
        refused("RED PROOF gate.tests changed since the gate", r"gate\.tests changed since the gate")
        set_tests(w, t1 + [{"name": "extra", "run": "exit 0"}])
        refused("RED PROOF a declared test added after the gate: no PASS entry",
                r"gate receipt has no PASS for the declared test 'extra' \(cmd:extra\)")
        refused("RED PROOF a declared test added after the gate: list changed", r"gate\.tests changed since the gate")
        set_tests(w, [])
        refused("RED PROOF every declared test removed after the gate", r"gate\.tests changed since the gate")
        set_tests(w, t1)
        safe("gate.tests back to the list the gate ran with")
        wf(rec, good.replace('"file": "cmd:unit"', '"file": "cmd:other"'))
        refused("RED PROOF receipt without the PASS entry of a declared test",
                "gate receipt has no PASS for the declared test 'unit'")
        wf(rec, re.sub(r'(?m)^\s*"tests_sha256": "[0-9a-f]{64}",\r?\n', "", good))
        refused("RED PROOF receipt without tests_sha256 while the config declares tests",
                r"gate\.tests changed since the gate")
        wf(rec, good.replace('"host": "cmd"', '"host": "python"'))
        refused("receipt entry with another host than cmd", "gate receipt has no PASS for the declared test 'unit'")
        wf(rec, good)
        safe("the receipt written by gate")
        set_tests(w, [{"name": "unit", "run": "exit 0", "cwd": "../x"}])
        refused("a gate.tests entry the config check refuses", r"gate\.tests: REFUSED")

    def test_old_receipt_without_tests_hash(self):
        t = self.release_tree("decl-old-receipt")
        r = run("release", DRY, t.w)
        self.assertEqual(r.exit, 0, "an old receipt without tests_sha256 + no gate.tests -> still SAFE: " + r.out)


if __name__ == "__main__":
    main()
