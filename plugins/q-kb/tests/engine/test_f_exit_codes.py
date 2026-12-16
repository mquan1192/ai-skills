"""F (3.1.0 item 7): exit code 3 = several nodes have the name, 4 = no node has it, both with candidates; 2 stays for errors."""
import json
import subprocess
import sys

from support import SKILL, Fixture
from core import LookupFailed, QError
import engine


class ExitCodeTests(Fixture):
    def cli(self, *args):
        self.store.db.commit()
        proc = subprocess.run([sys.executable, "-s", str(SKILL / "scripts/qkb.py"), "--root", str(self.root), *args, "--format", "json"],
                              text=True, encoding="utf-8", capture_output=True, timeout=60)
        return proc.returncode, json.loads(proc.stdout)

    def test_ambiguous_label_and_file_name(self):
        for args in (("related", "Authentication"), ("impact", "auth.md"), ("path", "auth.md", "src/audit.py"),
                     ("path", "src/audit.py", "auth.md")):
            code, data = self.cli(*args)
            self.assertEqual((code, data["code"], data["ok"]), (3, "AMBIGUOUS", False), args)
            paths = {c["path"] for c in data["candidates"]}
            self.assertTrue({"docs/auth.md", "docs/second/auth.md"} <= paths, data)
            self.assertEqual(data["candidate_count"], len(data["candidates"]))
        code, again = self.cli("related", data["candidates"][0]["id"])      # a candidate ID works as it is
        self.assertEqual(code, 0, again)

    def test_not_found_with_near_names(self):
        for args, near in ((("related", "UserServce"), "UserService"), (("impact", "audit_log.md"), None),
                           (("read", "Constraints"), "Constraints"), (("read", "docs/audit.md"), "AuditLogging"),
                           (("read", "Constraints", "--expand", "1"), "Constraints")):
            code, data = self.cli(*args)
            self.assertEqual((code, data["code"], data["name"]), (4, "NOT_FOUND", args[1]), data)
            if near:
                self.assertIn(near, [c["label"] for c in data["candidates"]], data)
        code, data = self.cli("related", "zzqqxxyy")
        self.assertEqual((code, data["candidates"]), (4, []))

    def test_like_wildcards_are_literal(self):
        self.assertEqual(self.cli("related", "%%%%")[1]["candidates"], [])
        self.assertEqual(self.cli("related", "____")[1]["candidates"], [])

    def test_other_codes_unchanged(self):
        self.assertEqual(self.cli("related", "docs/auth.md")[0], 0)
        code, data = self.cli("search", "zzqqxxyy")
        self.assertEqual((code, data["results"]), (0, []))
        self.assertEqual(self.cli("path", "src/audit.py", "docs/legacy.md")[0], 0)      # both known, no path: found = false
        self.assertEqual(self.cli("related", "docs/auth.md", "--depth", "9")[0], 2)
        section = self.store.rows("SELECT id FROM sections WHERE path='docs/audit.md'")[0]["id"]
        self.write("docs/audit.md", "# AuditLogging\nChanged.\n")
        self.assertEqual(self.cli("read", section)[0], 2)                                 # STALE is an error, not "not found"

    def test_small_budget_keeps_the_code(self):
        code, data = self.cli("related", "Authentication", "--max-chars", "200")
        self.assertEqual((code, data["code"]), (3, "AMBIGUOUS"), data)

    def test_still_a_qerror_and_router_probe_is_cheap(self):
        with self.assertRaises(QError):
            engine.resolve_node(self.store, "Authentication")
        with self.assertRaises(LookupFailed) as caught:
            engine.resolve_node(self.store, "UserServce", suggest=False)
        self.assertEqual(caught.exception.candidates, [])
