#!/usr/bin/env python3
"""test_scope.py - tests of scripts/cardflow/scope.py (flow.py scope-check): files changed since the card started
that lie outside its zones.

Usage: python -I -B tests/test_scope.py
The plugin folder is FLOW_PLUGIN_ROOT when set (red proof runs these tests on mutated copies), else the parent of
tests/. Every test works on a fake project in a temporary folder; the data in it is invented (demo card `001-demo`, zone
src/demo, files demo-*).
"""
import contextlib
import hashlib
import io
import json
import os
import subprocess
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import PLUGIN, SCRIPTS, CardCase, P, new_card, tree_hash, wf  # noqa: E402
from cardflow import scope  # noqa: E402

CARD = "001-demo"
ZONE = "src/demo"
NOW = time.time()
START = NOW - 3600            # the start point: time of baseline.manifest
OLD = NOW - 86400             # a file untouched since before the card started


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


class ScopeCase(CardCase):
    def setUp(self):
        self.w = self.tree("scope", solo=True)
        self.card = new_card(self.w, CARD, (ZONE,))
        self.base = os.path.join(self.card, "baseline.manifest")
        wf(self.base, "")
        for rel in ("docs/demo-old.md", "docs/process/demo-keep.md", "src/demo-keep.py"):
            self.put(rel, "old", OLD)
        self.age()
        os.utime(self.base, (START, START))

    def age(self):
        """Every file of the fake project is older than the start point (the project was made 'before the card')."""
        for base, _dirs, names in os.walk(self.w):
            for name in names:
                os.utime(os.path.join(base, name), (OLD, OLD))
        os.utime(self.base, (START, START))

    def put(self, rel, text="x", when=None):
        path = P(self.w, rel)
        wf(path, text)
        if when is not None:
            os.utime(path, (when, when))
        return path

    def baseline(self, *entries):
        wf(self.base, "".join("%s  %s\n" % (h, pth) for h, pth in entries))
        os.utime(self.base, (START, START))

    def go(self, *args):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = scope.main(list(args), self.w)
        return code, buf.getvalue()

    def outside(self, text):
        return sorted(l.split()[1] for l in text.splitlines() if l.startswith("OUTSIDE "))


class ScopeTests(ScopeCase):
    def test_clean_when_only_zone_files_changed(self):
        self.put(ZONE + "/demo-new.py")
        code, out = self.go(CARD)
        self.assertEqual(code, 0, out)
        self.assertIn("OK: no file changed outside the zones.", out)
        self.assertEqual(self.outside(out), [])

    def test_file_outside_zone_is_listed_and_exit_1(self):
        self.put(ZONE + "/demo-new.py")
        self.put("docs/demo-new.md")
        code, out = self.go(CARD)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.outside(out), ["docs/demo-new.md"])
        self.assertIn("FOUND: 1 file(s)", out)

    def test_sibling_folder_with_same_prefix_is_outside(self):
        self.put("src/demo-other/demo-a.py")
        code, out = self.go(CARD)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.outside(out), ["src/demo-other/demo-a.py"])

    def test_zone_match_ignores_case(self):
        self.put("SRC/Demo/demo-case.py")
        code, out = self.go(CARD)
        self.assertEqual(code, 0, out)

    def test_old_file_is_not_listed(self):
        self.put("docs/demo-untouched.md", "x", OLD)
        code, out = self.go(CARD)
        self.assertEqual(code, 0, out)

    def test_card_own_folder_is_allowed_other_card_folder_is_not(self):
        self.put("docs/cards/%s/log.md" % CARD, "line")
        self.put("docs/cards/002-demo-other/CARD.md", "other")
        code, out = self.go(CARD)
        self.assertEqual(self.outside(out), ["docs/cards/002-demo-other/CARD.md"])
        self.assertEqual(code, 1)

    def test_ignored_folders_trash_and_log_are_skipped(self):
        self.put("node_modules/demo-pkg/index.js")
        self.put(".git/demo-head")
        self.put(".workflow/trash/20260310/demo-gone.txt")
        self.put(".workflow/log/demo-step.jsonl")
        code, out = self.go(CARD)
        self.assertEqual(code, 0, out)

    def test_zones_ignore_from_config_is_used(self):
        from cardtest import set_cfg
        set_cfg(self.w, lambda c: c["zones"].update({"ignore": ["demo-cache"]}))
        self.age()
        self.put("docs/demo-cache/a.bin")
        self.put("node_modules/b.js")
        code, out = self.go(CARD)
        self.assertEqual(self.outside(out), ["node_modules/b.js"])

    def test_deleted_file_outside_zone_found_through_baseline(self):
        self.baseline((sha("gone"), "docs/demo-gone.md"), (sha("old"), "docs/demo-old.md"))
        code, out = self.go(CARD)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.outside(out), ["docs/demo-gone.md"])
        self.assertIn("OUTSIDE docs/demo-gone.md deleted", out)

    def test_baseline_file_outside_zone_changed_by_hash(self):
        self.baseline((sha("different"), "docs/demo-old.md"))
        code, out = self.go(CARD)
        self.assertEqual(code, 1, out)
        self.assertIn("OUTSIDE docs/demo-old.md changed", out)

    def test_deleted_file_inside_zone_is_not_reported(self):
        self.baseline((sha("gone"), ZONE + "/demo-gone.py"))
        code, out = self.go(CARD)
        self.assertEqual(code, 0, out)

    def test_since_option_overrides_baseline_time(self):
        self.put("docs/demo-new.md", "x", NOW - 7200)
        code, _out = self.go(CARD)
        self.assertEqual(code, 0)
        since = time.strftime("%Y-%m-%dT%H:%M", time.localtime(NOW - 10800))
        code, out = self.go(CARD, "--since", since)
        self.assertEqual(code, 1, out)
        self.assertIn("docs/demo-new.md", self.outside(out))

    def test_since_makes_baseline_optional(self):
        os.remove(self.base)
        self.put("docs/demo-new.md")
        since = time.strftime("%Y-%m-%dT%H:%M", time.localtime(NOW - 7200))
        code, out = self.go(CARD, "--since", since)
        self.assertEqual(code, 1, out)

    def test_read_only(self):
        self.put("docs/demo-new.md")
        before = tree_hash(self.w)
        self.go(CARD)
        self.go(CARD, "--json")
        self.assertEqual(tree_hash(self.w), before)


class InputTests(ScopeCase):
    def test_no_baseline_no_since_is_exit_2_with_fix(self):
        os.remove(self.base)
        code, out = self.go(CARD)
        self.assertEqual(code, 2, out)
        self.assertIn("baseline.manifest is missing", out)
        self.assertIn("--since", out)

    def test_bad_since_is_exit_2(self):
        code, out = self.go(CARD, "--since", "yesterday")
        self.assertEqual(code, 2, out)
        self.assertIn("YYYY-MM-DDTHH:MM", out)
        code, out = self.go(CARD, "--since", "2026-13-45T99:99")
        self.assertEqual(code, 2, out)

    def test_unknown_card_is_exit_2(self):
        code, out = self.go("999-demo-missing")
        self.assertEqual(code, 2, out)
        self.assertIn("not found", out)

    def test_link_in_the_tree_is_exit_2(self):
        target = os.path.join(os.path.dirname(self.w), "demo-link-target")
        os.makedirs(target)
        try:
            os.symlink(target, P(self.w, "docs/demo-link"), target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("cannot create a symbolic link here")
        code, out = self.go(CARD)
        self.assertEqual(code, 2, out)
        self.assertIn("junction / symlink", out)

    def test_card_without_name_is_exit_2(self):
        code, _out = self.go()
        self.assertEqual(code, 2)

    def test_out_folder_is_exit_2(self):
        code, out = self.go(CARD, "--out", self.w)
        self.assertEqual(code, 2, out)

    def test_out_existing_file_is_refused_and_kept(self):
        keep = P(self.w, "docs/demo-old.md")
        code, out = self.go(CARD, "--out", keep)
        self.assertEqual(code, 2, out)
        self.assertIn("already exists", out)
        with open(keep, encoding="utf-8") as handle:
            self.assertEqual(handle.read(), "old")

    def test_out_outside_the_project_is_refused_and_not_written(self):
        outside = os.path.join(os.path.dirname(self.w), "demo-scope-outside.txt")
        code, out = self.go(CARD, "--out", outside)
        self.assertEqual(code, 2, out)
        self.assertIn("inside the project", out)
        self.assertFalse(os.path.lexists(outside))


class OutputTests(ScopeCase):
    def test_json(self):
        self.put("docs/demo-new.md")
        code, out = self.go(CARD, "--json")
        self.assertEqual(code, 1)
        data = json.loads(out)
        self.assertEqual(data["card"], CARD)
        self.assertEqual([f["path"] for f in data["files"]], ["docs/demo-new.md"])
        self.assertEqual(data["files"][0]["kind"], "changed")
        self.assertEqual(data["count"], 1)
        self.assertIn(ZONE, data["zones"])

    def test_json_clean(self):
        code, out = self.go(CARD, "--json")
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out)["files"], [])

    def test_summary_is_capped_at_40_lines_and_out_file_has_all(self):
        for i in range(70):
            self.put("docs/demo-many/f%02d.md" % i)
        out_file = os.path.join(self.w, "demo-scope-report.txt")
        code, out = self.go(CARD, "--out", out_file)
        self.assertEqual(code, 1)
        self.assertLessEqual(len(out.splitlines()), 40, out)
        self.assertIn("more; full list: " + out_file, out)
        with open(out_file, encoding="utf-8") as handle:
            full = handle.read()
        self.assertEqual(full.count("OUTSIDE "), 70)

    def test_cap_without_out_says_how_to_get_the_rest(self):
        for i in range(70):
            self.put("docs/demo-many/f%02d.md" % i)
        code, out = self.go(CARD)
        self.assertLessEqual(len(out.splitlines()), 40, out)
        self.assertIn("rerun with --out <file>", out)

    def test_json_is_capped_and_under_30000_chars(self):
        for i in range(300):
            self.put("docs/demo-many/" + "long-name-" * 6 + "%03d.md" % i)
        code, out = self.go(CARD, "--json")
        self.assertLessEqual(len(out), 30000)
        data = json.loads(out)
        self.assertEqual(data["count"], 300)
        self.assertGreater(data["truncated"], 0)
        self.assertIn("--out", data["more"])

    def test_script_entry_with_root(self):
        self.put("docs/demo-new.md")
        script = os.path.join(SCRIPTS, "cardflow", "scope.py")
        proc = subprocess.run([sys.executable, "-I", "-B", script, "--root", self.w, CARD], capture_output=True,
                              timeout=120)
        text = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, text + proc.stderr.decode("utf-8", "replace"))
        self.assertIn("OUTSIDE docs/demo-new.md changed", text)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    for test, reason in result.skipped:
        print("[SKIP] %s: %s" % (test.id(), reason))
    print("ran %d test(s), %d skipped" % (result.testsRun, len(result.skipped)))
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
