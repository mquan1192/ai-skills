"""F (3.1.0 item 5): `qkb hubs` — hub pages and orphan pages, README / INDEX and glossary rules, --project, read only."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from support import SKILL
from core import DEFAULTS, Store, load_config
import engine
import reports

PAGES = {
    "kb/p/INDEX.md": "# Index\n\n- [core](core.md)\n- [listed](listed.md)\n- [glossary](glossary.md)\n",
    "kb/p/core.md": "# Core\n\nSee [a](a.md) and itself [core](core.md).\n",
    "kb/p/a.md": "# A\n\n[core](core.md) twice [core](core.md#core), [glossary](glossary.md)\n",
    "kb/p/b.md": "# B\n\n[core](core.md), [glossary](glossary.md), [other](../q/other.md)\n",
    "kb/p/listed.md": "# Listed\n\nOnly the INDEX links here.\n",
    "kb/p/glossary.md": "# Glossary\n\nterms\n",
    "kb/q/other.md": "# Other\n\nLinked from project p only.\n",
    "kb/q/alone.md": "# Alone\n",
    "kb/q/README.md": "# Q\n",
}


class HubTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory(prefix="qkb-f-hubs-")
        cls.root = Path(cls.temp.name)
        for path, text in PAGES.items():
            dest = cls.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text, encoding="utf-8", newline="\n")
        (cls.root / ".qkb").mkdir()
        cfg = dict(DEFAULTS, knowledge_paths=["kb"], source_paths=[], project_roots=["kb"])
        (cls.root / ".qkb/config.json").write_text(json.dumps(cfg), encoding="utf-8")
        cls.store = Store(cls.root, load_config(cls.root), create=True)
        engine.update(cls.store)
        cls.store.db.commit()
        cls.result = reports.hub_report(cls.store)

    @classmethod
    def tearDownClass(cls):
        cls.store.db.close()
        cls.temp.cleanup()

    def test_hubs_count_distinct_pages_without_listing_pages(self):
        hubs = {h["path"]: h for h in self.result["hubs"]}
        self.assertEqual(self.result["hubs"][0], {"path": "kb/p/core.md", "inbound": 2, "outbound": 1})   # a, b; not INDEX, not itself
        self.assertNotIn("kb/p/glossary.md", hubs)
        self.assertNotIn("kb/p/INDEX.md", hubs)
        self.assertNotIn("kb/p/listed.md", hubs)          # linked from INDEX only

    def test_orphans(self):
        self.assertEqual(self.result["orphans"], ["kb/p/b.md", "kb/q/alone.md"])
        self.assertEqual(self.result["orphan_count"], 2)

    def test_project_limits_the_report_not_the_links(self):
        result = reports.hub_report(self.store, project="q")
        self.assertEqual((result["project"], result["pages"]), ("q", 3))
        self.assertEqual(result["orphans"], ["kb/q/alone.md"])      # other.md is linked from project p
        self.assertEqual([h["path"] for h in result["hubs"]], ["kb/q/other.md"])

    def test_top_cuts_lists_not_counts(self):
        result = reports.hub_report(self.store, top=1)
        self.assertEqual((len(result["hubs"]), len(result["orphans"]), result["orphan_count"]), (1, 1, 2))
        self.assertGreater(result["hub_count"], 1)

    def test_cli(self):
        proc = subprocess.run([sys.executable, "-s", str(SKILL / "scripts/qkb.py"), "--root", str(self.root), "hubs", "--project", "p",
                               "--format", "json"], text=True, encoding="utf-8", capture_output=True, timeout=60)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertEqual(json.loads(proc.stdout)["orphans"], ["kb/p/b.md"])


if __name__ == "__main__":
    unittest.main()
