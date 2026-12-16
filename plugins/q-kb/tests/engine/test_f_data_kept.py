"""F (3.1.0): no KB data is lost by an upgrade, a way back, an index migration or an uninstall. Sample KB only.

The old engine is not shipped, so what 3.0.1 accepts is fixed here as data: the configuration hash it stores, the exact
proposal fields it reads, the configuration keys it knows."""
import hashlib
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

from support import SKILL, Fixture
from core import DEFAULTS, QError, Store, digest, json_text
import engine
import migrate
import semantic
from test_b0_migrate import to_schema_1

TABLES = ("proposals", "reviews", "history")
FIELDS_301 = {"source", "target", "relation", "rationale", "evidence"}
NEW_KEYS = {"page_frontmatter"}                      # configuration keys engine 3.0.1 does not know


def rows(path):
    with closing(sqlite3.connect(path)) as db:
        return {t: db.execute("SELECT * FROM %s ORDER BY id" % t).fetchall() for t in TABLES}


def files(root, *folders):
    out = {}
    for folder in folders:
        for path in sorted((root / folder).rglob("*")) if (root / folder).is_dir() else [root / folder]:
            if path.is_file():
                out[path.relative_to(root).as_posix()] = hashlib.sha256(path.read_bytes()).hexdigest()
    return out


class DataKeptTests(Fixture):
    def fill(self):
        """Approved, rejected and pending proposals, one with a confidence, and history rows."""
        ids = {"approved": self.import_proposal(dict(self.proposal(relation="REQUIRES"), confidence=0.85)),
               "rejected": self.import_proposal(self.proposal(relation="USES")),
               "pending": self.import_proposal(self.proposal(relation="IMPLEMENTS"))}
        semantic.review(self.store, ids["approved"], "APPROVED", "Reviewer", "Checked both sections", True)
        semantic.review(self.store, ids["rejected"], "REJECTED", "Reviewer", "Not supported")
        self.write("docs/legacy.md", "# Old policy\nEdited so history gets a row.\n")
        engine.update(self.store)
        self.store.db.commit()
        return ids

    def tearDown(self):
        try:
            self.store.db.close()
        finally:
            self.temp.cleanup()

    def test_index_of_301_is_current_and_not_reparsed(self):
        self.fill()
        old_hash = digest(json_text({k: v for k, v in self.store.cfg.items() if k not in NEW_KEYS}))     # as 3.0.1 stores it
        self.store.setmeta("config_hash", old_hash)
        self.store.db.commit()
        before, pages = rows(self.store.path), files(self.root, "docs", ".qkb/config.json")
        self.assertEqual(engine.status(self.store)["state"], "CURRENT")
        result = engine.update(self.store)
        self.assertEqual((result["added"], result["modified"], result["deleted"], result["semantic_stale"]), (0, 0, 0, 0))
        self.assertEqual(rows(self.store.path), before)
        self.assertEqual(files(self.root, "docs", ".qkb/config.json"), pages)
        self.assertEqual(self.store.getmeta("config_hash"), old_hash)                                # 3.0.1 stays CURRENT too

    def test_report_setting_does_not_touch_the_index_but_scope_does(self):
        self.store.cfg["page_frontmatter"] = {"topic": ["owner"]}
        self.assertEqual(engine.status(self.store)["state"], "CURRENT")
        self.store.cfg["chunk_lines"] = 50
        self.assertEqual(engine.status(self.store)["state"], "STALE")

    def test_stored_proposals_keep_the_301_fields(self):
        ids = self.fill()
        for row in self.store.rows("SELECT payload FROM proposals"):
            self.assertEqual(set(json.loads(row["payload"])), FIELDS_301)
        shown = {p["id"]: p for p in semantic.show(self.store)["proposals"]}
        self.assertEqual(shown[ids["approved"]]["confidence"], 0.85)
        self.assertEqual(shown[ids["approved"]]["decision"], "APPROVED")

    def test_init_writes_no_key_unknown_to_301(self):
        with tempfile.TemporaryDirectory(prefix="qkb-f-init-") as folder:
            proc = subprocess.run([sys.executable, "-s", str(SKILL / "scripts/qkb.py"), "--root", folder, "init"],
                                  capture_output=True, timeout=60)
            self.assertEqual(proc.returncode, 0, proc.stdout)
            self.assertFalse(NEW_KEYS & set(json.loads((Path(folder) / ".qkb/config.json").read_text(encoding="utf-8"))))

    def test_migrate_keeps_every_row_and_the_backup(self):
        ids = self.fill()
        self.store.db.close()
        to_schema_1(self.store.path)
        before, pages = rows(self.store.path), files(self.root, "docs", ".qkb/config.json")
        result = migrate.run(self.root, dict(DEFAULTS))
        after = rows(self.store.path)
        for table in TABLES:
            self.assertEqual(after[table][:len(before[table])], before[table], table)                # content, not only counts
        self.assertEqual(rows(self.root / result["backup"]), before)
        self.assertEqual(files(self.root, "docs", ".qkb/config.json"), pages)
        with Store(self.root, dict(DEFAULTS)) as store:
            self.assertIn(ids["approved"], [e["id"] for e in engine.graph_edges(store) if e["state"] == "CURRENT"])
            self.assertEqual(semantic.score_of(store, ids["approved"]), 0.85)

    def test_migrate_that_breaks_half_way_gives_the_old_index_back(self):
        self.fill()
        self.store.db.close()
        to_schema_1(self.store.path)
        before, sha = rows(self.store.path), files(self.root, ".qkb/cache/index.sqlite3")
        original = engine.resolve_refs                      # breaks inside the rebuild, after pages were written

        def broken(store):
            raise QError("simulated failure")
        engine.resolve_refs = broken
        try:
            with self.assertRaises(QError):
                migrate.run(self.root, dict(DEFAULTS))
        finally:
            engine.resolve_refs = original
        self.assertEqual(files(self.root, ".qkb/cache/index.sqlite3"), sha)
        self.assertEqual(rows(self.store.path), before)
        self.assertEqual(migrate.run(self.root, dict(DEFAULTS))["state"], "MIGRATED")                 # and it can be run again


class UninstallTests(unittest.TestCase):
    def test_uninstall_keeps_kb_settings_index_and_backups(self):
        plugin = SKILL.parent
        with tempfile.TemporaryDirectory(prefix="qkb-f-uninstall-") as folder:
            root, copy = Path(folder) / "project", Path(folder) / "plugin"
            root.mkdir()
            # a copy with its own manifest: this test checks the uninstall, not the state of the working tree
            shutil.copytree(plugin, copy, ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "tests"))
            listed = {p.relative_to(copy).as_posix(): {"sha256": hashlib.sha256(p.read_bytes()).hexdigest(), "bytes": p.stat().st_size}
                      for p in copy.rglob("*") if p.is_file() and p.name != "MANIFEST.json"}
            (copy / "MANIFEST.json").write_text(json.dumps({"files": listed}), encoding="utf-8")

            def run(*args):
                proc = subprocess.run([sys.executable, "-I", "-B", str(copy / "setup/install.py"), "--target", str(root), *args],
                                      capture_output=True, timeout=120)
                self.assertEqual(proc.returncode, 0, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace"))
            run("--apply", "--language", "en")
            for path, text in {"kb/README.md": "# KB\n", "kb/p/page.md": "# Page\n\nText.\n", ".qkb/backups/index-old.sqlite3": "backup",
                               ".qkb/proposals/input.json": "[]"}.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text, encoding="utf-8")
            qkb = subprocess.run([sys.executable, "-s", str(root / ".qkb/engine/scripts/qkb.py"), "--root", str(root), "build"],
                                 capture_output=True, timeout=120)
            self.assertEqual(qkb.returncode, 0, qkb.stdout)
            keep = ("kb", "kb.config.json", ".qkb/config.json", ".qkb/backups", ".qkb/proposals", ".qkb/cache/index.sqlite3")
            before = files(root, *keep)
            self.assertGreaterEqual(len(before), 7)
            run("--uninstall", "--apply")
            self.assertEqual(files(root, *[k for k in keep if (root / k).exists()]), before)
            self.assertFalse((root / ".qkb/engine/scripts/qkb.py").exists())


if __name__ == "__main__":
    unittest.main()
