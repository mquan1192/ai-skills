"""test_cards_preload.py - preload: CLAUDE.md, its @imports (not inside code, up to 5 levels, outside / missing
listed), .claude/rules/*.md without paths: counted, with paths: not counted, limits from config, exit codes,
read-only. Run: python -I -B tests/test_cards_preload.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CardCase, P, main, run, set_cfg, tree_hash, wf  # noqa: E402

from cardflow import preload  # noqa: E402


def size_of(out, rel):
    for line in out.splitlines():
        parts = line.split()
        if parts and parts[-1] == rel:
            return parts[0]
    return None


class Preload(CardCase):
    def project(self):
        w = self.tree("preload", solo=True)
        wf(P(w, "CLAUDE.md"), "Rules\n@docs/a.md\n`@docs/code.md`\n```\n@docs/fenced.md\n```\n@~/home.md\n"
                              "@docs/missing.md\n@../outside.md\n")
        wf(P(w, "docs/a.md"), "A @docs/b.md and @c.md\n")       # relative to docs/
        wf(P(w, "docs/c.md"), "C\n")
        wf(P(w, "docs/code.md"), "never counted\n")
        wf(P(w, "docs/fenced.md"), "never counted\n")
        wf(P(w, ".claude/rules/always.md"), "always loaded\n")
        wf(P(w, ".claude/rules/sub/also.md"), "---\nname: x\n---\nalso always\n")
        wf(P(w, ".claude/rules/scoped.md"), "---\npaths:\n  - \"src/**\"\n---\nonly for src\n")
        return w

    def test_counts_imports_and_rules(self):
        w = self.project()
        before = tree_hash(w)
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        o = r.out
        self.assertEqual(size_of(o, "CLAUDE.md"), str(os.path.getsize(P(w, "CLAUDE.md"))))
        self.assertIsNotNone(size_of(o, "docs/a.md"))
        self.assertIsNotNone(size_of(o, "docs/c.md"))
        self.assertIn("missing", o)
        self.assertEqual(size_of(o, "docs/docs/b.md"), "-", "relative to docs/: docs/docs/b.md is missing")
        self.assertEqual(size_of(o, "docs/missing.md"), "-")
        self.assertNotIn("code.md", o)
        self.assertNotIn("fenced.md", o)
        self.assertIn("outside, not measured", o)
        self.assertIsNotNone(size_of(o, ".claude/rules/always.md"))
        self.assertIsNotNone(size_of(o, ".claude/rules/sub/also.md"))
        self.assertIn("rule with paths:, not counted", o)
        self.assertEqual(size_of(o, ".claude/rules/scoped.md"), "-")
        total = sum(os.path.getsize(P(w, rel)) for rel in ("CLAUDE.md", "docs/a.md", "docs/c.md",
                                                            ".claude/rules/always.md", ".claude/rules/sub/also.md"))
        self.assertIn("loaded every turn %d bytes" % total, o)
        self.assertIn("preload: OK", o)
        self.assertEqual(tree_hash(w), before, "read-only")

    def test_warn_and_fail_limits(self):
        w = self.project()
        wf(P(w, "CLAUDE.md"), "a" * (27 * 1024))
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("preload: WARN", r.out)
        wf(P(w, "CLAUDE.md"), "a" * (31 * 1024))
        r = run("preload", [], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("preload: FAIL - CLAUDE.md above claude_md_max_kb", r.out)

    def test_total_limit_from_config(self):
        w = self.project()
        set_cfg(w, lambda c: c.__setitem__("preload", {"total_max_kb": 1}))
        wf(P(w, ".claude/rules/big.md"), "b" * 2048)
        r = run("preload", [], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("total above total_max_kb", r.out)
        set_cfg(w, lambda c: c.__setitem__("preload", {"total_max_kb": "x"}))
        r = run("preload", [], w)
        self.assertEqual(r.exit, 1)
        self.assertIn("REFUSED", r.out)

    def test_no_claude_md(self):
        w = self.tree("preload-none", solo=True)
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("CLAUDE.md 0 bytes", r.out)

    def test_import_cycle_and_depth(self):
        w = self.tree("preload-cycle", solo=True)
        wf(P(w, "CLAUDE.md"), "@l1.md\n")
        for i in range(1, 8):
            wf(P(w, "l%d.md" % i), "@l%d.md @CLAUDE.md\n" % (i + 1))
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIsNotNone(size_of(r.out, "l5.md"))
        self.assertIsNone(size_of(r.out, "l6.md"), "at most 5 levels below CLAUDE.md")
        self.assertEqual(r.out.count(" CLAUDE.md\n"), 1, "a cycle is measured once")

    def test_helpers(self):
        self.assertEqual(preload.imports_of("x @a.md, `@b.md` mail@" "c.org\n```\n" "@d.md\n```\n@e/f.md."),
                         ["a.md", "e/f.md"])
        self.assertTrue(preload.has_paths_key("---\npaths: [\"a/**\"]\n---\n"))
        self.assertFalse(preload.has_paths_key("text\n---\npaths: x\n---\n"))
        self.assertFalse(preload.has_paths_key("---\nname: p\n  paths: nested\n---\n"))


if __name__ == "__main__":
    main()
