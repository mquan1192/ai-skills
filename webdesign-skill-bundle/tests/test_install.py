"""Test install.py của gói webdesign trên thư mục tạm (không đụng dự án hay ~/.claude thật).
Chạy: python -B tests/test_install.py"""
import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

BUNDLE = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("install", BUNDLE / "install.py")
install = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(install)

SKILL = ".claude/skills/q-webdesign/"


def run(*argv):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = install.main(list(argv) + ["--python", sys.executable])
    return code, out.getvalue()


class InstallTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="webdesign-install-")
        self.target = Path(self.tmp.name) / "du-an"
        self.target.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def files(self, base=None):
        base = base or self.target
        return sorted(p.relative_to(base).as_posix() for p in base.rglob("*") if p.is_file())

    def test_manifest_matches_bundle(self):
        install.load_manifest()

    def test_needs_exactly_one_place(self):
        code, out = run()
        self.assertEqual(code, 2, out)
        with self.assertRaises(SystemExit):        # argparse: the two options exclude each other
            with contextlib.redirect_stderr(io.StringIO()):
                run("--target", str(self.target), "--personal")

    def test_dry_run_writes_nothing(self):
        code, out = run("--target", str(self.target))
        self.assertEqual(code, 0, out)
        self.assertIn("Chạy thử", out)
        self.assertEqual(self.files(), [])

    def test_apply_idempotent_and_uninstall(self):
        code, out = run("--target", str(self.target), "--apply", "--yes")
        self.assertEqual(code, 0, out)
        for rel in (SKILL + "SKILL.md", SKILL + "scripts/ui_lint.py", SKILL + "references/contrast-gate.md",
                    ".webdesign/README_VN.md", ".webdesign/install-record.json"):
            self.assertTrue((self.target / rel).is_file(), rel)
        self.assertFalse((self.target / "CLAUDE.md").exists())
        self.assertFalse((self.target / ".claude/settings.json").exists())
        gate = (self.target / SKILL / "references/contrast-gate.md").read_text(encoding="utf-8")
        self.assertIn("`%s scripts/contrast_gate.py" % install.pylauncher.normalize(sys.executable), gate)
        code, out = run("--target", str(self.target), "--apply", "--yes")
        self.assertEqual(code, 0, out)
        self.assertIn("Sẽ ghi: 0 file", out)
        code, out = run("--target", str(self.target), "--uninstall", "--apply", "--yes")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.files(), [])

    def test_python_command_kept_byte_identical(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            install.LAUNCHER = "python"
        data = install.source_bytes("skills/q-webdesign/references/contrast-gate.md")
        self.assertEqual(data, (BUNDLE / "skills/q-webdesign/references/contrast-gate.md").read_bytes())

    def test_existing_skill_is_kept_without_adopt(self):
        own = self.target / SKILL / "SKILL.md"
        own.parent.mkdir(parents=True)
        own.write_text("---\nname: q-webdesign\n---\nMY-OWN-SKILL\n", encoding="utf-8")
        code, out = run("--target", str(self.target), "--apply", "--yes")
        self.assertEqual(code, 1, out)
        self.assertIn("--adopt", out)
        self.assertEqual(own.read_text(encoding="utf-8"), "---\nname: q-webdesign\n---\nMY-OWN-SKILL\n")
        code, out = run("--target", str(self.target), "--apply", "--yes", "--adopt")
        self.assertEqual(code, 0, out)
        self.assertNotIn("MY-OWN-SKILL", own.read_text(encoding="utf-8"))
        code, out = run("--target", str(self.target), "--uninstall", "--apply", "--yes")
        self.assertEqual(code, 0, out)
        self.assertEqual(own.read_text(encoding="utf-8"), "---\nname: q-webdesign\n---\nMY-OWN-SKILL\n")

    def test_edited_file_survives_uninstall(self):
        run("--target", str(self.target), "--apply", "--yes")
        f = self.target / SKILL / "patterns/cards.md"
        f.write_text("edited\n", encoding="utf-8")
        code, out = run("--target", str(self.target), "--uninstall", "--apply", "--yes")
        self.assertEqual(code, 0, out)
        self.assertEqual(f.read_text(encoding="utf-8"), "edited\n")

    def test_personal_uses_claude_config_dir(self):
        cfg = Path(self.tmp.name) / "cfg"
        old = os.environ.get("CLAUDE_CONFIG_DIR")
        os.environ["CLAUDE_CONFIG_DIR"] = str(cfg)
        try:
            code, out = run("--personal", "--apply", "--yes")
            self.assertEqual(code, 0, out)
            self.assertTrue((cfg / "skills/q-webdesign/SKILL.md").is_file())
            code, out = run("--personal", "--uninstall", "--apply", "--yes")
            self.assertEqual(code, 0, out)
            self.assertEqual(self.files(cfg), [])
        finally:
            if old is None:
                os.environ.pop("CLAUDE_CONFIG_DIR", None)
            else:
                os.environ["CLAUDE_CONFIG_DIR"] = old

    def test_target_inside_bundle_refused(self):
        code, out = run("--target", str(BUNDLE / "skills"))
        self.assertEqual(code, 2, out)


if __name__ == "__main__":
    unittest.main()
