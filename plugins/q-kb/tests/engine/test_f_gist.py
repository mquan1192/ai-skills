"""F (3.1.0 item 8): one quoted sentence per search result, computed at search time; index schema and rows unchanged."""
import json
import subprocess
import sys
import unittest

from support import SKILL, Fixture
from core import SCHEMA, fold
import engine
import gist


def groups(*words):
    return [[fold(w)] for w in words]


class SentenceTests(unittest.TestCase):
    def test_picks_the_sentence_with_most_query_words(self):
        text = "# Title\nFirst sentence here. The shutter opens after the stage stops. Last one."
        self.assertEqual(gist.sentence(text, groups("shutter", "stage")), "The shutter opens after the stage stops.")
        self.assertEqual(gist.sentence(text, groups("nothing")), "First sentence here.")

    def test_skips_history_headings_code_and_rulers(self):
        text = ("---\ntitle: shutter\n---\n# Shutter\n\n> Last update: 2026-12-10 (shutter moved). Before: 2026-12-01\n- Source: `docs/shutter.md`\n"
                "- 442d747dd2 (2026-12-10, REQ-1) vs ee9cbf04b4: shutter unchanged\n- 2026-11-02: shutter added\n"
                "```\nshutter()\n```\n| --- | --- |\n- **Rule**: see [the stage](stage.md) first.\n")
        self.assertEqual(gist.sentence(text, groups("shutter")), "Rule: see the stage first.")

    def test_history_sentence_inside_a_line_and_table_header(self):
        text = "> Confidential. Source: `docs/rules/` (2026-10-30), shutter.\n\n| Topic | Shutter rule |\n|---|---|\n| Gate | Closed first |\n"
        self.assertEqual(gist.sentence(text, groups("shutter")), "Confidential.")
        self.assertEqual(gist.sentence(text, groups("gate")), "Gate · Closed first")

    def test_vietnamese_and_japanese(self):
        self.assertEqual(gist.sentence("Cập nhật: 10/12/2026\nXóa người dùng phải ghi lịch sử.", groups("lịch sử")), "Xóa người dùng phải ghi lịch sử.")
        self.assertEqual(gist.sentence("更新日: 2026-12-10\n最初の文です。監査ログを保存します。", groups("監査ログ")), "監査ログを保存します。")

    def test_history_only_and_empty(self):
        self.assertEqual(gist.sentence("## History\n- 2026-11-02: page added\n- 2026-11-03: page moved\n"), "2026-11-02: page added")
        self.assertIsNone(gist.sentence("# Only a heading\n"))

    def test_prose_that_starts_like_a_history_line_is_kept(self):
        for text in ("Before you run the retry command: stop the worker.", "Sources of delay: the stage and the camera.",
                     "Nguồn điện dự phòng: bật trước khi chạy.", "Updated settings need a restart: do it at night.",
                     "History of a patient record: kept for five years.", "Revision rules apply here: ask the owner."):
            page = "Last update: 2026-12-01.\n\n" + text + "\n"
            self.assertEqual(gist.sentence(page, groups("worker")), text)
        for line in ("Last updated on 2026-12-01: worker moved", "Before: 2026-12-01 worker", "Nguồn: `docs/worker.md`", "Nguồn chính: docs/worker.md",
                     "Sources (2026-10-30): worker", "Code refs: src/worker.py", "Before 8e7f3a0545 (b436d51f67): worker", "Update 15/12/2026 (REQ-1): worker",
                     "Cập nhật lần cuối: worker", "更新日：2026-12-01 worker", "改訂履歴: worker"):
            self.assertEqual(gist.sentence(line + "\nPlain text.\n", groups("worker")), "Plain text.", line)

    def test_history_only_section_follows_the_question(self):
        text = "## History\n- 2026-11-02: page added\n- 2026-11-03: worker limit raised\n"
        self.assertEqual(gist.sentence(text, groups("worker")), "2026-11-03: worker limit raised")
        self.assertEqual(gist.sentence(text, groups("nothing")), "2026-11-02: page added")

    def test_leading_rule_is_not_frontmatter(self):
        self.assertEqual(gist.sentence("---\nThe worker stops first.\n", groups("worker")), "The worker stops first.")
        self.assertEqual(gist.sentence("---\n\nThe worker stops first.\n\n---\n\nMore text.\n", groups("worker")), "The worker stops first.")
        self.assertEqual(gist.sentence("---\nNote: the worker stops first.\nMore text.\n", groups("worker")), "Note: the worker stops first.")
        self.assertEqual(gist.sentence("---\ntitle: worker\ntags:\n  - worker\n---\nPlain text.\n", groups("worker")), "Plain text.")

    def test_table_row_and_width(self):
        self.assertEqual(gist.sentence("| Delete | Audit required |\n", groups("audit")), "Delete · Audit required")
        self.assertEqual(len(gist.sentence("word " * 100)), gist.WIDTH)


class SearchGistTests(Fixture):
    def cli(self, *args, fmt="json"):
        proc = subprocess.run([sys.executable, "-s", str(SKILL / "scripts/qkb.py"), "--root", str(self.root), *args, "--format", fmt],
                              text=True, encoding="utf-8", capture_output=True, timeout=60)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        return proc.stdout

    def test_every_result_has_a_gist_quoted_from_its_section(self):
        for query in ("Audit workflow", "audit_events database", "UserService", "Xóa người dùng"):
            results = engine.search(self.store, query)["results"]
            self.assertTrue(results)
            for r in results:
                self.assertIn("gist", r)
                if r.get("section_id") and r["gist"] and "·" not in r["gist"]:
                    text = self.store.rows("SELECT content FROM sections WHERE id=?", (r["id"],))[0]["content"].replace("`", "")
                    self.assertIn(r["gist"].rstrip("…")[:40].split("(")[0], text.replace("](audit.md#events)", "").replace("[", ""))
        best = engine.search(self.store, "Deleting requires audit event")["results"][0]
        self.assertEqual(best["gist"], "Deleting a user requires an audit event.")

    def test_classic_explore_and_query_too(self):
        self.store.cfg["ranking"] = "classic"
        self.assertTrue(engine.search(self.store, "Audit workflow")["results"][0]["gist"])
        self.store.cfg["ranking"] = "rrf"
        self.assertTrue(engine.explore(self.store, "Audit workflow")["results"][0]["gist"])
        self.store.db.commit()
        self.assertTrue(json.loads(self.cli("query", "Audit workflow"))["results"][0]["gist"])

    def test_stale_source_gives_no_gist(self):
        self.write("docs/auth.md", "# Authentication\nChanged.\n")
        stale = [r for r in engine.search(self.store, "Authentication UserService")["results"] if r["path"] == "docs/auth.md" and r.get("section_id")]
        self.assertTrue(stale)
        self.assertTrue(all(r["gist"] is None for r in stale), stale)

    def test_text_output_under_each_hit_within_40_lines(self):
        self.store.db.commit()
        lines = self.cli("search", "audit", "--top", "5", fmt="text").splitlines()
        self.assertTrue(lines[2].startswith("   > "), lines)
        self.assertLessEqual(len(lines), 40)
        self.assertNotIn("   > ", self.cli("search", "audit", "--top", "5", "--max-chars", "400", fmt="text"))

    def test_nothing_is_stored(self):
        def state():
            return (self.store.rows("SELECT name, sql FROM sqlite_master ORDER BY name"), self.store.db.total_changes)
        before = state()
        engine.search(self.store, "Audit workflow")
        self.assertEqual(state(), before)
        self.assertEqual(SCHEMA, 2)
        self.assertNotIn("gist", json.dumps(before[0]))


if __name__ == "__main__":
    unittest.main()
