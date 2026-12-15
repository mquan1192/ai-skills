"""Tests of the diagram skill script diagram.py: examples, spec rules S01-S07, layout rule L02, the output
contract, escaping and a red proof. Standard library only. Run from the repository root:

    python -I -B plugins/q-design/tests/test_diagram.py

The script is started the way the skill starts it: as a separate process, with its absolute path.
Red proof: ``RedProof`` breaks copies of diagram.py (layout check blind, node limit raised, label limit raised)
and shows that the checks used by the other tests would FAIL on the broken copy.
"""
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SCRIPT = os.path.join(PLUGIN, "skills", "diagram", "scripts", "diagram.py")
CHILD_ENV = dict(os.environ)
CHILD_ENV.update({"PYTHONUTF8": "1", "PYTHONDONTWRITEBYTECODE": "1"})

L02_SPEC = {
    "type": "flow", "order": "input",
    "nodes": [{"id": "a", "label": "Start"}, {"id": "b", "label": "Left"},
              {"id": "c", "label": "Middle"}, {"id": "d", "label": "Right"}],
    "edges": [{"from": "a", "to": "b"}, {"from": "a", "to": "c"}, {"from": "a", "to": "d"},
              {"from": "c", "to": "a", "label": "again"}],
}
BIG_FLOW = {
    "type": "flow", "title": "Nine steps",
    "nodes": [{"id": "s", "label": "Start", "shape": "start"}, {"id": "a", "label": "Read input"},
              {"id": "b", "label": "Check input", "shape": "decision"}, {"id": "c", "label": "Fix input"},
              {"id": "d", "label": "Load data", "shape": "store"}, {"id": "e", "label": "Process"},
              {"id": "f", "label": "Write result", "shape": "io"}, {"id": "g", "label": "Send mail"},
              {"id": "h", "label": "Done", "shape": "end"}],
    "edges": [{"from": "s", "to": "a"}, {"from": "a", "to": "b"}, {"from": "b", "to": "c", "label": "no"},
              {"from": "b", "to": "d", "label": "yes"}, {"from": "c", "to": "a"}, {"from": "d", "to": "e"},
              {"from": "e", "to": "f"}, {"from": "e", "to": "g"}, {"from": "f", "to": "h"},
              {"from": "g", "to": "h"}, {"from": "d", "to": "f", "style": "dashed"}, {"from": "a", "to": "e"}],
}
HEADERS = {"flow": "flowchart TD", "block": "flowchart LR", "sequence": "sequenceDiagram",
           "state": "stateDiagram-v2"}


def run(*args, script=SCRIPT, cwd=None):
    proc = subprocess.run([sys.executable, "-I", "-B", script] + list(args), capture_output=True,
                          encoding="utf-8", env=CHILD_ENV, cwd=cwd)
    return proc.returncode, proc.stdout, proc.stderr


def put(folder, name, data):
    path = os.path.join(folder, name)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(data if isinstance(data, str) else json.dumps(data, ensure_ascii=False))
    return path


def example(kind):
    code, out, _ = run("--example", kind)
    assert code == 0, out
    return json.loads(out)


def load_module():
    spec = importlib.util.spec_from_file_location("diagram_under_test", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Base(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="design-diagram-test-")
        self.addCleanup(tmp.cleanup)
        self.dir = tmp.name

    def spec(self, data, name="spec.json"):
        return put(self.dir, name, data)

    def fails(self, data, code):
        path = self.spec(data)
        out = os.path.join(self.dir, "o.svg")
        rc, so, _ = run(path, "--out", out)
        self.assertEqual(rc, 1, so)
        self.assertIn("nothing written", so.splitlines()[0])
        self.assertTrue(any(l.startswith(code + " ") for l in so.splitlines()), so)
        self.assertIn("Fix:", so)
        self.assertFalse(os.path.exists(out))
        return so


class ExampleTests(Base):
    def test_examples_build_all_outputs(self):
        for kind in ("flow", "block", "sequence", "state"):
            with self.subTest(kind=kind):
                data = example(kind)
                lang = data.get("lang", "en")
                path = self.spec(data, kind + ".json")
                outs = [os.path.join(self.dir, kind + e) for e in (".svg", ".drawio", ".md", ".mmd")]
                args = [path]
                for o in outs:
                    args += ["--out", o]
                rc, so, se = run(*args)
                self.assertEqual(rc, 0, so + se)
                for o in outs:
                    self.assertTrue(os.path.isfile(o), o)
                svg = open(outs[0], encoding="utf-8").read()
                ET.fromstring(svg)
                ET.parse(outs[1])
                self.assertIn("<title", svg)
                self.assertIn("font-family", svg)
                self.assertIn("Yu Gothic UI" if lang == "ja" else "Segoe UI", svg)
                md = open(outs[2], encoding="utf-8").read()
                self.assertEqual(md.count("```mermaid"), 1)
                body = md.split("```mermaid\n", 1)[1].split("```", 1)[0]
                text = body
                if text.startswith("---\n"):
                    text = text.split("\n---\n", 1)[1]   # skip the title front matter
                self.assertTrue(text.startswith(HEADERS[kind]), body[:60])
                self.assertEqual(open(outs[3], encoding="utf-8").read(), body)

    def test_lang_font_order(self):
        for lang, first in (("ja", "Yu Gothic UI"), ("en", "Segoe UI")):
            data = example("flow")
            data["lang"] = lang
            out = os.path.join(self.dir, lang + ".svg")
            self.assertEqual(run(self.spec(data, lang + ".json"), "--out", out)[0], 0)
            fam = open(out, encoding="utf-8").read().split('font-family="', 1)[1].split('"', 1)[0]
            self.assertTrue(fam.startswith(first), fam)


class SpecRuleTests(Base):
    def test_s01_broken_json(self):
        path = self.spec('{"type": "flow",\n "nodes": [ }\n')
        rc, so, _ = run(path)
        self.assertEqual(rc, 1)
        self.assertIn("S01", so)
        self.assertRegex(so, r"line \d+ column \d+")
        self.assertIn("Fix:", so)

    def test_s02_typo_key(self):
        so = self.fails({"type": "flow", "nodes": [{"id": "a", "label": "A", "shap": "start"}]}, "S02")
        self.assertIn("shape", so)

    def test_s03_bad_type(self):
        self.fails({"type": "pie", "nodes": [{"id": "a", "label": "A"}]}, "S03")

    def test_s04_limits(self):
        nodes = [{"id": "n%d" % i, "label": "Node %d" % i} for i in range(10)]
        self.fails({"type": "flow", "nodes": nodes}, "S04")
        nodes = [{"id": "n%d" % i, "label": "Node %d" % i} for i in range(3)]
        edges = [{"from": "n0", "to": "n1"}] * 13
        self.fails({"type": "flow", "nodes": nodes, "edges": edges}, "S04")

    def test_s05_ids(self):
        self.fails({"type": "flow", "nodes": [{"id": "end", "label": "Done"}]}, "S05")
        self.fails({"type": "flow", "nodes": [{"id": "a", "label": "A"}],
                    "edges": [{"from": "a", "to": "zz"}]}, "S05")

    def test_s06_label_too_long(self):
        so = self.fails({"type": "flow", "nodes": [{"id": "a", "label": "x" * 64}]}, "S06")
        self.assertIn("items", so)

    def test_s07_shapes_and_loops(self):
        self.fails({"type": "flow", "nodes": [{"id": "a", "label": "Is it ok", "shape": "decision",
                                              "items": ["one"]}]}, "S07")
        self.fails({"type": "flow", "nodes": [{"id": "a", "label": "A"}],
                    "edges": [{"from": "a", "to": "a"}]}, "S07")


class LayoutTests(Base):
    def test_l02_red_then_green(self):
        self.fails(L02_SPEC, "L02")
        good = dict(L02_SPEC)
        del good["order"]
        out = os.path.join(self.dir, "ok.svg")
        rc, so, _ = run(self.spec(good, "good.json"), "--out", out)
        self.assertEqual(rc, 0, so)
        self.assertTrue(os.path.isfile(out))

    def test_build_has_no_overlap_or_edge_through_nodes(self):
        mod = load_module()
        specs = [example(k) for k in ("flow", "block", "sequence", "state")] + [BIG_FLOW]
        for spec in specs:
            with self.subTest(type=spec["type"], nodes=len(spec["nodes"])):
                m, problems, _ = mod.build(spec)
                self.assertEqual([p.line() for p in problems], [])
                ids = [n["id"] for n in m["nodes"]]
                boxes = dict((i, mod.node_box(m, i)) for i in ids)
                for a in range(len(ids)):
                    for b in range(a + 1, len(ids)):
                        self.assertFalse(mod.overlap(boxes[ids[a]], boxes[ids[b]]), (ids[a], ids[b]))
                if m["type"] == "sequence":
                    continue
                for e in m["edges"]:
                    pts = e["points"]
                    for k in range(len(pts) - 1):
                        for i in ids:
                            if (i == e["from"] and k == 0) or (i == e["to"] and k == len(pts) - 2):
                                continue
                            self.assertFalse(mod.seg_hits_box(pts[k], pts[k + 1], boxes[i]),
                                             (e["from"], e["to"], i))

    def test_big_flow_cli(self):
        rc, so, _ = run(self.spec(BIG_FLOW), "--out", os.path.join(self.dir, "big.svg"))
        self.assertEqual(rc, 0, so)


class ContractTests(Base):
    def test_json_output(self):
        path = self.spec(example("flow"))
        rc, so, _ = run(path, "--json")
        self.assertEqual(rc, 0)
        data = json.loads(so)
        for key in ("ok", "problems", "warnings", "would_write"):
            self.assertIn(key, data)
        self.assertTrue(data["ok"])
        out = os.path.join(self.dir, "j.svg")
        rc, so, _ = run(path, "--out", out, "--json")
        data = json.loads(so)
        self.assertIn("written", data)
        self.assertEqual(len(data["written"]), 1)
        dry = os.path.join(self.dir, "k.svg")
        rc, so, _ = run(path, "--out", dry, "--dry-run", "--json")
        self.assertEqual(len(json.loads(so)["would_write"]), 1)
        self.assertFalse(os.path.exists(dry))

    def test_many_problems_are_cut(self):
        nodes = [{"id": "n%d" % i, "label": "x" * 50} for i in range(30)]
        path = self.spec({"type": "flow", "nodes": nodes})
        rc, so, _ = run(path)
        self.assertEqual(rc, 1)
        self.assertLessEqual(len(so.splitlines()), 40)
        self.assertIn("--dry-run --json", so)
        rc, so, _ = run(path, "--dry-run", "--json")
        self.assertLessEqual(len(so), 30000)
        self.assertFalse(json.loads(so)["ok"])

    def test_json_size_cap(self):
        nodes = [{"id": "n%d" % i, "label": "x" * 100} for i in range(200)]
        rc, so, _ = run(self.spec({"type": "flow", "nodes": nodes}), "--json")
        self.assertEqual(rc, 1)
        self.assertLessEqual(len(so), 30000)
        json.loads(so)

    def test_existing_output_needs_force(self):
        path = self.spec(example("flow"))
        out = put(self.dir, "keep.svg", "OLD")
        self.assertEqual(run(path, "--out", out)[0], 2)
        self.assertEqual(open(out, encoding="utf-8").read(), "OLD")
        self.assertEqual(run(path, "--out", out, "--force")[0], 0)
        self.assertNotEqual(open(out, encoding="utf-8").read(), "OLD")

    def test_usage_errors(self):
        path = self.spec(example("flow"))
        out = os.path.join(self.dir, "a.png")
        self.assertEqual(run(path, "--out", out)[0], 2)
        self.assertFalse(os.path.exists(out))
        self.assertEqual(run()[0], 2)
        self.assertEqual(run(os.path.join(self.dir, "missing.json"))[0], 2)

    def test_no_out_writes_nothing(self):
        path = self.spec(example("block"))
        rc, _, _ = run(path, cwd=self.dir)
        self.assertEqual(rc, 0)
        self.assertEqual(sorted(os.listdir(self.dir)), ["spec.json"])


class EscapeTests(Base):
    def test_labels_survive(self):
        labels = ["Kiểm tra đơn hàng", "注文を確認", 'Say "hi" & <go>; ok']
        spec = {"type": "flow", "lang": "vi",
                "nodes": [{"id": "n%d" % i, "label": l} for i, l in enumerate(labels)],
                "edges": [{"from": "n0", "to": "n1", "label": "Gửi & nhận"}, {"from": "n1", "to": "n2"}]}
        outs = [os.path.join(self.dir, "e" + e) for e in (".svg", ".drawio", ".md")]
        args = [self.spec(spec)]
        for o in outs:
            args += ["--out", o]
        rc, so, se = run(*args)
        self.assertEqual(rc, 0, so + se)
        svg = ET.parse(outs[0]).getroot()
        texts = [t.text for t in svg.iter("{http://www.w3.org/2000/svg}text")]
        for l in labels + ["Gửi & nhận"]:
            self.assertIn(l, texts)
        dio = ET.parse(outs[1]).getroot()
        values = [c.get("value") for c in dio.iter("mxCell")]
        for l in labels + ["Gửi & nhận"]:
            self.assertIn(l, values)
        md = open(outs[2], encoding="utf-8").read()
        self.assertIn("Kiểm tra đơn hàng", md)
        self.assertIn("注文を確認", md)
        self.assertNotIn('Say "hi"', md)
        self.assertNotIn("<go>", md)

    # red before the fix of mm_text (07/12: ";" was escaped after "&" and '"', giving '#quot#59;')
    def test_mermaid_entities_intact(self):
        spec = {"type": "flow", "nodes": [{"id": "a", "label": 'Say "hi" & go'}]}
        out = os.path.join(self.dir, "m.mmd")
        self.assertEqual(run(self.spec(spec), "--out", out)[0], 0)
        text = open(out, encoding="utf-8").read()
        self.assertIn("#quot;", text)
        self.assertIn("#amp;", text)


GOLDEN = {   # sha256 of .svg, .drawio, .mmd written by diagram.py before "tone" existed (examples + BIG_FLOW)
    "flow": ["dfa97c133f7728a39d42cf83a7904f92d8aac02d9ff96d21bd36a984ef360b2e",
             "a4226d79c82428b734e6e46555019294ec204bca5041746b703bb1fa1a92de2b",
             "2d6e798bac7123eade0526c6bcf765e269229c0e66c427abe9939ad99afcc9c0"],
    "block": ["61e6a5c6b9bdfd04fef0da4d8c539ce9b1995bb68a11b9b64ffb6ba88932ea55",
              "58b50cfb22c1fcec864842d5d0daee931b02399a294eb02ba2ad8b7e6720d679",
              "07b3baa70c36636ec92c72933471c088d31e7017605d039322a364ddb653878e"],
    "sequence": ["12ac03f662a496c5cb34430560fcb943b95b0273f7926670f7d82f3bde0e98a1",
                 "1ff3971dcbb4475c835f5eb160e8bdb60bf51ad595eae4bae9884f902da464eb",
                 "b1ed1d24637b86494ebfb5fbe7f57238de76dedf1d684d51f8696d236fefd313"],
    "state": ["c17f6fd4858df260e5b1921553835c285ec6e730cca526a697cd9b3fc8a66974",
              "6feb288223e8ea449b70a9c6438282b72735337beab7e877c569c3b9c9d7429e",
              "f05668ff8dfd923061f6ab83d5100c154f1785bf99bb91c269eca25bd6baa150"],
    "big": ["01a69c1e1bc55f6f4b5c2814dabde86a430df1a5e02b93e64c6f8ef070780a1e",
            "5c17d83dfa65eef2543eca5f350261484c869ca71b36a01724295d9e202bfa28",
            "3439cf27bd1dad890080573fdf91a3b998e2d73347af2d1fbe35e37be4d6f0a3"],
}
TONE_NAMES = ("blue", "green", "purple", "amber", "rose", "teal")


class ToneTests(Base):
    def build(self, data, script=SCRIPT, name="t"):
        outs = [os.path.join(self.dir, name + e) for e in (".svg", ".drawio", ".mmd")]
        args = [self.spec(data, name + ".json")]
        for o in outs:
            args += ["--out", o]
        rc, so, se = run(*args, script=script)
        texts = []
        for o in outs:
            if os.path.isfile(o):
                with open(o, encoding="utf-8") as handle:
                    texts.append(handle.read())
            else:
                texts.append("")
        return rc, so, texts

    def toned(self, kind="flow"):
        data = example(kind)
        for n, tone in zip(data["nodes"], TONE_NAMES):
            if n.get("shape") not in ("initial", "final"):
                n["tone"] = tone
        return data

    def test_six_tones_with_enough_contrast(self):
        mod = load_module()
        self.assertEqual(tuple(mod.TONES), TONE_NAMES)
        self.assertEqual(mod.tone_problems(), [])
        for tone, (fill, stroke, text) in mod.TONES.items():
            with self.subTest(tone=tone):
                self.assertGreaterEqual(mod.contrast(text, fill), 4.5)
        self.assertAlmostEqual(mod.contrast("#000000", "#FFFFFF"), 21.0, places=1)

    def test_valid_tone_colours_in_all_outputs(self):
        mod = load_module()
        for kind in ("flow", "block", "state"):
            with self.subTest(kind=kind):
                data = self.toned(kind)
                rc, so, (svg, drawio, mmd) = self.build(data, name=kind)
                self.assertEqual(rc, 0, so)
                ET.fromstring(svg)
                used = [n["tone"] for n in data["nodes"] if "tone" in n]
                for tone in used:
                    fill, stroke, text = mod.TONES[tone]
                    self.assertIn('fill="%s" stroke="%s"' % (fill, stroke), svg)
                    self.assertIn('fill="%s"' % text, svg)
                    self.assertIn("fillColor=%s;strokeColor=%s;" % (fill, stroke), drawio)
                    self.assertIn("fontColor=%s;" % text, drawio)
                    self.assertIn("classDef tone_%s fill:%s,stroke:%s,color:%s" % (tone, fill, stroke, text), mmd)
                    self.assertIn("tone_" + tone + "\n", mmd)

    def test_sequence_tone_in_svg_and_drawio_only(self):
        mod = load_module()
        data = example("sequence")
        data["nodes"][0]["tone"] = "teal"
        rc, so, (svg, drawio, mmd) = self.build(data, name="seq")
        self.assertEqual(rc, 0, so)
        self.assertIn(mod.TONES["teal"][0], svg)
        self.assertIn(mod.TONES["teal"][0], drawio)
        self.assertNotIn("classDef", mmd)

    def test_unknown_tone_is_s03(self):
        data = example("flow")
        data["nodes"][0]["tone"] = "pink"
        so = self.fails(data, "S03")
        self.assertIn("tone", so)
        self.assertIn("blue", so)

    def test_tone_must_be_text(self):
        data = example("flow")
        data["nodes"][0]["tone"] = 3
        self.fails(data, "S03")

    def test_tone_on_dot_shape_is_s07(self):
        data = example("state")
        dot = [n for n in data["nodes"] if n.get("shape") == "initial"][0]
        dot["tone"] = "blue"
        self.fails(data, "S07")

    def test_no_tone_output_unchanged(self):
        specs = dict((k, example(k)) for k in ("flow", "block", "sequence", "state"))
        specs["big"] = BIG_FLOW
        for key, data in specs.items():
            with self.subTest(spec=key):
                rc, so, _ = self.build(data, name=key)
                self.assertEqual(rc, 0, so)
                got = []
                for e in (".svg", ".drawio", ".mmd"):
                    with open(os.path.join(self.dir, key + e), "rb") as handle:
                        got.append(hashlib.sha256(handle.read()).hexdigest())
                self.assertEqual(got, GOLDEN[key])


class RedProof(Base):
    """Broken copies of diagram.py: the checks of the tests above must be fooled, proving they would catch it."""

    def broken(self, old, new, name):
        with open(SCRIPT, encoding="utf-8") as handle:
            src = handle.read()
        self.assertEqual(src.count(old), 1, old)
        path = os.path.join(self.dir, name)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(src.replace(old, new))
        return path

    def test_blind_layout_check(self):
        broken = self.broken("    if m.get('crossings', 0) > 2:\n",
                             "    problems = []\n    if m.get('crossings', 0) > 2:\n", "d_blind.py")
        spec = self.spec(L02_SPEC)
        self.assertEqual(run(spec)[0], 1)
        self.assertEqual(run(spec, script=broken)[0], 0)

    def test_node_limit_raised(self):
        broken = self.broken("MAX_NODES, MAX_EDGES = 9, 12", "MAX_NODES, MAX_EDGES = 99, 12", "d_nodes.py")
        spec = self.spec({"type": "flow", "nodes": [{"id": "n%d" % i, "label": "Node %d" % i} for i in range(10)]})
        self.assertEqual(run(spec)[0], 1)
        rc, so, _ = run(spec, script=broken)
        self.assertEqual(rc, 0, so)

    def test_label_limit_raised(self):
        broken = self.broken("LABEL_MAX_CHARS, LABEL_MAX_LINES, WRAP_PX = 40, 2, 190",
                             "LABEL_MAX_CHARS, LABEL_MAX_LINES, WRAP_PX = 999, 2, 190", "d_label.py")
        # 44 characters, two lines: only the character limit (not the line limit) is raised in the copy
        spec = self.spec({"type": "flow", "nodes": [{"id": "a", "label": "Check the order and the stock of each item"}]})
        self.assertEqual(run(spec)[0], 1)
        rc, so, _ = run(spec, script=broken)
        self.assertEqual(rc, 0, so)

    def test_tone_low_contrast(self):
        broken = self.broken("'blue': ('#E3EEFC', '#2A5DB0', '#17376B')", "'blue': ('#E3EEFC', '#2A5DB0', '#C8D8F0')",
                             "d_tone.py")
        with open(broken, encoding="utf-8") as handle:
            src = handle.read()
        spec = importlib.util.spec_from_file_location("diagram_broken_tone", broken)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        self.assertEqual(mod.tone_problems(), ["blue"])
        self.assertLess(mod.contrast(*reversed(mod.TONES["blue"][0::2])), 4.5)
        self.assertIn("#C8D8F0", src)

    def test_unknown_tone_check_off(self):
        broken = self.broken("if 'tone' in n and tone not in TONES:", "if False:", "d_tone2.py")
        spec = self.spec({"type": "flow", "nodes": [{"id": "a", "label": "Step", "tone": "pink"}]})
        self.assertEqual(run(spec)[0], 1)
        rc, so, se = run(spec, script=broken)
        self.assertNotEqual(rc, 1, so)   # accepted (or crashes) instead of the S03 line
        self.assertFalse(any(l.startswith("S03 ") for l in so.splitlines()))


if __name__ == "__main__":
    unittest.main()
