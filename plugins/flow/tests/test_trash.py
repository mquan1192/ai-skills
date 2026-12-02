#!/usr/bin/env python3
"""test_trash.py - tests of scripts/cardflow/trash.py: move to trash, list, restore, purge, and every refusal.

Usage: python -I -B tests/test_trash.py
The plugin folder is FLOW_PLUGIN_ROOT when set (tests/red_proof_trash.py runs these tests on mutated copies), else
the parent of tests/. Every test works in its own temporary project; test data is recognisable (trash-test-*,
TRASH-TEST DATA). Link tests create a junction (Windows, mklink /J) or a symbolic link; when neither can be made
the test is skipped and the reason is printed.
"""
import contextlib
import datetime
import errno
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("FLOW_PLUGIN_ROOT") or os.path.dirname(HERE)
SCRIPT = os.path.join(PLUGIN, "scripts", "cardflow", "trash.py")


def load_trash():
    spec = importlib.util.spec_from_file_location("flow_trash_under_test", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


trash = load_trash()
NOW = datetime.datetime(2026, 3, 10, 9, 30, 0)
DAY = "20260310"
DATA = "TRASH-TEST DATA - must never be printed"
TRASH = ".workflow/trash"


def make_dir_link(link, target):
    """A folder link: a junction on Windows, else a symbolic link. False when neither can be made."""
    if os.name == "nt":
        proc = subprocess.run(["cmd", "/c", "mklink", "/J", link, target], capture_output=True)
        if proc.returncode == 0 and os.path.isdir(link):
            return True
    try:
        os.symlink(target, link, target_is_directory=True)
        return True
    except (OSError, NotImplementedError):
        return False


def make_file_link(link, target):
    try:
        os.symlink(target, link)
        return True
    except (OSError, NotImplementedError):
        return False


class TrashCase(unittest.TestCase):
    CONFIG = {
        "schema": 2, "mode": "solo",
        "paths": {"trash": TRASH, "scripts": ".workflow/scripts"},
        "protected_paths": ["AGENTS.md", "docs/process/", "keep-*.lock"],
        "trash": {"keep_days": 7},
    }

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="trash-test-")
        self.root = os.path.join(self.tmp, "project")
        self.outside = os.path.join(self.tmp, "outside")
        os.makedirs(self.root)
        os.makedirs(self.outside)
        self.write_config(self.CONFIG)
        for rel in ("notes/trash-test-a.txt", "build/cache/trash-test-b.bin", "build/trash-test-c.txt", "AGENTS.md",
                    "docs/process/trash-test-rules.md", "docs/trash-test-d.md", ".git/trash-test-head",
                    "vendor/lib/.git/trash-test-head", ".workflow/install-record.json", ".workflow/scripts/flow.py",
                    ".workflow/backup/trash-test-old.json", "keep-trash-test.lock"):
            self.make(rel)
        with open(os.path.join(self.outside, "trash-test-outside.txt"), "w", encoding="utf-8") as handle:
            handle.write(DATA)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    # helpers -----------------------------------------------------------------------------------------------
    def p(self, rel):
        return os.path.join(self.root, *rel.split("/"))

    def make(self, rel, text=DATA):
        path = self.p(rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)

    def text(self, rel):
        with open(self.p(rel), encoding="utf-8") as handle:
            return handle.read()

    def write_config(self, data, raw=None):
        path = self.p(".workflow/workflow.config.json")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(raw if raw is not None else json.dumps(data))

    def run_cmd(self, *argv, **kw):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            code = trash.main(list(argv), self.root, now=kw.get("now", NOW), cwd=kw.get("cwd", self.root))
        text = out.getvalue()
        self.assertNotIn(DATA, text, "file contents printed")
        return code, text

    def move(self, *paths, **kw):
        return self.run_cmd("move", *paths, "--reason", kw.get("reason", "trash test"), **kw)

    def log_text(self):
        path = self.p(TRASH + "/TRASH-LOG.md")
        if not os.path.exists(path):
            return ""
        with open(path, encoding="utf-8") as handle:
            return handle.read()

    def item_id(self, output):
        for line in output.splitlines():
            if line.startswith("Moved"):
                return line.rsplit(" id ", 1)[1].strip()
        self.fail("no Moved line in:\n" + output)

    def assert_refused(self, arg, reason, *extra):
        code, out = self.move(arg, *extra)
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: %s: %s" % (arg, reason), out)
        self.assertNotIn("Moved", out)
        return out


class MoveTests(TrashCase):
    def test_move_file_keeps_relative_path_and_logs(self):
        code, out = self.move("notes/trash-test-a.txt", "--by", "tester")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertEqual(self.text(TRASH + "/" + DAY + "/notes/trash-test-a.txt"), DATA)
        item_id = self.item_id(out)
        self.assertRegex(item_id, r"^20260310-093000-01$")
        log = self.log_text()
        line = [l for l in log.splitlines() if item_id in l][0]
        for part in ("| Move |", "notes/trash-test-a.txt", DAY + "/notes/trash-test-a.txt", "| %d |" % len(DATA),
                     "trash test", "tester", "2026-03-10 09:30:00"):
            self.assertIn(part, line)

    def test_move_folder_and_several_items(self):
        code, out = self.move("build/cache", "notes/trash-test-a.txt")
        self.assertEqual(code, 0, out)
        self.assertEqual(out.count("Moved"), 2)
        self.assertTrue(os.path.isfile(self.p(TRASH + "/" + DAY + "/build/cache/trash-test-b.bin")))
        self.assertFalse(os.path.exists(self.p("build/cache")))
        self.assertTrue(os.path.exists(self.p("build/trash-test-c.txt")))

    def test_relative_path_starts_at_cwd(self):
        code, out = self.move("trash-test-a.txt", cwd=self.p("notes"))
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.p(TRASH + "/" + DAY + "/notes/trash-test-a.txt")))

    def test_absolute_path_inside_root(self):
        code, out = self.move(self.p("notes/trash-test-a.txt"))
        self.assertEqual(code, 0, out)

    def test_name_clash_gets_suffix(self):
        self.move("notes/trash-test-a.txt")
        self.make("notes/trash-test-a.txt", "second")
        code, out = self.move("notes/trash-test-a.txt")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.text(TRASH + "/" + DAY + "/notes/trash-test-a (2).txt"), "second")
        self.assertEqual(self.text(TRASH + "/" + DAY + "/notes/trash-test-a.txt"), DATA)

    def test_dry_run_changes_nothing(self):
        code, out = self.move("notes/trash-test-a.txt", "--dry-run")
        self.assertEqual(code, 0, out)
        self.assertIn("Would move  notes/trash-test-a.txt -> %s/%s/notes/trash-test-a.txt" % (TRASH, DAY), out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertFalse(os.path.exists(self.p(TRASH)))

    def test_reason_and_by_cannot_break_the_log_line(self):
        code, out = self.run_cmd("move", "notes/trash-test-a.txt", "--reason", "a | b\nc", "--by", "x|y")
        self.assertEqual(code, 0, out)
        lines = [l for l in self.log_text().splitlines() if "| Move |" in l]
        self.assertEqual(len(lines), 1)
        self.assertIn("a / b c", lines[0])
        self.assertEqual(len(lines[0].strip().strip("|").split("|")), 8)

    def test_reason_required(self):
        code, _out = self.run_cmd("move", "notes/trash-test-a.txt")
        self.assertEqual(code, 2)
        code, _out = self.run_cmd("move", "notes/trash-test-a.txt", "--reason", "   ")
        self.assertEqual(code, 2)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))

    def test_script_entry_with_root(self):
        proc = subprocess.run([sys.executable, "-I", "-B", SCRIPT, "--root", self.root, "move",
                               "notes/trash-test-a.txt", "--reason", "script test"], cwd=self.root,
                              capture_output=True, timeout=120)
        text = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, text + proc.stderr.decode("utf-8", "replace"))
        self.assertIn("Moved", text)
        self.assertNotIn(DATA, text)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))


class RefusalTests(TrashCase):
    def test_outside_root_relative(self):
        self.assert_refused("../outside/trash-test-outside.txt", "outside the project root")
        self.assertTrue(os.path.exists(os.path.join(self.outside, "trash-test-outside.txt")))

    def test_outside_root_absolute(self):
        path = os.path.join(self.outside, "trash-test-outside.txt")
        self.assert_refused(path, "outside the project root")
        self.assertTrue(os.path.exists(path))

    def test_sibling_folder_with_same_prefix_is_outside(self):
        sibling = self.root + "-other"
        os.makedirs(sibling)
        path = os.path.join(sibling, "trash-test-sibling.txt")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(DATA)
        self.assert_refused(path, "outside the project root")
        self.assertTrue(os.path.exists(path))

    def test_project_root_itself(self):
        self.assert_refused(".", "the project root itself")
        self.assert_refused(self.root, "the project root itself")

    def test_git_folder_and_inside(self):
        self.assert_refused(".git", ".git (version control data)")
        self.assert_refused(".git/trash-test-head", ".git (version control data)")
        self.assert_refused("vendor/lib/.git", ".git (version control data)")
        self.assert_refused("vendor", "holds .git (version control data)")
        self.assertTrue(os.path.exists(self.p("vendor/lib/.git/trash-test-head")))

    def test_trash_folder_itself_inside_and_holder(self):
        self.move("notes/trash-test-a.txt")
        reason = "the trash folder or a folder that holds it"
        self.assert_refused(TRASH, reason)
        self.assert_refused(TRASH + "/" + DAY + "/notes/trash-test-a.txt", reason)
        self.assert_refused(TRASH + "/TRASH-LOG.md", reason)
        self.assert_refused(".workflow", reason)

    def test_flow_files(self):
        self.assert_refused(".workflow/workflow.config.json", "flow file: .workflow/workflow.config.json")
        self.assert_refused(".workflow/install-record.json", "flow file: .workflow/install-record.json")
        self.assert_refused(".workflow/scripts/flow.py", "flow file: .workflow/scripts/")
        self.assert_refused(".workflow/scripts", "flow file: .workflow/scripts/")
        self.assert_refused(".workflow/backup", "flow file: .workflow/backup/")

    def test_configured_scripts_path(self):
        config = json.loads(json.dumps(self.CONFIG))
        config["paths"]["scripts"] = "tools/flow"
        self.write_config(config)
        self.make("tools/flow/trash-test-run.py")
        self.assert_refused("tools/flow/trash-test-run.py", "flow file: tools/flow/")

    def test_protected_paths(self):
        self.assert_refused("AGENTS.md", "protected path: AGENTS.md")
        self.assert_refused("docs/process/trash-test-rules.md", "protected path: docs/process/")
        self.assert_refused("docs/process", "protected path: docs/process/")
        self.assert_refused("docs", "protected path: docs/process/")
        self.assert_refused("keep-trash-test.lock", "protected path: keep-*.lock")
        self.assertTrue(os.path.exists(self.p("docs/trash-test-d.md")))

    def test_protected_match_ignores_case(self):
        config = json.loads(json.dumps(self.CONFIG))
        config["protected_paths"] = ["Trash-Test-Notes.MD"]
        self.write_config(config)
        self.make("trash-test-notes.md")
        self.assert_refused("trash-test-notes.md", "protected path: Trash-Test-Notes.MD")

    def test_not_found_and_wildcards(self):
        self.assert_refused("notes/trash-test-missing.txt", "not found")
        self.assert_refused("notes/*.txt", "wildcards are not accepted")

    def test_all_or_nothing(self):
        code, out = self.move("notes/trash-test-a.txt", "AGENTS.md", "build/trash-test-c.txt")
        self.assertEqual(code, 1, out)
        self.assertEqual(out.count("REFUSED:"), 1)
        self.assertIn("REFUSED: AGENTS.md: protected path: AGENTS.md", out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertTrue(os.path.exists(self.p("build/trash-test-c.txt")))
        self.assertFalse(os.path.exists(self.p(TRASH)))

    def test_overlapping_arguments(self):
        code, out = self.move("notes", "notes/trash-test-a.txt")
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: notes/trash-test-a.txt: overlaps another path of this call: notes", out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))

    def test_link_item_is_refused(self):
        link = self.p("notes/trash-test-link")
        if not make_dir_link(link, self.outside):
            self.skipTest("cannot create a junction or symbolic link here")
        self.assert_refused("notes/trash-test-link", "link (symlink / junction): notes/trash-test-link")
        self.assertTrue(os.path.isdir(link))
        self.assertTrue(os.path.exists(os.path.join(self.outside, "trash-test-outside.txt")))

    def test_path_through_link_is_refused(self):
        if not make_dir_link(self.p("notes/trash-test-link"), self.outside):
            self.skipTest("cannot create a junction or symbolic link here")
        self.assert_refused("notes/trash-test-link/trash-test-outside.txt",
                            "link (symlink / junction): notes/trash-test-link")
        self.assertTrue(os.path.exists(os.path.join(self.outside, "trash-test-outside.txt")))

    def test_folder_holding_link_is_refused(self):
        if not make_dir_link(self.p("notes/trash-test-link"), self.outside):
            self.skipTest("cannot create a junction or symbolic link here")
        self.assert_refused("notes", "holds a link (symlink / junction): notes/trash-test-link")
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertTrue(os.path.exists(os.path.join(self.outside, "trash-test-outside.txt")))

    def test_file_symlink_is_refused(self):
        link = self.p("notes/trash-test-file-link.txt")
        if not make_file_link(link, os.path.join(self.outside, "trash-test-outside.txt")):
            self.skipTest("cannot create a file symbolic link here (needs developer mode or admin on Windows)")
        self.assert_refused("notes/trash-test-file-link.txt", "link (symlink / junction): notes/trash-test-file-link.txt")
        self.assertTrue(os.path.lexists(link))


class ConfigTests(TrashCase):
    def assert_error(self, expected):
        code, out = self.move("notes/trash-test-a.txt")
        self.assertEqual(code, 1, out)
        self.assertIn("ERROR: ", out)
        self.assertIn(expected, out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))

    def test_missing_config(self):
        os.remove(self.p(".workflow/workflow.config.json"))
        self.assert_error("no .workflow/workflow.config.json")

    def test_broken_config(self):
        self.write_config(None, raw="{ not json")
        self.assert_error("cannot read workflow.config.json")

    def test_trash_outside_project(self):
        config = json.loads(json.dumps(self.CONFIG))
        config["paths"]["trash"] = "../trash-test-elsewhere"
        self.write_config(config)
        self.assert_error("paths.trash is not a path below the project root")

    def test_schema_1_file_keeps_old_default_folders(self):
        self.write_config({"schema": 1, "protected_paths": []})
        self.make("scripts/process/trash-test-old.ps1")
        code, out = self.move("notes/trash-test-a.txt")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.p("_trash/" + DAY + "/notes/trash-test-a.txt")))
        self.assert_refused("scripts/process/trash-test-old.ps1", "flow file: scripts/process/")
        self.assert_refused("_trash", "the trash folder or a folder that holds it")

    def test_protected_paths_not_a_list(self):
        config = json.loads(json.dumps(self.CONFIG))
        config["protected_paths"] = "AGENTS.md"
        self.write_config(config)
        self.assert_error("protected_paths is not a list")


class CopyFallbackTests(TrashCase):
    def cross_device(self, src, dst):
        raise OSError(errno.EXDEV, "cross-device link (test)")

    def test_copy_verify_remove_for_file_and_folder(self):
        with mock.patch.object(trash, "rename", side_effect=self.cross_device):
            code, out = self.move("notes/trash-test-a.txt", "build/cache")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertFalse(os.path.exists(self.p("build/cache")))
        self.assertEqual(self.text(TRASH + "/" + DAY + "/notes/trash-test-a.txt"), DATA)
        self.assertEqual(self.text(TRASH + "/" + DAY + "/build/cache/trash-test-b.bin"), DATA)
        self.assertEqual(self.log_text().count("| Move |"), 2)

    def test_failed_copy_check_moves_nothing(self):
        with mock.patch.object(trash, "rename", side_effect=self.cross_device), \
                mock.patch.object(trash, "same_file", return_value=False):
            code, out = self.move("build/cache")
        self.assertEqual(code, 1, out)
        self.assertIn("FAILED: build/cache: nothing moved", out)
        self.assertEqual(self.text("build/cache/trash-test-b.bin"), DATA)
        self.assertFalse(os.path.exists(self.p(TRASH + "/" + DAY + "/build/cache")))
        self.assertNotIn("| Move |", self.log_text())

    def test_other_rename_error_moves_nothing(self):
        with mock.patch.object(trash, "rename", side_effect=PermissionError(errno.EACCES, "in use (test)")):
            code, out = self.move("notes/trash-test-a.txt")
        self.assertEqual(code, 1, out)
        self.assertIn("FAILED: notes/trash-test-a.txt: nothing moved", out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertNotIn("| Move |", self.log_text())


class ListTests(TrashCase):
    def test_list_shows_id_path_age_and_until(self):
        _c, out = self.move("notes/trash-test-a.txt", now=NOW - datetime.timedelta(days=2))
        item_id = self.item_id(out)
        code, out = self.run_cmd("list")
        self.assertEqual(code, 0, out)
        line = [l for l in out.splitlines() if l.startswith(item_id)][0]
        for part in ("2026-03-08", "2d", "2026-03-15", "restorable", "notes/trash-test-a.txt"):
            self.assertIn(part, line)
        self.assertIn("1 item(s) in the trash; keep window 7 day(s).", out)

    def test_list_days_filter_and_expired(self):
        self.move("notes/trash-test-a.txt", now=NOW - datetime.timedelta(days=9))
        self.move("build/trash-test-c.txt", now=NOW - datetime.timedelta(days=1))
        _c, out = self.run_cmd("list", "--days", "3")
        self.assertIn("build/trash-test-c.txt", out)
        self.assertNotIn("notes/trash-test-a.txt", out)
        _c, out = self.run_cmd("list")
        line = [l for l in out.splitlines() if "notes/trash-test-a.txt" in l][0]
        self.assertIn("expired", line)

    def test_list_empty_and_restored_items_hidden(self):
        _c, out = self.run_cmd("list")
        self.assertIn("Trash is empty.", out)
        _c, out = self.move("notes/trash-test-a.txt")
        self.run_cmd("restore", self.item_id(out))
        _c, out = self.run_cmd("list")
        self.assertIn("Trash is empty.", out)


class RestoreTests(TrashCase):
    def test_restore_by_id(self):
        _c, out = self.move("build/cache")
        item_id = self.item_id(out)
        code, out = self.run_cmd("restore", item_id)
        self.assertEqual(code, 0, out)
        self.assertIn("Restored", out)
        self.assertEqual(self.text("build/cache/trash-test-b.bin"), DATA)
        self.assertFalse(os.path.exists(self.p(TRASH + "/" + DAY + "/build")))
        self.assertIn("| Restore | %s |" % item_id, self.log_text())

    def test_restore_by_original_path_and_by_trash_path(self):
        self.move("notes/trash-test-a.txt", "build/trash-test-c.txt")
        code, out = self.run_cmd("restore", "notes/trash-test-a.txt",
                                 TRASH + "/" + DAY + "/build/trash-test-c.txt")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.exists(self.p("notes/trash-test-a.txt")))
        self.assertTrue(os.path.exists(self.p("build/trash-test-c.txt")))

    def test_restore_ambiguous_path_needs_id(self):
        self.move("notes/trash-test-a.txt")
        self.make("notes/trash-test-a.txt", "second")
        _c, out = self.move("notes/trash-test-a.txt")
        second = self.item_id(out)
        code, out = self.run_cmd("restore", "notes/trash-test-a.txt")
        self.assertEqual(code, 1, out)
        self.assertIn("2 items match; use one of the ids", out)
        code, out = self.run_cmd("restore", second)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.text("notes/trash-test-a.txt"), "second")

    def test_restore_never_overwrites(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        self.make("notes/trash-test-a.txt", "new version")
        code, out = self.run_cmd("restore", item_id)
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: %s: the original path exists again (no overwrite)" % item_id, out)
        self.assertEqual(self.text("notes/trash-test-a.txt"), "new version")
        self.assertTrue(os.path.exists(self.p(TRASH + "/" + DAY + "/notes/trash-test-a.txt")))

    def test_restore_keep_window(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        code, out = self.run_cmd("restore", item_id, now=NOW + datetime.timedelta(days=8))
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: %s: older than the keep window (7 days)" % item_id, out)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))
        code, out = self.run_cmd("restore", item_id, now=NOW + datetime.timedelta(days=7))
        self.assertEqual(code, 0, out)

    def test_restore_dry_run(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        code, out = self.run_cmd("restore", item_id, "--dry-run")
        self.assertEqual(code, 0, out)
        self.assertIn("Would restore", out)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))

    def test_restore_all_or_nothing_and_unknown_id(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        code, out = self.run_cmd("restore", item_id, "20990101-000000-01")
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: 20990101-000000-01: no item with this id in the trash", out)
        self.assertFalse(os.path.exists(self.p("notes/trash-test-a.txt")))

    def edit_log(self, old, new):
        path = self.p(TRASH + "/TRASH-LOG.md")
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text.replace(old, new))

    def test_restore_checks_edited_log_entries(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        self.edit_log("| notes/trash-test-a.txt |", "| ../outside/trash-test-a.txt |")
        code, out = self.run_cmd("restore", item_id)
        self.assertEqual(code, 1, out)
        self.assertIn("is not a path below the project root", out)
        self.edit_log("| ../outside/trash-test-a.txt |", "| build/trash-test-a.txt |")
        code, out = self.run_cmd("restore", item_id)
        self.assertIn("the log entry does not match its trash path", out)

    def test_restore_refuses_protected_destination_from_log(self):
        _c, out = self.move("notes/trash-test-a.txt")
        item_id = self.item_id(out)
        os.remove(self.p("AGENTS.md"))
        os.rename(self.p(TRASH + "/" + DAY + "/notes/trash-test-a.txt"), self.p(TRASH + "/" + DAY + "/AGENTS.md"))
        self.edit_log("| notes/trash-test-a.txt | %s/notes/trash-test-a.txt |" % DAY, "| AGENTS.md | %s/AGENTS.md |" % DAY)
        code, out = self.run_cmd("restore", item_id)
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: %s: protected path: AGENTS.md" % item_id, out)
        self.assertFalse(os.path.exists(self.p("AGENTS.md")))

    def test_restore_refuses_link_in_trash_item(self):
        _c, out = self.move("build/cache")
        item_id = self.item_id(out)
        if not make_dir_link(self.p(TRASH + "/" + DAY + "/build/cache/trash-test-link"), self.outside):
            self.skipTest("cannot create a junction or symbolic link here")
        code, out = self.run_cmd("restore", item_id)
        self.assertEqual(code, 1, out)
        self.assertIn("holds a link (symlink / junction)", out)
        self.assertFalse(os.path.exists(self.p("build/cache")))


class PurgeTests(TrashCase):
    def setUp(self):
        super(PurgeTests, self).setUp()
        self.move("notes/trash-test-a.txt", now=NOW - datetime.timedelta(days=10))   # 20260228
        self.move("build/trash-test-c.txt", now=NOW - datetime.timedelta(days=3))    # 20260307
        self.old = self.p(TRASH + "/20260228")
        self.new = self.p(TRASH + "/20260307")

    def test_purge_default_keep_days(self):
        code, out = self.run_cmd("purge")
        self.assertEqual(code, 0, out)
        self.assertIn("Purged", out)
        self.assertFalse(os.path.exists(self.old))
        self.assertTrue(os.path.exists(self.new))
        self.assertTrue(os.path.exists(self.p(TRASH + "/TRASH-LOG.md")))
        self.assertIn("| Purge | - | - | 20260228 |", self.log_text())
        _c, out = self.run_cmd("list")
        self.assertNotIn("notes/trash-test-a.txt", out)
        self.assertIn("build/trash-test-c.txt", out)

    def test_purge_days_option(self):
        code, out = self.run_cmd("purge", "--days", "12")
        self.assertEqual(code, 0, out)
        self.assertIn("Nothing to purge", out)
        self.assertTrue(os.path.exists(self.old))
        code, out = self.run_cmd("purge", "--days", "2")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.old))
        self.assertFalse(os.path.exists(self.new))

    def test_purge_keep_days_from_config(self):
        config = json.loads(json.dumps(self.CONFIG))
        config["trash"]["keep_days"] = 2
        self.write_config(config)
        self.run_cmd("purge")
        self.assertFalse(os.path.exists(self.new))

    def test_purge_dry_run_deletes_nothing(self):
        code, out = self.run_cmd("purge", "--days", "2", "--dry-run")
        self.assertEqual(code, 0, out)
        self.assertEqual(out.count("Would purge"), 2)
        self.assertTrue(os.path.exists(self.old))
        self.assertTrue(os.path.exists(self.new))
        self.assertNotIn("| Purge |", self.log_text())

    def test_purge_skips_other_folders_and_bad_days(self):
        os.makedirs(self.p(TRASH + "/trash-test-keep"))
        os.makedirs(self.p(TRASH + "/20261399"))
        code, out = self.run_cmd("purge", "--days", "1")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.exists(self.p(TRASH + "/trash-test-keep")))
        self.assertTrue(os.path.exists(self.p(TRASH + "/20261399")))

    def test_purge_refuses_folder_holding_link(self):
        if not make_dir_link(os.path.join(self.old, "trash-test-link"), self.outside):
            self.skipTest("cannot create a junction or symbolic link here")
        code, out = self.run_cmd("purge")
        self.assertEqual(code, 1, out)
        self.assertIn("REFUSED: 20260228: holds a link", out)
        self.assertTrue(os.path.exists(os.path.join(self.outside, "trash-test-outside.txt")))
        self.assertTrue(os.path.exists(self.old))

    def test_purge_days_must_be_positive(self):
        code, _out = self.run_cmd("purge", "--days", "0")
        self.assertEqual(code, 2)
        self.assertTrue(os.path.exists(self.new))


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    for test, reason in result.skipped:
        print("[SKIP] %s: %s" % (test.id(), reason))
    print("ran %d test(s), %d skipped" % (result.testsRun, len(result.skipped)))
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
