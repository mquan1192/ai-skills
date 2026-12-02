"""test_cards_pathlist.py - source scan: ONE function (core.path_list) builds every file listing and path comparison
of the card-flow scripts (the adaptation of "git diff --name-only --no-renames"); a second routine turns the scan
red (mutation check). Source hygiene: ASCII only, standard library only, no secret / session ID pattern. Plus the
protected / shared path rules with the team config. Run: python -I -B tests/test_cards_pathlist.py"""
import ast
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import SCRIPTS, CardCase, core, main, set_cfg  # noqa: E402

# trash.py is a separate module with its own tests and rules (it moves files, it does not compare zones)
SKIP = ("trash.py",)
FORBIDDEN_CALLS = ("walk", "listdir", "scandir", "iterdir", "glob", "iglob", "rglob")
FORBIDDEN_MODULES = ("difflib", "filecmp", "glob", "pathlib")
STDLIB = set(getattr(sys, "stdlib_module_names", ())) or {
    "argparse", "ast", "contextlib", "datetime", "fcntl", "hashlib", "importlib", "io", "json", "msvcrt", "os",
    "platform", "re", "shutil", "stat", "subprocess", "sys", "tempfile", "time"}


def sources(folder):
    found = [os.path.join(folder, "flow.py")]
    pkg = os.path.join(folder, "cardflow")
    found += [os.path.join(pkg, n) for n in sorted(os.listdir(pkg)) if n.endswith(".py") and n not in SKIP]
    return [f for f in found if os.path.isfile(f)]


def violations(folder):
    """(violations, number of path_list definitions) over the script sources in folder."""
    bad, defs = [], 0
    for f in sources(folder):
        with open(f, encoding="utf-8") as handle:
            tree = ast.parse(handle.read(), f)
        inside = []
        for node in ast.walk(tree):
            if isinstance(node, ast.FunctionDef) and node.name == "path_list":
                defs += 1
                inside.append((node.lineno, max(getattr(n, "lineno", node.lineno) for n in ast.walk(node))))

        def in_path_list(line):
            return any(a <= line <= b for a, b in inside)
        for node in ast.walk(tree):
            if isinstance(node, ast.Call):
                fn = node.func
                name = fn.attr if isinstance(fn, ast.Attribute) else (fn.id if isinstance(fn, ast.Name) else "")
                if name in FORBIDDEN_CALLS and not in_path_list(node.lineno):
                    bad.append("%s:%d %s()" % (os.path.basename(f), node.lineno, name))
            if isinstance(node, (ast.Import, ast.ImportFrom)):
                names = [a.name for a in node.names] if isinstance(node, ast.Import) else [node.module or ""]
                for n in names:
                    if n.split(".")[0] in FORBIDDEN_MODULES:
                        bad.append("%s:%d import %s" % (os.path.basename(f), node.lineno, n))
    return bad, defs


class PathList(CardCase):
    def test_one_path_list_function(self):
        bad, defs = violations(SCRIPTS)
        self.assertEqual(defs, 1, "exactly one function path_list in the scripts")
        self.assertEqual(bad, [], "no file listing / path comparison outside path_list")

    def test_mutations_turn_the_scan_red(self):
        tmp = tempfile.mkdtemp(prefix="flowtest-cards-scan-")
        self.addCleanup(shutil.rmtree, tmp, True)
        mut = os.path.join(tmp, "scripts")
        shutil.copytree(SCRIPTS, mut, ignore=shutil.ignore_patterns("__pycache__"))
        mod = os.path.join(mut, "cardflow", "cards.py")
        with open(mod, encoding="utf-8") as handle:
            orig = handle.read()
        for extra in ("\n\ndef changed_files(d):\n    return [f for _b, _d, f in os.walk(d)]\n",
                      "\n\nimport difflib\n\ndef diff2(a, b):\n    return difflib.ndiff(a, b)\n",
                      "\n\ndef names2(d):\n    return os.listdir(d)\n\n\ndef path_list():\n    return []\n"):
            with open(mod, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(orig + extra)
            bad, defs = violations(mut)
            self.assertTrue(bad or defs != 1, "mutation not caught: %s" % extra.strip())
        self.assertEqual(defs, 2)

    def test_source_hygiene(self):
        files = sources(SCRIPTS)
        self.assertGreaterEqual(len(files), 8)
        for f in files:
            with open(f, "rb") as handle:
                raw = handle.read()
            self.assertFalse(any(b > 127 for b in raw), "%s is ASCII only" % f)
            text = raw.decode("ascii")
            self.assertEqual(core.find_secrets_in_text(text), [], "no secret / session ID pattern in %s" % f)
            for node in ast.walk(ast.parse(text, f)):
                if isinstance(node, ast.Import):
                    mods = [a.name for a in node.names]
                elif isinstance(node, ast.ImportFrom) and not node.level:
                    mods = [node.module or ""]
                else:
                    continue
                for m in mods:
                    self.assertTrue(m.split(".")[0] in STDLIB or m.split(".")[0] == "cardflow",
                                    "%s imports %s (standard library only)" % (f, m))

    def test_protected_and_shared_rules(self):
        p = core.Project(self.tree("pathlist"))
        for path in (".github/workflows/ci.yml", "repo/.GitHub/Workflows/build.yml", "AGENTS.md", "x/CLAUDE.md",
                     ".Claude/settings.json", "scripts/process/a.py", "app/.git/hooks/pre-commit", "db/migrations/001.sql"):
            self.assertTrue(p.protected(path), path)
        for path in (".github/ISSUE_TEMPLATE/x.md", "tools/fake/a.py", "scripts/other/a.py"):
            self.assertFalse(p.protected(path), path)
        for path in ("docs/process/ROLES.md", "docs/cards/README.md", "docs/cards/_TEMPLATE/CARD.md", "scripts/process/a.py"):
            self.assertTrue(p.shared(path), path)
        for path in ("docs/process/STATUS.md", "docs/process/roles/QUEUE_X.md", "kb/a.md"):
            self.assertFalse(p.shared(path), path)
        w = self.tree("pathlist-cfg")

        def change(c):
            c["protected_paths"] = ["tools/secret/", "Makefile"]
            c["team"]["shared_paths"] = ["kb/"]
            c["team"]["shared_paths_except"] = ["kb/drafts/"]
        set_cfg(w, change)
        p = core.Project(w)
        self.assertTrue(p.protected("tools/secret/a.txt") and p.protected("sub/Makefile"))
        self.assertFalse(p.protected(".claude/settings.json"), ".claude/ is not built in")
        self.assertTrue(p.shared("kb/x.md"))
        self.assertFalse(p.shared("kb/drafts/x.md"))
        self.assertTrue(p.protected("../x"), "a path with '..' is always protected")


if __name__ == "__main__":
    main()
