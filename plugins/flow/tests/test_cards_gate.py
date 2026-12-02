"""test_cards_gate.py - gate: secret scan (value never shown), test files of the zones (test_*.py on this Python,
*.Tests.ps1 on PowerShell when installed), hosts and PARTIAL, receipts/gate.json, OUTDATED after a change.
Fake projects only; fake secrets are assembled at run time so this file never matches the scan.
Run: python -I -B tests/test_cards_gate.py"""
import os
import re
import sys
import unittest
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import (TEST_FAIL, TEST_OK, Z1, CardCase, P, digest, gate, main, new_card, rf, rj, run,  # noqa: E402
                      set_cfg, wf)

C = "001-fake"
HAVE_PWSH = bool(gate.resolve_host("ps7"))


class Gate(CardCase):
    def setUp(self):
        self.w = self.tree("gate")
        self.cd = new_card(self.w, C, (Z1,))
        wf(os.path.join(self.cd, "baseline.manifest"), "")
        self.z = P(self.w, Z1)
        wf(os.path.join(self.z, "tool.py"), "print(1)\n")
        wf(os.path.join(self.z, "tests", "test_ok.py"), TEST_OK)
        self.rec = os.path.join(self.cd, "receipts", "gate.json")

    def gate(self, *extra):
        return run("gate", [C] + list(extra), self.w)

    def test_pass_receipt_and_partial(self):
        r = self.gate("--as", "BUILD")
        g = rj(self.rec)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("gate: PASS", r.out)
        self.assertIn("tests 1/1 PASS (python)", r.out)
        self.assertEqual(g["manifest_digest"], digest(self.w))
        self.assertEqual(g["result"], "PASS")
        self.assertEqual([(t["file"], t["host"], t["result"]) for t in g["tests"]],
                         [(Z1 + "/tests/test_ok.py", "python", "PASS")])
        self.assertRegex(g["at"], r"^\d{4}-\d\d-\d\dT\d{2}:\d{2}$")
        self.assertEqual(g["by"], "BUILD")
        for key in ("manifest_digest", "tests", "tests_sha256", "policy_sha256", "secrets", "skipped", "result", "by",
                    "at"):
            self.assertIn(key, g)
        # fewer hosts than a test file needs -> PARTIAL, never PASS
        r = self.gate("--hosts", "ps7")
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("gate: PARTIAL", r.out)
        self.assertIn("test_ok.py on python", r.out)
        self.assertEqual(rj(self.rec)["result"], "PARTIAL")
        self.refused(self.gate("--hosts", "nope"), "unknown host 'nope'")

    def test_failing_missing_and_mainless_tests(self):
        wf(os.path.join(self.z, "tests", "test_bad.py"), TEST_FAIL)
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        self.assertRegex(r.out, r"test FAIL: .*test_bad\.py on python \(exit 3\)")
        self.assertIn("boom", r.out, "last lines of the failing file")
        self.assertEqual(rj(self.rec)["result"], "FAIL")
        os.remove(os.path.join(self.z, "tests", "test_bad.py"))
        wf(os.path.join(self.z, "tests", "test_nomain.py"), "import unittest\n\nclass T(unittest.TestCase):\n"
                                                             "    def test_x(self):\n        self.fail()\n")
        r = self.gate()
        self.assertEqual(r.exit, 1, "a test file that runs nothing when started is not a PASS: " + r.out)
        self.assertIn("test_nomain.py on python", r.out)
        self.assertIn("runs no test when started", r.out)
        os.remove(os.path.join(self.z, "tests", "test_nomain.py"))
        os.remove(os.path.join(self.z, "tests", "test_ok.py"))
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("no tests: no test_*.py or *.Tests.ps1", r.out)

    def test_a_test_that_writes_into_the_zone(self):
        wf(os.path.join(self.z, "tests", "test_writer.py"),
           "import os, sys\n\nif __name__ == \"__main__\":\n"
           "    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'out.txt'), 'w').write('x')\n"
           "    sys.exit(0)\n")
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("zone changed during the gate run", r.out)

    def test_planted_secrets(self):
        v1 = "Zq" + "x9Lm2Pw7Rt"
        v2 = "AK" + "IA" + "QWERTYUIOPASDFGH"
        v3 = "MIIEow" + "IBAAKCAQEA7x"
        hdr = "-----BEGIN " + "RSA PRIVATE KEY-----"
        wf(os.path.join(self.z, "conf.py"), "a = 1\ncfg = {'pass" + "word': '" + v1 + "'}\n# key: " + v2 + "\n")
        wf(os.path.join(self.z, "id_rsa.txt"), hdr + "\n" + v3 + "\n-----END RSA PRIVATE KEY-----\n")
        wf(os.path.join(self.z, "utf16.txt"), "﻿x\r\napi_key=\"" + v1 + "\"\r\n", encoding="utf-16-le")
        with open(os.path.join(self.z, "blob.bin"), "wb") as handle:
            handle.write(bytes([0, 1, 2, 0, 255, 0]))
        r = self.gate()
        gt = rf(self.rec)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("gate: FAIL", r.out)
        for where in ("conf.py:2 ", "conf.py:3 ", "id_rsa.txt:1 ", "utf16.txt:2 "):
            self.assertIn(where, r.out)
        for v in (v1, v2, v3):
            self.assertNotIn(v, r.out, "secret value in stdout")
            self.assertNotIn(v, gt, "secret value in gate.json")
        self.assertRegex(r.out, r"skipped \(binary, not scanned\): .*blob\.bin")
        for name in ("conf.py", "id_rsa.txt", "utf16.txt", "blob.bin"):
            os.remove(os.path.join(self.z, name))
        # unquoted forms are caught; placeholders / variables are not
        v4 = "Hn4" + "tR8wQ2zL"
        unq = ["pass" + "word=" + v4, "$env:API" + "_KEY = " + v4, "Server=db;User Id=sa;Pass" + "word=" + v4 + ";",
               "to" + "ken: " + v4]
        wf(os.path.join(self.z, "unquoted.txt"), "\n".join(unq) + "\n")
        okay = ["pass" + "word = $env:DB_PASS", "to" + "ken: <your-token>", "api" + "_key=[MASKED]",
                "pass" + "word: (Get-Secret db)"]
        wf(os.path.join(self.z, "placeholders.txt"), "\n".join(okay) + "\n")
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        for n in range(1, 5):
            self.assertIn("unquoted.txt:%d " % n, r.out)
        self.assertNotIn("placeholders.txt", r.out)
        self.assertNotIn(v4, r.out)
        self.assertNotIn(v4, rf(self.rec))
        os.remove(os.path.join(self.z, "unquoted.txt"))
        os.remove(os.path.join(self.z, "placeholders.txt"))
        # session IDs are flagged too
        wf(os.path.join(self.z, "ring.txt"), "send to local" + "_" + str(uuid.uuid4()))
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("session-id", r.out)
        os.remove(os.path.join(self.z, "ring.txt"))
        r = self.gate()
        self.assertEqual(r.exit, 0, "clean again -> PASS: " + r.out)
        self.assertNotRegex(r.out, "SECRET |test FAIL")
        # a file changed after the gate -> intake shows OUTDATED
        wf(os.path.join(self.z, "tool.py"), "print(2)\n")
        self.assertIn("Gate: OUTDATED", run("intake", [C], self.w).out)

    def test_missing_powershell_fails_a_powershell_test(self):
        wf(os.path.join(self.z, "tests", "old.Tests.ps1"), "exit 0")
        real = gate.resolve_host
        gate.resolve_host = lambda name: None if name in ("ps5", "ps7") else real(name)
        try:
            r = self.gate()
        finally:
            gate.resolve_host = real
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("host ps7 not installed: 1 test file(s) cannot run", r.out)
        g = rj(self.rec)
        self.assertIn({"file": "-", "host": "ps7", "version": "", "exit": -1, "result": "MISSING"}, g["tests"])
        # a project with gate.hosts ps7 (a 2.0 config) and no PowerShell test needs no PowerShell
        os.remove(os.path.join(self.z, "tests", "old.Tests.ps1"))
        set_cfg(self.w, lambda c: c["gate"].update(hosts=["ps7"]))
        gate.resolve_host = lambda name: None if name in ("ps5", "ps7") else real(name)
        try:
            r = self.gate()
        finally:
            gate.resolve_host = real
        self.assertEqual(r.exit, 0, r.out)

    def test_hosts_of_powershell_tests(self):
        """Which hosts a *.Tests.ps1 needs (no PowerShell run needed for this)."""
        p = gate.core.Project(self.w)
        e = gate.core.Rec(path="tools/fake/tests/x.Tests.ps1", full=os.path.join(self.z, "x.Tests.ps1"))
        wf(e.full, "#Requires -Version 7\nexit 0\n")
        self.assertEqual(gate.hosts_needed(p, e), ["ps7"], "default gate.hosts python: PowerShell tests need ps7")
        set_cfg(self.w, lambda c: c["gate"].update(hosts=["ps5", "ps7"]))
        p = gate.core.Project(self.w)
        self.assertEqual(gate.hosts_needed(p, e), ["ps5", "ps7"],
                         "'#Requires -Version 7' outside paths.scripts does not drop the ps5 run")
        e2 = gate.core.Rec(path="scripts/process/tests/p.Tests.ps1", full=e.full)
        self.assertEqual(gate.hosts_needed(p, e2), ["ps7"], "under paths.scripts with '#Requires -Version 7': ps7 only")
        wf(e.full, "exit 0\n")
        self.assertEqual(gate.hosts_needed(p, e2), ["ps5", "ps7"], "under paths.scripts without the line: both")
        self.assertEqual(gate.hosts_needed(p, gate.core.Rec(path="a/test_x.py", full="")), ["python"])
        self.assertEqual(gate.default_run_hosts(p), ["python", "ps5", "ps7"])
        set_cfg(self.w, lambda c: c["gate"].update(hosts=["current"]))
        self.refused(self.gate(), r"gate\.hosts may hold only python, ps5, ps7")

    @unittest.skipUnless(HAVE_PWSH, "pwsh (PowerShell 7) not installed: *.Tests.ps1 runs not checked")
    def test_powershell_test_runs_on_pwsh(self):
        os.remove(os.path.join(self.z, "tests", "test_ok.py"))
        wf(os.path.join(self.z, "tests", "ok.Tests.ps1"), "Write-Output 'fine'; exit 0")
        r = self.gate()
        g = rj(self.rec)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual([(t["host"], t["result"]) for t in g["tests"]], [("ps7", "PASS")])
        self.assertRegex(g["tests"][0]["version"], r"^7\.")
        wf(os.path.join(self.z, "tests", "ok.Tests.ps1"), "Write-Output 'boom'; exit 3")
        r = self.gate()
        self.assertEqual(r.exit, 1, r.out)
        self.assertRegex(r.out, r"test FAIL: .*ok\.Tests\.ps1 on ps7 \(exit 3\)")
        set_cfg(self.w, lambda c: c["gate"].update(hosts=["ps5", "ps7"]))
        wf(os.path.join(self.z, "tests", "ok.Tests.ps1"), "#Requires -Version 7\nexit 0")
        r = self.gate("--hosts", "python,ps7")
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("gate: PARTIAL", r.out)
        self.assertTrue(re.search(r"not run: .*ok\.Tests\.ps1 on ps5", r.out), r.out)


if __name__ == "__main__":
    main()
