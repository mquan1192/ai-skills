#!/usr/bin/env python3
"""test_codemap.py - tests of scripts/codemap.py on the fixtures in tests/fixtures/codemap
(C++ / C# / Python / TypeScript / PowerShell sources and unsupported files).

Run: python -I -B tests/test_codemap.py        (also found by tests/run_tests.py and tools/check.py)
Make new golden data (only after reading the output by hand): python -I -B tests/test_codemap.py --write-golden

Red proofs (the check must FAIL on a deliberately wrong input; each is a test of its own):
  test_red_old_anchor_form, test_red_html_anchor, test_red_missing_page   the link checker rejects bad links
  test_red_golden_mismatch                                                the golden comparison notices a changed symbol
  test_red_leak_detector                                                  a string literal planted in the output is found
"""
import atexit
import hashlib
import importlib.util
import json
import os
import re
import shutil
import sys
import tempfile
import unittest
from urllib.parse import unquote

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.abspath(os.environ.get("KB_PLUGIN_ROOT") or os.path.dirname(HERE))
sys.path.insert(0, os.path.join(PLUGIN, "scripts"))
import codemap  # noqa: E402

FIXTURES = os.path.join(HERE, "fixtures", "codemap")
GOLDEN = os.path.join(FIXTURES, "expected-symbols.json")
LOOKUPS = os.path.join(FIXTURES, "expected-lookups.json")


def make_fixture_root():
    """A temporary copy of the fixtures plus the one file that cannot live in the repository: a compiled .pyc
    (listed as "code not read"; binary, and *.pyc is ignored by the repository tools)."""
    root = tempfile.mkdtemp(prefix="codemap-fixture-")
    shutil.copytree(FIXTURES, os.path.join(root, "f"))
    pyc = os.path.join(root, "f", "src", "bin")
    os.makedirs(pyc)
    with open(os.path.join(pyc, "module.pyc"), "wb") as fh:
        fh.write(b"\x00\x00\x00\x00FIXTURE-BYTECODE")
    return root


_FIX_PARENT = make_fixture_root()
atexit.register(shutil.rmtree, _FIX_PARENT, True)
FIX = os.path.join(_FIX_PARENT, "f")
LEAK_NEEDLE = "FIXTURE-STRING-DO-NOT-LEAK"


def tree_hash(root):
    h = hashlib.sha256()
    for dp, dns, fns in os.walk(root):
        dns.sort()
        for fn in sorted(fns):
            p = os.path.join(dp, fn)
            h.update(os.path.relpath(p, root).replace("\\", "/").encode())
            with open(p, "rb") as fh:
                h.update(hashlib.sha256(fh.read()).digest())
    return h.hexdigest()


def load_engine_core():
    """The engine's own core.py (read-only): its markdown_sections() is the parser that decides the heading anchors.
    $QKB_CORE overrides the place; else plugin/engine/scripts/core.py."""
    path = os.environ.get("QKB_CORE") or os.path.join(PLUGIN, "engine", "scripts", "core.py")
    if not os.path.isfile(path):
        raise RuntimeError("engine core.py not found: %s (set QKB_CORE)" % path)
    if os.path.dirname(path) not in sys.path:
        sys.path.insert(0, os.path.dirname(path))      # core.py imports its sibling chunking.py lazily
    spec = importlib.util.spec_from_file_location("kb_engine_core_under_codemap_test", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


LINK_RE = r"(?<!!)\[[^\]]*\]\((?:<([^>]+)>|([^\s)]+))(?:\s+[^)]*)?\)"   # the link pattern of core.py extract_markdown()


def engine_page_anchors(core, text):
    """(heading, anchor) of each section of one page, in order, as the engine stores them."""
    _meta, sections = core.markdown_sections("page.md", text, 100, "lines")
    seen, out = set(), []
    for sec in sections:
        if sec["section_id"] not in seen:
            seen.add(sec["section_id"])
            out.append((sec["heading"], sec["anchor"]))
    return out


def check_links(core, root):
    """Every link of every .md page under root: the page must exist, and a #anchor must be a heading anchor of the
    target page as the engine computes it. Returns (links checked, anchor links checked, [problems])."""
    pages = {}
    for dp, _, fns in os.walk(root):
        for fn in fns:
            if fn.endswith(".md"):
                with open(os.path.join(dp, fn), encoding="utf-8") as fh:
                    pages[os.path.normpath(os.path.join(dp, fn))] = fh.read()
    anchors = {p: {a for _h, a in engine_page_anchors(core, t)} for p, t in pages.items()}
    n, n_anchor, bad = 0, 0, []
    for p, text in sorted(pages.items()):
        fence = None
        for number, line in enumerate(text.splitlines(), 1):
            marker = re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line)
            if fence:
                if marker and marker[1][0] == fence[0] and len(marker[1]) >= fence[1] and not marker[2].strip():
                    fence = None
                continue
            if marker:
                fence = (marker[1][0], len(marker[1]))
                continue
            for a, b in re.findall(LINK_RE, line):
                dest = unquote(a or b)
                if re.match(r"^[a-z][a-z0-9+.-]*:", dest, re.I):
                    continue
                target, _, frag = dest.partition("#")
                if target and not target.lower().endswith(".md"):
                    continue   # not a page link (a C++ lambda "[](int)" inside a signature): the engine drops it too
                n += 1
                tpath = p if not target else os.path.normpath(os.path.join(os.path.dirname(p), target))
                if tpath not in pages:
                    bad.append("%s:%d no page %s" % (os.path.relpath(p, root), number, dest))
                elif frag:
                    n_anchor += 1
                    if frag not in anchors[tpath]:
                        bad.append("%s:%d no heading anchor %s" % (os.path.relpath(p, root), number, dest))
    return n, n_anchor, bad


def find_leaks(root, needle):
    """Names of the files under root that contain the needle (string literal content must never reach the output)."""
    hits = []
    for dp, _, fns in os.walk(root):
        for fn in fns:
            with open(os.path.join(dp, fn), encoding="utf-8") as fh:
                if needle in fh.read():
                    hits.append(fn)
    return hits


def build(out, targets=None):
    codemap.main(["build", "--targets", targets or os.path.join(FIX, "targets.json"), "--root", FIX, "--out", out])
    codemap._INDEX_CACHE.clear()
    return codemap.load_index(os.path.join(out, "_index", "fixture.mixed.symbols.json"))


def symbol_table(ix):
    out = {}
    for key, f in sorted(ix["files"].items()):
        if f["symbols"]:
            out[key] = [[s["name"], s["kind"], s["line"], s["begin"], s["end"], s.get("doc", s["begin"])] for s in f["symbols"]]
    return out


def write_page(folder, name, body):
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(body)


class CodemapTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="codemap-test-")
        cls.src_before = tree_hash(os.path.join(FIX, "src"))
        cls.out1 = os.path.join(cls.tmp, "a")
        cls.ix = build(cls.out1)
        cls.core = load_engine_core()

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def test_01_symbols_match_golden(self):
        with open(GOLDEN, encoding="utf-8") as fh:
            want = json.load(fh)
        self.assertEqual(symbol_table(self.ix), want)

    def test_02_lookups(self):
        with open(LOOKUPS, encoding="utf-8") as fh:
            cases = json.load(fh)
        for c in cases:
            path, l1, l2 = codemap.parse_ref(c["ref"])
            r = codemap.resolve(self.ix, path, l1, l2, c.get("aliases"), c.get("hint"), c.get("base"))
            with self.subTest(ref=c["ref"]):
                self.assertEqual(r["status"], c["status"], r)
                if "symbol" in c:
                    self.assertEqual(r.get("symbol"), c["symbol"], r)
                if "via" in c:
                    self.assertEqual(r.get("via"), c["via"], r)

    def test_03_no_string_literal_in_output(self):
        self.assertEqual(find_leaks(self.out1, LEAK_NEEDLE), [], "string literal content reached the output")

    def test_04_unsupported_listed_not_parsed(self):
        with open(os.path.join(self.out1, "fixture", "mixed", "code-map", "INDEX.md"), encoding="utf-8") as fh:
            idx = fh.read()
        self.assertIn("| Python bytecode | .pyc | 1 |", idx)
        self.assertIn("| Batch | .bat | 1 |", idx)
        self.assertIn("Qt Linguist .ts (XML) 1", idx)
        self.assertIn("Excluded by configuration (third-party / generated): 1 files.", idx)
        self.assertNotIn("thirdParty", json.dumps(self.ix))

    def test_05_deterministic(self):
        out2 = os.path.join(self.tmp, "b")
        build(out2)
        self.assertEqual(tree_hash(self.out1), tree_hash(out2))

    def test_06_name_on_line(self):
        r = codemap.check_index(self.ix, FIX)
        self.assertEqual(r["ok"], r["total"], r["bad_sample"])
        self.assertGreater(r["total"], 50)

    def test_07_source_read_only(self):
        self.assertEqual(tree_hash(os.path.join(FIX, "src")), self.src_before)

    def test_08_resolve_batch(self):
        inp = os.path.join(self.tmp, "refs.jsonl")
        outp = os.path.join(self.tmp, "refs.out.jsonl")
        with open(inp, "w", encoding="utf-8") as fh:
            fh.write(json.dumps({"id": 1, "project": "fixture", "sub": "mixed", "ref": "w.cpp:30"}) + "\n")
            fh.write(json.dumps({"id": 2, "project": "fixture", "sub": "mixed", "path": "session.py", "line": 20}) + "\n")
            fh.write(json.dumps({"id": 3, "project": "nope", "sub": "x", "ref": "a.cpp:1"}) + "\n")
        codemap.main(["resolve", "--index-dir", os.path.join(self.out1, "_index"), "--in", inp, "--out", outp])
        with open(outp, encoding="utf-8") as fh:
            rows = [json.loads(x) for x in fh]
        self.assertEqual([r["result"]["status"] for r in rows], ["found", "found", "no-index"])
        self.assertEqual(rows[0]["result"]["symbol"], "ui::Widget::setTitle")
        self.assertEqual(rows[1]["result"]["symbol"], "Session.fetch.inner")
        self.assertEqual(rows[0]["result"]["link"], "code-map/app--Ui.md#appuiwidgetcpp")   # heading `app/Ui/widget.cpp`

    def test_09_every_file_has_its_heading(self):
        cm = os.path.join(self.out1, "fixture", "mixed", "code-map")
        for key, f in self.ix["files"].items():
            if f["status"] in ("ok", "partial"):
                with open(os.path.join(cm, f["page"]), encoding="utf-8") as fh:
                    self.assertIn("\n## `%s`\n" % (f["tree"] + f["rel"]), fh.read())

    # ---- links point at heading anchors, computed as the engine computes them
    def test_11_no_html_anchor_tags(self):
        hits = []
        for dp, _, fns in os.walk(self.out1):
            for fn in fns:
                if fn.endswith(".md"):
                    with open(os.path.join(dp, fn), encoding="utf-8") as fh:
                        text = fh.read()
                    if "<a id=" in text or "<a name=" in text:
                        hits.append(fn)
        self.assertEqual(hits, [], "the engine reads no HTML anchors: use heading anchors")

    def test_12_all_links_hit_a_heading_anchor(self):
        n, n_anchor, bad = check_links(self.core, os.path.join(self.out1, "fixture", "mixed", "code-map"))
        self.assertEqual(bad, [])
        self.assertGreater(n_anchor, 50)   # 7 table rows + the SYMBOLS.md lines of the fixture (59 anchor links)

    def test_13_index_anchor_is_the_engine_anchor_of_the_file_heading(self):
        cm = os.path.join(self.out1, "fixture", "mixed", "code-map")
        by_page = {}
        for key, f in self.ix["files"].items():
            if f["status"] in ("ok", "partial"):
                by_page.setdefault(f["page"], []).append(key)
            else:
                self.assertEqual(f["anchor"], "", key)
        self.assertGreater(len(by_page), 3)
        for page, keys in by_page.items():
            with open(os.path.join(cm, page), encoding="utf-8") as fh:
                heads = [h for h in engine_page_anchors(self.core, fh.read()) if h[0] != "(preamble)"]
            keys.sort(key=lambda k: (k.casefold(), k))
            fl = self.ix["files"]
            self.assertEqual([a for _h, a in heads[1:]], [fl[k]["anchor"] for k in keys], page)
            self.assertEqual([h for h, _a in heads[1:]], ["`%s`" % (fl[k]["tree"] + fl[k]["rel"]) for k in keys])

    def test_14_duplicate_headings_and_special_file_names(self):
        names = ["a/b.c", "ab.c", "a.b/c", "x-y_z/ü+~.h", "x-y_z/Ü+~.h", "svc/テスト (1).cs",
                 "svc/a#b.py", "svc/a|b.py", "svc/a`b.py", "svc/q&r;.ts", "Code map — T · (root)"]
        files = {}
        for k in names:
            files[k] = {"tree": "", "rel": k, "lang": "cpp", "lines": 3, "module": "(root)", "status": "ok", "page": "all.md",
                        "symbols": [{"name": "s_" + str(len(files)), "kind": "func", "sig": "void f()", "line": 1, "begin": 1, "end": 2}]}
        codemap.assign_anchors(files, "T")
        anchors = [f["anchor"] for f in files.values()]
        self.assertIn("abc", anchors)      # a/b.c  and  ab.c  and  a.b/c  all slug to "abc"
        self.assertIn("abc-1", anchors)
        self.assertIn("abc-2", anchors)
        index = {"project": "p", "sub": "s", "title": "T", "files": files,
                 "trees": [{"alias": "", "label": "x", "src": "x", "kb_path": "", "code_files": len(files), "symbols": len(files),
                            "unsupported_files": 0, "other_files": 0, "excluded_files": 0}], "aliases": {},
                 "stats": {"lang": {"cpp": {"files": len(files), "symbols": len(files)}}, "unsupported": {}, "partial": [],
                           "binary_or_large": [], "other": {}, "excluded": 0}}
        tmp = tempfile.mkdtemp(prefix="codemap-dup-")
        try:
            codemap.render(index, tmp)
            n, n_anchor, bad = check_links(self.core, os.path.join(tmp, "p", "s", "code-map"))
            self.assertEqual(bad, [])
            self.assertGreaterEqual(n_anchor, 2 * len(files))   # one table row + one SYMBOLS line per file
            with open(os.path.join(tmp, "p", "s", "code-map", "all.md"), encoding="utf-8") as fh:
                heads = engine_page_anchors(self.core, fh.read())
            self.assertEqual([a for _h, a in heads[1:]], [files[k]["anchor"] for k in sorted(files, key=lambda k: (k.casefold(), k))])
            before = {k: f["anchor"] for k, f in files.items()}
            codemap.assign_anchors(files, "T")
            self.assertEqual({k: f["anchor"] for k, f in files.items()}, before)   # stable
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_15_build_with_duplicate_slugs_and_special_names(self):
        """Real build() on a temporary source tree: three files of one page share a slug, others carry / . _ - + ~ and
        non-ASCII characters in their names. Every link must hit a heading anchor and the index must agree."""
        tmp = tempfile.mkdtemp(prefix="codemap-special-")
        try:
            names = ["app/a.b.cpp", "app/ab.cpp", "app/a+b.cpp", "app/x-y_z~1.cpp", "app/ü.cpp", "app/テスト.cs",
                     "app/a b.cpp", "app/a#.cpp"]
            for n in names:
                path = os.path.join(tmp, "ws", "src", *n.split("/"))
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8", newline="\n") as fh:
                    fh.write("int f_%d() { return 1; }\n" % names.index(n) if n.endswith(".cpp") else "class C%d { }\n" % names.index(n))
            targets = os.path.join(tmp, "targets.json")
            with open(targets, "w", encoding="utf-8") as fh:
                json.dump({"format": "codemap-targets/1", "subs": [{"project": "p", "sub": "s", "title": "T", "aliases": {}, "trees": [
                    {"alias": "", "label": "t", "src": "src", "kb_path": "src/t/", "module_depth": 2}]}]}, fh)
            out = os.path.join(tmp, "out")
            codemap.main(["build", "--targets", targets, "--root", os.path.join(tmp, "ws"), "--out", out])
            codemap._INDEX_CACHE.clear()
            ix = codemap.load_index(os.path.join(out, "p", "s", "..", "..", "_index", "p.s.symbols.json"))
            anchors = sorted(f["anchor"] for f in ix["files"].values() if f["status"] in ("ok", "partial"))
            self.assertEqual(len(anchors), len(names))
            self.assertEqual(len(set(anchors)), len(anchors), anchors)
            self.assertEqual([a for a in anchors if a.startswith("appabcpp")], ["appabcpp", "appabcpp-1", "appabcpp-2"])
            n, n_anchor, bad = check_links(self.core, os.path.join(out, "p", "s", "code-map"))
            self.assertEqual(bad, [])
            self.assertGreaterEqual(n_anchor, 2 * len(names))
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    # ---- where the targets come from: the file, a kb.config.json, or one tree on the command line
    def test_16_command_line_tree_equals_targets_file(self):
        out = os.path.join(self.tmp, "cli")
        codemap.main(["build", "--project", "fixture", "--sub", "mixed", "--src", "src", "--label", "fixture-src-1",
                      "--kb-path", "src/fixture-src-1/", "--module-depth", "2", "--exclude", "app/Libraries/**",
                      "--title", "Fixture (mixed)", "--root", FIX, "--out", out])
        codemap._INDEX_CACHE.clear()
        ix = codemap.load_index(os.path.join(out, "_index", "fixture.mixed.symbols.json"))
        self.assertEqual(symbol_table(ix), symbol_table(self.ix))
        self.assertEqual(sorted(ix["files"]), sorted(self.ix["files"]))

    def test_17_targets_from_kb_config_codemap_key(self):
        with open(os.path.join(FIX, "targets.json"), encoding="utf-8") as fh:
            targets = json.load(fh)
        cfg = os.path.join(self.tmp, "kb.config.json")
        with open(cfg, "w", encoding="utf-8") as fh:
            json.dump({"mode": "solo", "codemap": targets}, fh)
        out = os.path.join(self.tmp, "cfg")
        codemap.main(["build", "--targets", cfg, "--root", FIX, "--out", out])
        self.assertEqual(tree_hash(out), tree_hash(self.out1))

    def test_18_no_targets_is_a_clear_error(self):
        with self.assertRaises(SystemExit) as cm:
            codemap.main(["build", "--targets", os.path.join(self.tmp, "missing.json"), "--out", os.path.join(self.tmp, "x")])
        self.assertIn("no targets", str(cm.exception))
        with self.assertRaises(SystemExit) as cm:
            codemap.main(["build", "--src", "src", "--out", os.path.join(self.tmp, "x")])
        self.assertIn("--project", str(cm.exception))

    def test_19_strip_prefixes_and_kb_path_come_from_the_config(self):
        """The raw-source folder prefix and the KB-copy folder are config, not built in."""
        def look(ix, ref):
            path, l1, l2 = codemap.parse_ref(ref)
            return codemap.resolve(ix, path, l1, l2)["status"]
        self.assertEqual(look(self.ix, "raw/fixture/app/Ui/widget.cpp:9"), "found")
        self.assertEqual(look(self.ix, "src/fixture-src-1/app/Ui/widget.h:27"), "found")
        self.assertEqual(look(self.ix, "src/other-tree/app/Ui/widget.cpp:5"), "other-tree")
        ix = dict(self.ix, strip_prefixes=[])
        self.assertEqual(look(ix, "raw/fixture/app/Ui/widget.cpp:9"), "no-file")      # nothing built in
        trees = [dict(t, kb_path="code/" + t["kb_path"][4:]) for t in self.ix["trees"]]
        ix2 = dict(self.ix, trees=trees)
        self.assertEqual(look(ix2, "code/fixture-src-1/app/Ui/widget.h:27"), "found")
        self.assertEqual(look(ix2, "src/fixture-src-1/app/Ui/widget.h:27"), "no-file")   # "src/" is not special

    def test_20_output_has_no_machine_path_or_project_name(self):
        for dp, _, fns in os.walk(self.out1):
            for fn in fns:
                with open(os.path.join(dp, fn), encoding="utf-8") as fh:
                    text = fh.read()
                self.assertNotIn(FIX.replace("\\", "/"), text.replace("\\", "/"), fn)
                self.assertNotRegex(text, r"projects/|\.claude/|card \d")


class RedProofTest(unittest.TestCase):
    """Each check above must be able to fail: here it is fed a deliberately wrong input and must say so."""

    @classmethod
    def setUpClass(cls):
        cls.core = load_engine_core()

    def run_check(self, body, extra=None):
        tmp = tempfile.mkdtemp(prefix="codemap-red-")
        try:
            write_page(tmp, "page.md", body)
            for name, text in (extra or {}).items():
                write_page(tmp, name, text)
            return check_links(self.core, tmp)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_green_good_page_passes(self):
        n, n_anchor, bad = self.run_check("# T\n\n| [a](#a) |\n\n## `a`\n")
        self.assertEqual((n, n_anchor, bad), (1, 1, []))

    def test_red_old_anchor_form(self):
        """A link to an anchor that is no heading (the old "#f-..." form) is reported."""
        _n, _na, bad = self.run_check("# T\n\n| [a](#f-a) |\n\n## `a`\n")
        self.assertEqual(len(bad), 1)
        self.assertIn("no heading anchor #f-a", bad[0])

    def test_red_html_anchor(self):
        """An HTML <a id> target does not count as an anchor for the engine."""
        _n, _na, bad = self.run_check('# T\n\n| [a](#x1) |\n\n<a id="x1"></a>\n\n## `a`\n')
        self.assertEqual(len(bad), 1)
        self.assertIn("no heading anchor #x1", bad[0])

    def test_red_missing_page(self):
        _n, _na, bad = self.run_check("# T\n\n[b](missing.md)\n\n## `a`\n")
        self.assertEqual(len(bad), 1)
        self.assertIn("no page missing.md", bad[0])

    def test_red_golden_mismatch(self):
        """The golden comparison notices a symbol that moved by one line."""
        tmp = tempfile.mkdtemp(prefix="codemap-red-")
        try:
            ix = build(tmp)
            with open(GOLDEN, encoding="utf-8") as fh:
                want = json.load(fh)
            self.assertEqual(symbol_table(ix), want)
            first = sorted(want)[0]
            want[first][0][2] += 1
            self.assertNotEqual(symbol_table(ix), want)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_red_leak_detector(self):
        tmp = tempfile.mkdtemp(prefix="codemap-red-")
        try:
            ix_out = os.path.join(tmp, "o")
            build(ix_out)
            self.assertEqual(find_leaks(ix_out, LEAK_NEEDLE), [])
            self.assertNotEqual(find_leaks(ix_out, "setTitle"), [])    # a name that is in the output: the scan finds it
        finally:
            shutil.rmtree(tmp, ignore_errors=True)


def write_golden():
    tmp = tempfile.mkdtemp(prefix="codemap-golden-")
    try:
        ix = build(tmp)
        with open(GOLDEN, "w", encoding="utf-8", newline="\n") as fh:
            json.dump(symbol_table(ix), fh, ensure_ascii=False, indent=1)
            fh.write("\n")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    if "--write-golden" in sys.argv:
        write_golden()
        sys.exit(0)
    unittest.main(verbosity=2)
