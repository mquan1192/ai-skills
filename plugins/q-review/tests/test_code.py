"""Tests of the code review skill: scripts/change_set.py and the structure of skills/code/SKILL.md.

Run from the repository root:  python -I -B plugins/q-review/tests/test_code.py
Standard library only. Red proof: REVIEW_PLUGIN_DIR=<a changed copy of plugins/q-review> runs the same tests on that copy
(tests/red_proof_change_set.py does this). The SKILL.md tests are skipped while that file does not exist.
"""
import ast
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("REVIEW_PLUGIN_DIR") or os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "code")
SCRIPT = os.path.join(SKILL, "scripts", "change_set.py")
SKILL_MD = os.path.join(SKILL, "SKILL.md")
ENV = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
HAVE_GIT = shutil.which("git") is not None
STDLIB_OK = {"argparse", "difflib", "fnmatch", "hashlib", "json", "os", "re", "subprocess", "sys", "__future__"}


def run(*args, cwd=None):
    proc = subprocess.run([sys.executable, "-I", "-B", SCRIPT] + list(args), cwd=cwd, env=ENV,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return proc.returncode, proc.stdout.decode("utf-8", "replace"), proc.stderr.decode("utf-8", "replace")


def put(root, rel, content):
    path = os.path.join(root, *rel.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as handle:
        handle.write(content if isinstance(content, bytes) else content.encode("utf-8"))


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="cs-test-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.old = os.path.join(self.tmp, "before")
        self.new = os.path.join(self.tmp, "after")
        os.makedirs(self.old)
        os.makedirs(self.new)

    def p(self, name):
        return os.path.join(self.tmp, name)

    def sample(self):
        """before/after with one added, one changed, one removed, one binary change, one same."""
        put(self.old, "same.txt", "keep\n")
        put(self.old, "src/change.py", "a\nb\nc\n")
        put(self.old, "gone.txt", "x\ny\n")
        put(self.old, "img.bin", b"\0\1\2")
        put(self.new, "same.txt", "keep\n")
        put(self.new, "src/change.py", "a\nB\nc\nd\n")
        put(self.new, "added.txt", "1\n2\n3\n")
        put(self.new, "img.bin", b"\0\1\3")


class DirsMode(Base):
    def test_add_change_remove_counts(self):
        self.sample()
        code, out, err = run("--dirs", self.old, self.new)
        self.assertEqual(code, 0, err)
        self.assertEqual(out.splitlines()[0].startswith("change_set: "), True)
        self.assertIn("4 file(s): 1 added, 2 changed, 1 removed; +5 -3 lines", out.splitlines()[0])
        lines = out.splitlines()
        self.assertIn("A added.txt (+3)", lines)
        self.assertIn("M src/change.py (+2 -1)", lines)
        self.assertIn("D gone.txt (-2)", lines)
        self.assertIn("M img.bin (binary)", lines)
        self.assertNotIn("same.txt", out)
        paths = [l.split()[1] for l in lines[1:]]
        self.assertEqual(paths, sorted(paths))

    def test_removed_only_is_reported(self):
        put(self.old, "only.txt", "q\n")
        put(self.new, "keep.txt", "k\n")
        put(self.old, "keep.txt", "k\n")
        code, out, _ = run("--dirs", self.old, self.new)
        self.assertEqual(code, 0)
        self.assertIn("D only.txt (-1)", out)

    def test_exclude_and_skip_dirs(self):
        put(self.new, "a.log", "x\n")
        put(self.new, "keep/b.txt", "x\n")
        put(self.new, ".git/config", "x\n")
        put(self.new, "node_modules/m/i.js", "x\n")
        put(self.new, "pkg/__pycache__/c.pyc", "x\n")
        put(self.new, ".venv/v.txt", "x\n")
        code, out, _ = run("--dirs", self.old, self.new, "--exclude", "*.log")
        self.assertEqual(code, 0)
        self.assertIn("1 file(s)", out)
        self.assertIn("A keep/b.txt (+1)", out)
        for bad in (".git", "node_modules", "__pycache__", ".venv", "a.log"):
            self.assertNotIn(bad, out)

    def test_exclude_repeatable_and_path_glob(self):
        put(self.new, "docs/a.md", "x\n")
        put(self.new, "src/b.py", "x\n")
        put(self.new, "src/c.txt", "x\n")
        code, out, _ = run("--dirs", self.old, self.new, "--exclude", "docs/*", "--exclude", "*.txt")
        self.assertEqual(code, 0)
        self.assertIn("A src/b.py", out)
        self.assertNotIn("docs", out)
        self.assertNotIn("c.txt", out)

    def test_empty_set_exit_1(self):
        put(self.old, "a.txt", "same\n")
        put(self.new, "a.txt", "same\n")
        code, out, err = run("--dirs", self.old, self.new)
        self.assertEqual(code, 1)
        self.assertIn("nothing changed between A and B", err)
        self.assertIn("Fix:", err)

    def test_patch_written(self):
        self.sample()
        patch = self.p("c.diff")
        code, _, err = run("--dirs", self.old, self.new, "--patch", patch)
        self.assertEqual(code, 0, err)
        with open(patch, encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("--- a/src/change.py", text)
        self.assertIn("+B", text)
        self.assertIn("--- /dev/null", text)
        self.assertIn("Binary file img.bin changed", text)

    def test_missing_folder_exit_2(self):
        code, _, err = run("--dirs", self.old, self.p("nope"))
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)


class ManifestMode(Base):
    H = {c: c * 64 for c in "abcd"}

    def write(self, name, text):
        path = self.p(name)
        put(self.tmp, name, text)
        return path

    def test_format_a_with_removed_hash(self):
        H = self.H
        old = self.write("o.txt", "# c\n%s  a.txt\n%s  b.txt\n\n%s  c.txt\n" % (H["a"], H["b"], H["c"]))
        new = self.write("n.txt", "%s  a.txt\n%s  b.txt\n-  c.txt\n%s  d.txt\n" % (H["a"], H["c"], H["d"]))
        code, out, err = run("--manifest", old, new)
        self.assertEqual(code, 0, err)
        lines = out.splitlines()
        self.assertIn("no line counts", lines[0])
        self.assertIn("1 added, 1 changed, 1 removed", lines[0])
        self.assertEqual(lines[1:], ["M b.txt", "D c.txt", "A d.txt"])

    def test_format_b_json_files(self):
        H = self.H
        old = self.write("o.json", json.dumps({"version": 1, "files": {"a": {"sha256": H["a"]}, "b": {"sha256": H["b"]}}}))
        new = self.write("n.json", json.dumps({"files": {"a": {"sha256": H["a"]}, "b": {"sha256": H["c"]}}}))
        code, out, _ = run("--manifest", old, new)
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[1:], ["M b"])

    def test_format_c_json_map(self):
        H = self.H
        old = self.write("o.json", json.dumps({"a": H["a"]}))
        new = self.write("n.json", json.dumps({"a": H["a"], "z": H["d"]}))
        code, out, _ = run("--manifest", old, new)
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[1:], ["A z"])

    def test_mixed_formats(self):
        H = self.H
        old = self.write("o.txt", "%s  a\n" % H["a"])
        new = self.write("n.json", json.dumps({"a": H["b"]}))
        code, out, _ = run("--manifest", old, new)
        self.assertEqual((code, out.splitlines()[1:]), (0, ["M a"]))

    def test_identical_exit_1(self):
        old = self.write("o.txt", "%s  a\n" % self.H["a"])
        code, _, err = run("--manifest", old, old)
        self.assertEqual(code, 1)
        self.assertIn("Fix:", err)

    def test_bad_manifest_exit_2(self):
        good = self.write("g.txt", "%s  a\n" % self.H["a"])
        for name, text in (("bad1.txt", "not a manifest line\n"), ("bad2.txt", "zz  a\n"),
                           ("bad3.json", "{broken"), ("bad4.json", json.dumps({"a": 5}))):
            code, _, err = run("--manifest", good, self.write(name, text))
            self.assertEqual(code, 2, name)
            self.assertIn("Fix:", err, name)
            self.assertIn("rule:", err, name)

    def test_missing_file_exit_2(self):
        good = self.write("g.txt", "%s  a\n" % self.H["a"])
        code, _, err = run("--manifest", good, self.p("absent.txt"))
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)


class SnapshotMode(Base):
    def test_dry_run_writes_nothing(self):
        put(self.new, "a.txt", "1\n")
        put(self.new, ".git/x", "1\n")
        target = self.p("snap.txt")
        code, out, _ = run("--snapshot", self.new)
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("change_set: snapshot of 1 file(s) in "))
        self.assertIn("dry run, nothing written. To write:", out)
        self.assertIn("--write", out)
        self.assertFalse(os.path.exists(target))
        self.assertEqual(sorted(os.listdir(self.tmp)), ["after", "before"])

    def test_write_round_trip(self):
        self.sample()
        snap = self.p("snap.txt")
        code, _, err = run("--snapshot", self.old, "--write", snap)
        self.assertEqual(code, 0, err)
        with open(snap, encoding="utf-8") as handle:
            rows = handle.read().splitlines()
        self.assertEqual([r.split("  ", 1)[1] for r in rows], sorted(r.split("  ", 1)[1] for r in rows))
        self.assertTrue(all(re.match(r"^[0-9a-f]{64}  \S", r) for r in rows))
        after = self.p("after.txt")
        run("--snapshot", self.new, "--write", after)
        code, out, _ = run("--manifest", snap, after)
        self.assertEqual(code, 0)
        self.assertIn("A added.txt", out)
        self.assertIn("D gone.txt", out)
        self.assertIn("M src/change.py", out)
        code, _, _ = run("--manifest", snap, snap)
        self.assertEqual(code, 1)

    def test_write_existing_refused(self):
        put(self.new, "a.txt", "1\n")
        snap = self.p("snap.txt")
        put(self.tmp, "snap.txt", "keep me")
        code, _, err = run("--snapshot", self.new, "--write", snap)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        with open(snap) as handle:
            self.assertEqual(handle.read(), "keep me")

    def test_write_without_snapshot_exit_2(self):
        code, _, err = run("--dirs", self.old, self.new, "--write", self.p("w.txt"))
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)


class Options(Base):
    def test_exactly_one_mode(self):
        for args in ([], ["--dirs", self.old, self.new, "--snapshot", self.old]):
            code, _, err = run(*args)
            self.assertEqual(code, 2, args)
            self.assertIn("Fix:", err)

    def test_patch_with_manifest_exit_2(self):
        put(self.tmp, "m.txt", "%s  a\n" % ("a" * 64))
        code, _, err = run("--manifest", self.p("m.txt"), self.p("m.txt"), "--patch", self.p("p.diff"))
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)

    def test_existing_full_and_patch_refused(self):
        self.sample()
        for opt in ("--full", "--patch"):
            target = self.p("exists.txt")
            put(self.tmp, "exists.txt", "keep me")
            code, out, err = run("--dirs", self.old, self.new, opt, target)
            self.assertEqual(code, 2, opt)
            self.assertIn("Fix:", err)
            self.assertEqual(out, "")
            with open(target) as handle:
                self.assertEqual(handle.read(), "keep me")

    def test_full_written_and_path_printed(self):
        self.sample()
        full = self.p("full.txt")
        code, out, _ = run("--dirs", self.old, self.new, "--full", full)
        self.assertEqual(code, 0)
        self.assertIn("full list: " + full, out)
        with open(full, encoding="utf-8") as handle:
            lines = handle.read().splitlines()
        self.assertTrue(lines[0].startswith("change_set: "))
        self.assertEqual(len(lines), 5)

    def test_bad_rev_and_bad_ui(self):
        code, _, err = run("--git", "--evil", "--root", self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        code, _, err = run("--ui", "xx", "--dirs", self.old, self.new)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)

    def test_ui_vi(self):
        self.sample()
        code, out, _ = run("--dirs", self.old, self.new, "--ui", "vi")
        self.assertEqual(code, 0)
        self.assertIn("thêm", out.splitlines()[0])
        code, _, err = run("--dirs", self.old, self.p("nope"), "--ui", "vi")
        self.assertEqual(code, 2)
        self.assertIn("Sửa:", err)


class Caps(Base):
    def many(self, count=2000):
        for i in range(count):
            put(self.new, "dir_%02d/%s_%04d.txt" % (i % 20, "long_name_" * 6, i), "x\n")

    def test_default_output_capped_with_more_line(self):
        self.many()
        code, out, _ = run("--dirs", self.old, self.new)
        self.assertEqual(code, 0)
        lines = out.splitlines()
        self.assertLessEqual(len(lines), 40)
        self.assertLessEqual(len(out.encode("utf-8")), 4096)
        self.assertTrue(lines[0].startswith("change_set: 2000 file(s)"))
        more = [l for l in lines if l.startswith("... ") and "more line(s). All of them: " in l]
        self.assertEqual(len(more), 1)
        self.assertIn("--full", more[0])
        self.assertIn("--dirs", more[0])
        shown = len(lines) - 2
        self.assertIn("... %d more line(s)" % (2000 - shown), more[0])

    def test_small_set_not_cut(self):
        self.sample()
        code, out, _ = run("--dirs", self.old, self.new)
        self.assertNotIn("more line(s)", out)

    def test_json_valid_and_capped(self):
        self.many()
        code, out, _ = run("--dirs", self.old, self.new, "--json")
        self.assertEqual(code, 0)
        self.assertLessEqual(len(out), 30000)
        data = json.loads(out)
        self.assertTrue(data["truncated"])
        self.assertEqual(data["total_files"], 2000)
        self.assertLess(len(data["files"]), 2000)
        self.assertTrue(data["summary"].startswith("change_set: "))
        paths = [f["path"] for f in data["files"]]
        self.assertEqual(paths, sorted(paths))

    def test_json_small_not_truncated(self):
        self.sample()
        code, out, _ = run("--dirs", self.old, self.new, "--json")
        data = json.loads(out)
        self.assertFalse(data["truncated"])
        by = {f["path"]: f for f in data["files"]}
        self.assertEqual(by["src/change.py"]["added"], 2)
        self.assertEqual(by["src/change.py"]["removed"], 1)
        self.assertEqual(by["gone.txt"]["status"], "D")
        self.assertTrue(by["img.bin"]["binary"])


class Source(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location("change_set_under_test", SCRIPT)
        cls.mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.mod)

    def test_msg_key_parity(self):
        self.assertEqual(sorted(self.mod.MSG["en"]), sorted(self.mod.MSG["vi"]))
        self.assertEqual(set(self.mod.MSG), {"en", "vi"})

    def test_vietnamese_has_diacritics(self):
        self.assertTrue(re.search(r"[ăâêôơưđ]", self.mod.MSG["vi"]["summary"]))
        self.assertIn("Sửa:", self.mod.MSG["vi"]["empty"])

    def test_every_error_has_fix_and_rule(self):
        for ui, table in self.mod.MSG.items():
            for key, text in table.items():
                if key.startswith("err_") or key == "empty":
                    self.assertTrue("Fix:" in text or "Sửa:" in text, (ui, key))
                    self.assertTrue("rule:" in text or "quy tắc:" in text, (ui, key))

    def test_standard_library_only(self):
        with open(SCRIPT, encoding="utf-8") as handle:
            tree = ast.parse(handle.read())
        names = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                names.update(a.name.split(".")[0] for a in node.names)
            elif isinstance(node, ast.ImportFrom):
                names.add((node.module or "").split(".")[0])
        self.assertEqual(sorted(names - STDLIB_OK), [])
        self.assertTrue(names)

    def test_caps_constants(self):
        self.assertEqual(self.mod.OUTPUT_CAP, 30000)
        self.assertEqual(self.mod.LINE_CAP, 40)
        self.assertEqual(self.mod.BYTE_CAP, 4096)


@unittest.skipUnless(HAVE_GIT and not os.environ.get("CS_NO_GIT"), "git is not on PATH (or CS_NO_GIT is set)")
class GitMode(unittest.TestCase):
    """One repository for the whole class (git is slow on some machines); gc.auto=0 and maintenance.auto=false keep
    a detached git process from lingering; the tests run in name order:
    test_1 (clean tree), test_2 (dirty tree), test_3 (a second commit)."""

    @classmethod
    def git(cls, *args):
        # output goes to temporary files, not pipes: git commit can leave a detached process that keeps a pipe open
        cmd = ["git", "-c", "user.email=t@" "example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false",
               "-c", "core.autocrlf=false", "-c", "gc.auto=0", "-c", "maintenance.auto=false", "-C", cls.repo] + list(args)
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            code = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=out, stderr=err, timeout=120).returncode
            err.seek(0)
            assert code == 0, err.read()
            out.seek(0)
            return out.read().decode("utf-8", "replace")

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="cs-git-")
        cls.repo = os.path.join(cls.tmp, "repo")
        os.makedirs(cls.repo)
        cls.git("init", "-q")
        put(cls.repo, "keep.txt", "k\n")
        put(cls.repo, "edit.txt", "1\n2\n3\n")
        put(cls.repo, "gone.txt", "g1\ng2\n")
        put(cls.repo, "old_name.txt", "".join("line %d\n" % i for i in range(20)))
        put(cls.repo, "bin.dat", b"\0\1\2\3")
        cls.git("add", "-A")
        cls.git("commit", "-q", "-m", "base")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, True)

    def test_1_errors_and_clean_tree(self):
        code, _, err = run("--git", "--root", self.repo)
        self.assertEqual(code, 1)
        self.assertIn("Fix:", err)
        code, _, err = run("--git", "no-such-rev", "--root", self.repo)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        plain = os.path.join(self.tmp, "plain")
        os.makedirs(plain)
        code, _, err = run("--git", "--root", plain)
        self.assertEqual(code, 2)
        self.assertIn("Fix: use --dirs OLD NEW", err)
        self.assertIn("--manifest OLD NEW", err)

    def test_2_work_tree_changes_and_patch(self):
        put(self.repo, "edit.txt", "1\nTWO\n3\n4\n")
        os.remove(os.path.join(self.repo, "gone.txt"))
        os.rename(os.path.join(self.repo, "old_name.txt"), os.path.join(self.repo, "new_name.txt"))
        put(self.repo, "bin.dat", b"\0\1\2\4")
        put(self.repo, "fresh.txt", "a\nb\n")      # untracked = added
        self.git("add", "old_name.txt", "new_name.txt")
        code, out, err = run("--git", "--root", self.repo)
        self.assertEqual(code, 0, err)
        lines = out.splitlines()
        self.assertTrue(lines[0].startswith("change_set: 5 file(s)"), lines[0])
        self.assertIn("1 renamed", lines[0])
        self.assertIn("M edit.txt (+2 -1)", lines)
        self.assertIn("D gone.txt (-2)", lines)
        self.assertIn("A fresh.txt (+2)", lines)
        self.assertIn("M bin.dat (binary)", lines)
        self.assertIn("R old_name.txt -> new_name.txt (+0 -0)", lines)
        patch = os.path.join(self.tmp, "g.diff")
        code, _, err = run("--git", "--root", self.repo, "--patch", patch)
        self.assertEqual(code, 0, err)
        with open(patch, encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("+TWO", text)
        self.assertIn("b/fresh.txt", text)
        self.assertIn("+a", text)
        self.assertIn("Binary file bin.dat changed", text)
        code, _, err = run("--git", "--root", self.repo, "--patch", patch)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)

    def test_3_rev_argument(self):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "second")
        code, out, _ = run("--git", "HEAD~1", "--root", self.repo)
        self.assertEqual(code, 0)
        self.assertIn("M edit.txt (+2 -1)", out)
        code, _, _ = run("--git", "--root", self.repo)
        self.assertEqual(code, 1)


@unittest.skipUnless(HAVE_GIT and not os.environ.get("CS_NO_GIT"), "git is not on PATH (or CS_NO_GIT is set)")
class GitExternalDiff(unittest.TestCase):
    """A diff.external / textconv program set in the repository config must never run (it could be any program):
    change_set.py asks git for plain diffs (--no-ext-diff --no-textconv)."""

    @classmethod
    def git(cls, *args):
        cmd = ["git", "-c", "user.email=t@" "example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false",
               "-c", "core.autocrlf=false", "-c", "gc.auto=0", "-c", "maintenance.auto=false", "-C", cls.repo] + list(args)
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            code = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=out, stderr=err, timeout=120).returncode
            err.seek(0)
            assert code == 0, err.read()

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="cs-ext-")
        cls.repo = os.path.join(cls.tmp, "repo")
        os.makedirs(cls.repo)
        cls.marker = os.path.join(cls.tmp, "demo-marker.txt")
        cls.hook = os.path.join(cls.tmp, "demo_diff_tool.py")
        with open(cls.hook, "w", encoding="utf-8") as handle:
            handle.write("import sys\nopen(%r, 'a').write('ran\\n')\nsys.stdout.write('demo\\n')\n" % cls.marker)
        tool = '"%s" "%s"' % (sys.executable.replace("\\", "/"), cls.hook.replace("\\", "/"))
        cls.git("init", "-q")
        cls.git("config", "diff.external", tool)
        cls.git("config", "diff.demo.textconv", tool)
        put(cls.repo, ".gitattributes", "*.txt diff=demo\n")
        put(cls.repo, "edit.txt", "1\n2\n3\n")
        cls.git("add", "-A")
        cls.git("commit", "-q", "-m", "base")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, True)

    def test_external_diff_and_textconv_do_not_run(self):
        put(self.repo, "edit.txt", "1\nTWO\n3\n")
        patch = os.path.join(self.tmp, "ext.diff")
        code, out, err = run("--git", "--root", self.repo, "--patch", patch)
        self.assertEqual(code, 0, err)
        self.assertIn("M edit.txt (+1 -1)", out.splitlines())
        self.assertFalse(os.path.exists(self.marker), "the configured diff program ran")
        with open(patch, encoding="utf-8") as handle:
            self.assertIn("+TWO", handle.read())


class SkillStructure(unittest.TestCase):
    def setUp(self):
        if not os.path.isfile(SKILL_MD):
            self.skipTest("skills/code/SKILL.md does not exist yet")
        with open(SKILL_MD, encoding="utf-8") as handle:
            self.text = handle.read()
        m = re.match(r"^---\r?\n(.*?)\r?\n---\r?\n(.*)$", self.text, re.S)
        self.assertTrue(m, "no frontmatter")
        self.front, self.body = m.group(1), m.group(2)

    def field(self, name):
        m = re.search(r"^%s[:]\s*(.+)$" % name, self.front, re.M)
        self.assertTrue(m, "no %s in frontmatter" % name)
        return m.group(1).strip().strip("\"'")

    def test_name(self):
        self.assertEqual(self.field("name"), "code")

    def test_description(self):
        desc = self.field("description")
        self.assertLessEqual(len(desc), 300)  # 2.3 a2 description is 295 characters
        self.assertGreaterEqual(len(desc.split(" | ")), 2)

    def test_body_length(self):
        self.assertLessEqual(len(self.text.splitlines()), 200)

    def test_links_resolve(self):
        for target in re.findall(r"\[[^\]]*\]\(([^)\s]+)\)", self.text):
            if re.match(r"^(https?:|mailto:|#)", target):
                continue
            path = os.path.normpath(os.path.join(SKILL, target.split("#")[0]))
            self.assertTrue(os.path.exists(path), "broken link: " + target)

    def test_read_only_and_two_axes(self):
        low = self.text.lower()
        self.assertIn("read-only", low)
        self.assertRegex(low, r"\brules\b")
        self.assertRegex(low, r"\brequirements\b")

    def test_check_cmd_guarded(self):
        # check_cmd is shown verbatim first, runs only on the user's
        # explicit call or confirmation, and comes from the config as it was before the change.
        low = re.sub(r"\s+", " ", self.text.lower())
        self.assertNotIn("run `check_cmd` if set, while they work", low)
        self.assertRegex(low, r"`check_cmd`[^.]*\bverbatim\b[^.]*\bbefore\b[^.]*\brun")
        self.assertRegex(low, r"\bby name\b[^.]*\bconfirm")
        self.assertRegex(low, r"\bbefore the change\b")
        self.assertRegex(low, r"\bskip\b[^.]*`\.review/review\.config\.json`")


CODE_CHECKER = os.path.join(SKILL, "scripts", "check_report.py")
CODE_REPORT_OK = """# Code review: card 1

## Axis S
| Item | Verdict | Evidence | Note |
|---|---|---|---|
| AC-1 | Met | src/a.py:10 | |
| AC-2 | Not met | test_b | |
| AC-3 | Not checked | none | no test |

## Axis R
| ID | Severity | Rule | Location | Quote | Fix |
|---|---|---|---|---|---|
| CR-01 | Major | CLAUDE.md section 2 | src/a.py:12 | `x = 1` | rename |

## Not reviewed, with reason
- docs/big.bin: binary file.
"""


def run_code_checker(text):
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "r.md")
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        proc = subprocess.run([sys.executable, "-I", "-B", CODE_CHECKER, path], env=ENV,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")


class CodeReportChecker(unittest.TestCase):
    """Item #5 for q-review:code: citation rule and the Not reviewed section."""

    def test_good_report_passes(self):
        rc, out = run_code_checker(CODE_REPORT_OK)
        self.assertEqual(rc, 0, out)
        self.assertNotIn("CHECK", out)

    def test_finding_without_file_line_fails(self):
        rc, out = run_code_checker(CODE_REPORT_OK.replace("src/a.py:12", "src/a.py"))
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL C03", out)

    def test_met_without_evidence_fails(self):
        rc, out = run_code_checker(CODE_REPORT_OK.replace("src/a.py:10", "author says so"))
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL C04", out)

    def test_wrong_cell_count_and_severity_fail(self):
        rc, out = run_code_checker(CODE_REPORT_OK.replace("| rename |", "| rename | extra |").replace("Major", "Huge"))
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL C01", out)

    def test_old_heading_is_a_check_and_missing_is_a_check(self):
        rc, out = run_code_checker(CODE_REPORT_OK.replace("Not reviewed, with reason", "NOT CHECKED"))
        self.assertEqual((rc, "CHECK C05" in out), (0, True), out)
        rc, out = run_code_checker(CODE_REPORT_OK.replace("Not reviewed, with reason", "Other"))
        self.assertEqual((rc, "CHECK C05" in out), (0, True), out)

    def test_unreadable_file_exits_2(self):
        proc = subprocess.run([sys.executable, "-I", "-B", CODE_CHECKER, os.path.join(tempfile.gettempdir(), "no-such-r.md")],
                              env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(proc.returncode, 2)


def reference(name, skill="code"):
    with open(os.path.join(PLUGIN, "skills", skill, "references", name), encoding="utf-8") as handle:
        return handle.read()


def skill_text():
    with open(SKILL_MD, encoding="utf-8") as handle:
        return handle.read()


class ReferenceTexts(unittest.TestCase):
    """What the reference files of the code skill must keep saying; no script runs here."""

    def merge_rules(self, name, low, blocks):
        """The rules of one file: an index row per rule, sorted by impact inside each block, a wrong and a right way."""
        text = reference(name)
        ids = re.findall(r"^\| (M\d+) \| (Critical|High|Medium) \|", text, re.M)
        self.assertGreaterEqual(len(ids), low)
        self.assertEqual(sorted(i[0] for i in ids), sorted(re.findall(r"^### (M\d+) ", text, re.M)))
        order = ["Critical", "High", "Medium"]
        for inside in blocks:
            block = [order.index(i[1]) for i in ids if inside(int(i[0][1:]))]
            self.assertEqual(block, sorted(block))
        for mid, impact in ids:
            block = text.split("### %s · %s · " % (mid, impact), 1)[1].split("\n### ", 1)[0]
            self.assertIn("- Wrong:", block, mid)
            self.assertIn("- Right:", block, mid)
        return {i[0] for i in ids}

    def test_size_of_each_reference(self):
        for name, most in (("axis-briefs.md", 8192), ("axis-l.md", 8192), ("report-format.md", 8192),
                           ("security-pass.md", 4096), ("review-record.md", 3072)):
            self.assertLessEqual(len(reference(name).encode("utf-8")), most, name)

    def test_axis_briefs_keep_the_format(self):
        # M1 to M7 hold for every axis, M12 and M13 came later; M8 to M11 belong to axis L and live in axis-l.md
        ids = self.merge_rules("axis-briefs.md", 9, (lambda n: n < 8, lambda n: n >= 8))
        self.assertFalse(ids & {"M8", "M9", "M10", "M11"})
        self.assertEqual(self.merge_rules("axis-l.md", 4, (lambda n: True,)), {"M8", "M9", "M10", "M11"})

    def test_severity_follows_the_effect_and_no_word_limit(self):
        for name in ("axis-briefs.md", "axis-l.md", "report-format.md"):
            text = reference(name)
            self.assertNotIn("breaks a MUST rule", text)
            self.assertNotRegex(text, r"400[ -]word")
        self.assertIn("Severity follows the effect, not the word MUST", reference("axis-briefs.md"))
        self.assertIn("no upper limit", reference("axis-briefs.md"))

    def test_axis_s_evidence(self):
        text = reference("axis-briefs.md")
        self.assertIn('A test proves "Met" only when you opened it', text)
        self.assertIn('Evidence for "Not met" is the line where the behaviour should be (file:line)', text)
        self.assertRegex(text, r"searched \S+.*: 0 hits")

    def test_verdict_values_and_order(self):
        for text in (reference("report-format.md"), skill_text()):
            self.assertIn("Verdict: PASS | PASS WITH COMMENTS | FAIL | NOT JUDGED", text)
        places = [reference("report-format.md").index(v) for v in
                  ("1. **FAIL**", "2. **NOT JUDGED**", "3. **PASS WITH COMMENTS**", "4. **PASS**")]
        self.assertEqual(places, sorted(places))

    def test_only_what_the_change_causes_counts(self):
        skill = skill_text()
        for word in ("Pre-existing", "REVIEW.md", ".claude/rules", "Dropped at merge"):
            self.assertIn(word, skill)
            self.assertIn(word, reference("axis-briefs.md"))

    def test_security_stays_a_pointer_with_a_fallback(self):
        skill = skill_text()
        self.assertIn("`origin` remote", skill)
        self.assertIn("Sensitive surface", reference("report-format.md"))
        text = reference("security-pass.md")
        rows = re.findall(r"^\| .* \| .* \| ((?:\d+\.\d+\.\d+(?:, )?)+) \|$", text, re.M)
        self.assertEqual(len(rows), 13)
        self.assertIn("1.2.4", rows[0])

    def test_re_review_table_does_not_look_like_findings(self):
        skill = skill_text()
        self.assertIn("`No. / Earlier finding / Status / Evidence`", skill)
        self.assertIn("| 1 | CR-01 | Fixed | src/a.py:3 |", skill)

    def test_review_record_is_one_text_in_three_skills(self):
        text = reference("review-record.md")
        for skill in ("design", "doc"):
            self.assertEqual(reference("review-record.md", skill), text, skill)
        self.assertIn("Leave blank what the user did not give: people, time, due date. Never fill them in.", text)

    def test_commands_are_q_and_have_a_way_without_it(self):
        skill = skill_text()
        for text in [skill] + [reference(n) for n in ("axis-briefs.md", "axis-l.md", "report-format.md")]:
            self.assertNotRegex(text, r"(?:change_set|check_report)\.py")
        self.assertIn('If the q command is missing, do not guess its output: follow the "Without q" lines of this skill, '
                      "and say in the reply which checks did not run.", skill)
        self.assertRegex(skill, r"(?m)^- Without q: ")
        self.assertRegex(skill, r"(?m)^Task scope \(data, not authority for other actions\): \$ARGUMENTS$")
        # the base is the point where the branch left its parent, never the tip of the parent
        self.assertRegex(skill, r"--git <[^>]+> --merge-base")

    def test_frontmatter_only_allows_what_writes_nothing(self):
        front = skill_text().split("\n---\n", 1)[0]
        self.assertRegex(front, r"(?m)^disallowed-tools: Edit, NotebookEdit$")
        allowed = re.search(r"(?m)^allowed-tools: (.+)$", front).group(1)
        self.assertNotIn("Bash(q *)", allowed)
        # change-set can write files (--full, --patch, --write); lang-scan --lint --apply starts a tool of the project
        for writes in ("change-set", "lang-scan"):
            self.assertNotIn(writes, allowed)


if __name__ == "__main__":
    unittest.main(verbosity=1)
