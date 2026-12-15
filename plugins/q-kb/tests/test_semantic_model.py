"""Optional local embedding model (multilingual-e5-small): search must work with and without it.

Runs the real CLI (engine/scripts/qkb.py) and setup/model_check.py in sub-processes. Standard library only; no model
is downloaded. Set KB_PLUGIN_ROOT to test another copy of the plugin (the red-proof script does this).
Set KB_E5_MODEL_DIR to a prepared model folder (onnx/model.onnx + tokenizer.json) to run the smoke test; otherwise
it is skipped.
"""
import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PLUGIN = Path(os.environ.get("KB_PLUGIN_ROOT") or Path(__file__).resolve().parents[1])
QKB = PLUGIN / "engine" / "scripts" / "qkb.py"
CHECK = PLUGIN / "setup" / "model_check.py"
PAGE = "# Garage\n## Car fix\nHow to fix a car engine at the garage: open the hood, check the oil.\n"


def run(script, *args):
    return subprocess.run([sys.executable, "-I", "-B", str(script), *args], capture_output=True, text=True,
                          encoding="utf-8", timeout=120)


_TEMPLATE = {}


def _template():
    """One built project, copied for every test (a build takes several seconds)."""
    if "dir" not in _TEMPLATE:
        tmp = tempfile.TemporaryDirectory(prefix="kb-model-tpl-")
        _TEMPLATE["tmp"] = tmp
        root = Path(tmp.name)
        (root / "kb").mkdir()
        (root / "kb" / "garage.md").write_text(PAGE, encoding="utf-8")
        (root / ".qkb").mkdir()
        (root / ".qkb" / "config.json").write_text(json.dumps({"knowledge_paths": ["kb"]}), encoding="utf-8")
        built = run(QKB, "--root", str(root), "build")
        if built.returncode != 0:
            raise RuntimeError("template build failed: " + built.stdout + built.stderr)
        _TEMPLATE["dir"] = root
    return _TEMPLATE["dir"]


def tearDownModule():
    if "tmp" in _TEMPLATE:
        _TEMPLATE["tmp"].cleanup()


class Project:
    def __init__(self, case, embedding):
        tmp = tempfile.TemporaryDirectory(prefix="kb-model-")
        case.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "p"
        shutil.copytree(_template(), self.root)
        cfg = {"knowledge_paths": ["kb"]}
        if embedding is not None:
            cfg["embedding"] = embedding
        (self.root / ".qkb" / "config.json").write_text(json.dumps(cfg), encoding="utf-8")

    def model_dir(self, name="e5"):
        return self.root / ".qkb" / "models" / name

    def search(self, *extra):
        return run(QKB, "--root", str(self.root), "search", "fix car engine", "--format", "json", *extra)

    def check(self, *extra):
        return run(CHECK, "--root", str(self.root), *extra)


ON = {"backend": "onnx-local", "model": "e5", "mode": "on"}


class FallbackCase(unittest.TestCase):
    def assert_fallback(self, proc, reason_part):
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertNotIn("Traceback", proc.stdout + proc.stderr)
        data = json.loads(proc.stdout)
        self.assertTrue(data["results"], "keyword results must still be returned")
        self.assertEqual(data["results"][0]["path"], "kb/garage.md")
        sem = data["semantic"]
        self.assertIs(sem["used"], False)
        self.assertIn(reason_part, sem["reason"])
        return sem

    def test_default_config_is_keyword_only(self):
        p = Project(self, None)
        sem = self.assert_fallback(p.search(), "off")
        self.assertNotIn("state", sem)
        c = p.check()
        self.assertEqual(c.returncode, 0)
        self.assertIn("kb-model: OFF", c.stdout)

    def test_model_absent(self):
        p = Project(self, ON)
        sem = self.assert_fallback(p.search("--semantic", "on"), "model files missing")
        self.assertEqual(sem["state"], "unavailable")
        c = p.check()
        self.assertEqual(c.returncode, 0)
        self.assertIn("kb-model: ABSENT", c.stdout)
        self.assertIn("keyword search is used", c.stdout)
        self.assertEqual(len(c.stdout.strip().splitlines()), 1)

    def test_model_absent_auto_mode_and_text_output(self):
        p = Project(self, {**ON, "mode": "auto"})
        self.assert_fallback(p.search(), "")
        text = run(QKB, "--root", str(p.root), "search", "fix car engine")
        self.assertEqual(text.returncode, 0)
        self.assertNotIn("Traceback", text.stdout + text.stderr)
        self.assertIn("kb/garage.md", text.stdout)

    def test_embed_without_model_is_a_clean_error(self):
        p = Project(self, ON)
        proc = run(QKB, "--root", str(p.root), "embed")
        self.assertNotEqual(proc.returncode, 0)
        self.assertNotIn("Traceback", proc.stdout + proc.stderr)
        self.assertIn("model files missing", proc.stdout + proc.stderr)

    def test_broken_wrong_files(self):
        p = Project(self, ON)
        d = p.model_dir()
        d.mkdir(parents=True)
        (d / "readme.txt").write_text("not a model", encoding="utf-8")
        sem = self.assert_fallback(p.search("--semantic", "on"), "model files missing")
        self.assertEqual(sem["state"], "unavailable")
        c = p.check()
        self.assertEqual(c.returncode, 1)
        self.assertIn("kb-model: BROKEN", c.stdout)
        self.assertIn("keyword search is used", c.stdout)

    def test_broken_no_record(self):
        p = Project(self, ON)
        d = p.model_dir()
        (d / "onnx").mkdir(parents=True)
        (d / "onnx" / "model.onnx").write_bytes(b"fake")
        (d / "tokenizer.json").write_text("{}", encoding="utf-8")
        self.assert_fallback(p.search("--semantic", "on"), "MODEL.txt")
        c = p.check()
        self.assertEqual(c.returncode, 1)
        self.assertIn("MODEL.txt", c.stdout)

    def test_broken_hash_mismatch(self):
        p = Project(self, ON)
        d = p.model_dir()
        (d / "onnx").mkdir(parents=True)
        (d / "onnx" / "model.onnx").write_bytes(b"fake")
        (d / "tokenizer.json").write_text("{}", encoding="utf-8")
        (d / "MODEL.txt").write_text("onnx/model.onnx  sha256 %s\ntokenizer.json  sha256 %s\n"
                                     % ("0" * 64, hashlib.sha256(b"{}").hexdigest()), encoding="utf-8")
        self.assert_fallback(p.search("--semantic", "on"), "sha256")
        c = p.check("--json")
        self.assertEqual(c.returncode, 1)
        self.assertEqual(json.loads(c.stdout)["state"], "BROKEN")
        self.assertIn("sha256 mismatch", json.loads(c.stdout)["reason"])

    def test_matching_hashes_depend_on_runtime_only(self):
        p = Project(self, ON)
        d = p.model_dir()
        (d / "onnx").mkdir(parents=True)
        (d / "onnx" / "model.onnx").write_bytes(b"fake")
        (d / "tokenizer.json").write_text("{}", encoding="utf-8")
        (d / "MODEL.txt").write_text("onnx/model.onnx  sha256 %s\ntokenizer.json  sha256 %s\n"
                                     % (hashlib.sha256(b"fake").hexdigest(), hashlib.sha256(b"{}").hexdigest()),
                                     encoding="utf-8")
        have = all(importlib.util.find_spec(m) for m in ("onnxruntime", "numpy"))
        c = p.check("--json")
        data = json.loads(c.stdout)
        self.assertEqual(data["state"], "READY" if have else "BROKEN")
        self.assertEqual(c.returncode, 0 if have else 1)
        # fake model bytes: search must still never fail, whatever the runtime
        proc = p.search("--semantic", "on")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertNotIn("Traceback", proc.stdout + proc.stderr)
        self.assertIs(json.loads(proc.stdout)["semantic"]["used"], False)

    def test_bad_config_value_is_reported(self):
        p = Project(self, {"backend": "onnx-local", "model": "../x", "mode": "on"})
        c = p.check()
        self.assertEqual(c.returncode, 1)
        self.assertIn("kb-model: BROKEN", c.stdout)


@unittest.skipUnless(os.environ.get("KB_E5_MODEL_DIR"), "KB_E5_MODEL_DIR not set: no real model, smoke test skipped")
class RealModelSmoke(unittest.TestCase):
    def test_model_search(self):
        src = Path(os.environ["KB_E5_MODEL_DIR"])
        p = Project(self, ON)
        shutil.copytree(src, p.model_dir())
        record = p.model_dir() / "MODEL.txt"
        if not record.is_file():
            lines = []
            for rel in ("onnx/model.onnx", "tokenizer.json"):
                f = p.model_dir() / rel
                if not f.is_file() and rel.startswith("onnx/"):
                    rel, f = "model.onnx", p.model_dir() / "model.onnx"
                lines.append("%s  sha256 %s" % (rel, hashlib.sha256(f.read_bytes()).hexdigest()))
            record.write_text("\n".join(lines) + "\n", encoding="utf-8")
        c = p.check()
        self.assertEqual(c.returncode, 0, c.stdout)
        self.assertIn("kb-model: READY", c.stdout)
        emb = run(QKB, "--root", str(p.root), "embed", "--apply")
        self.assertEqual(emb.returncode, 0, emb.stdout + emb.stderr)
        proc = p.search("--semantic", "on")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIs(json.loads(proc.stdout)["semantic"]["used"], True)


if __name__ == "__main__":
    unittest.main()
