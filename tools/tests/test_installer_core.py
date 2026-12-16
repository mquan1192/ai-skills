"""Tests of shared/aiskills/installer_core.py: dry run, no overwrite of user edits, settings merge, blocks,
backup, rollback, uninstall, fault injection, re-check of the disk at apply, CRLF line endings, messages."""
import datetime
import json
import os
import re
import shutil
import unittest

import helpers
from aiskills import i18n
from aiskills import installer_core as core

HOOK_GROUP = {"matcher": "startup|clear|compact",
              "hooks": [{"type": "command", "command": "bash \"$CLAUDE_PROJECT_DIR/.pk/run-hook.sh\" pk_hook.py"}]}


class Base(unittest.TestCase):
    def setUp(self):
        self.src = helpers.temp_dir(self)
        self.target = helpers.temp_dir(self)
        self.clock = datetime.datetime(2026, 1, 2, 3, 4, 5)
        self.set_sources("engine v1\n", "rules v1\n")

    def set_sources(self, engine, rules):
        helpers.write(os.path.join(self.src, "engine.py"), engine)
        helpers.write(os.path.join(self.src, "rules.md"), rules)

    def package(self, hooks=True, allow=("Bash(python .pk/engine.py:*)",), block="pk block v1", files=None):
        if files is None:
            files = [(os.path.join(self.src, "engine.py"), ".pk/engine.py"),
                     (os.path.join(self.src, "rules.md"), ".claude/rules/pk.md")]
        return core.Package("pk", "4.0.0", ".pk", files=files,
                            hooks={"SessionStart": [HOOK_GROUP]} if hooks else None,
                            allow=list(allow), owned_scripts=["pk_hook.py", "old_hook.py"],
                            blocks=[("CLAUDE.md", block)] if block else [])

    def install(self, pkg=None, adopt=False):
        self.clock += datetime.timedelta(seconds=1)
        plan = core.plan_install(self.target, pkg or self.package(), adopt=adopt)
        stamp = core.apply(plan, now=self.clock) if plan.changes() else None
        return plan, stamp

    def path(self, rel):
        return os.path.join(self.target, *rel.split("/"))

    def text(self, rel):
        return helpers.read(self.path(rel))

    def settings(self):
        return json.loads(self.text(".claude/settings.json"))

    def snapshot(self):
        out = {}
        for base, _dirs, files in os.walk(self.target):
            for name in files:
                full = os.path.join(base, name)
                rel = os.path.relpath(full, self.target).replace(os.sep, "/")
                if rel.startswith(".pk/"):
                    continue  # state folder (record, backups) is not user content
                out[rel] = core.sha256_file(full)
        return out


class FreshInstall(Base):
    def test_dry_run_writes_nothing(self):
        plan = core.plan_install(self.target, self.package())
        self.assertGreater(plan.changes(), 0)
        self.assertEqual(os.listdir(self.target), [])

    def test_install_then_nothing_to_do(self):
        _plan, stamp = self.install()
        self.assertIsNotNone(stamp)
        self.assertEqual(self.text(".pk/engine.py"), "engine v1\n")
        self.assertIn("<!-- BEGIN qkit:pk -->", self.text("CLAUDE.md"))
        self.assertIn("Bash(python .pk/engine.py:*)", self.settings()["permissions"]["allow"])
        again = core.plan_install(self.target, self.package())
        self.assertEqual(again.changes(), 0)
        self.assertEqual(again.blocked, [])

    def test_new_version_with_same_files_updates_the_record(self):
        """A release that changes no installed file still writes the record: it names the installed version."""
        self.install()
        pkg = core.Package("pk", "4.1.0", ".pk", files=self.package().files,
                           hooks={"SessionStart": [HOOK_GROUP]}, allow=["Bash(python .pk/engine.py:*)"],
                           owned_scripts=["pk_hook.py", "old_hook.py"], blocks=[("CLAUDE.md", "pk block v1")])
        before = self.snapshot()
        plan = core.plan_install(self.target, pkg)
        self.assertEqual(plan.changes(), 1)
        self.assertIn((core.UPDATE, "what.record_version", {"path": ".pk/" + core.RECORD, "old": "4.0.0",
                                                            "new": "4.1.0"}), plan.lines())
        core.apply(plan, now=self.clock + datetime.timedelta(seconds=5))
        self.assertEqual(json.loads(self.text(".pk/" + core.RECORD))["version"], "4.1.0")
        self.assertEqual(self.snapshot(), before, "only the record changes")
        self.assertEqual(core.plan_install(self.target, pkg).changes(), 0, "second run: nothing to do")
        self.assertIsNone(core.plan_uninstall(self.target, pkg).version_change())

    def test_update_replaces_unchanged_files(self):
        self.install()
        self.set_sources("engine v2\n", "rules v2\n")
        plan, _ = self.install()
        ops = dict((f["dest"], f["op"]) for f in plan.files)
        self.assertEqual(ops[".pk/engine.py"], core.UPDATE)
        self.assertEqual(self.text(".pk/engine.py"), "engine v2\n")


class NeverOverwriteUserEdits(Base):
    """Red proof target: break the three-way check in a copy of installer_core.py; this class must fail."""

    def test_user_edited_file_is_kept(self):
        self.install()
        helpers.write(self.path(".pk/engine.py"), "engine v1 + my change\n")
        self.set_sources("engine v2\n", "rules v2\n")
        plan, _ = self.install()
        ops = dict((f["dest"], f["op"]) for f in plan.files)
        self.assertEqual(ops[".pk/engine.py"], core.KEEP_USER)
        self.assertEqual(self.text(".pk/engine.py"), "engine v1 + my change\n")
        self.assertEqual(self.text(".claude/rules/pk.md"), "rules v2\n")
        self.assertEqual(self.text(".pk/pending/.pk/engine.py"), "engine v2\n")
        # the record keeps the old hash, so the next run still sees a user edit
        self.assertEqual(core.plan_install(self.target, self.package()).files[0]["op"], core.KEEP_USER)

    def test_foreign_file_blocks_install(self):
        helpers.write(self.path(".pk/engine.py"), "someone else's file\n")
        plan = core.plan_install(self.target, self.package())
        self.assertTrue(plan.blocked)
        self.assertRaises(core.InstallError, core.apply, plan)
        self.assertEqual(self.text(".pk/engine.py"), "someone else's file\n")

    def test_adopt_backs_up_then_replaces(self):
        helpers.write(self.path(".pk/engine.py"), "someone else's file\n")
        _plan, stamp = self.install(adopt=True)
        self.assertEqual(self.text(".pk/engine.py"), "engine v1\n")
        core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.text(".pk/engine.py"), "someone else's file\n")

    def test_user_edited_block_is_kept(self):
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        self.install()
        helpers.replace_in(self.path("CLAUDE.md"), "pk block v1", "pk block v1, my words")
        plan, _ = self.install(self.package(block="pk block v2"))
        self.assertEqual([b["op"] for b in plan.blocks], [core.KEEP_USER])
        self.assertIn("my words", self.text("CLAUDE.md"))
        self.assertIn("# notes", self.text("CLAUDE.md"))

    def test_removed_file_kept_when_user_edited(self):
        self.install()
        helpers.write(self.path(".claude/rules/pk.md"), "my rules\n")
        pkg = self.package(files=[(os.path.join(self.src, "engine.py"), ".pk/engine.py")])
        plan, _ = self.install(pkg)
        ops = dict((f["dest"], f["op"]) for f in plan.files)
        self.assertEqual(ops[".claude/rules/pk.md"], core.KEEP_ORPHAN)
        self.assertEqual(self.text(".claude/rules/pk.md"), "my rules\n")


class Settings(Base):
    def user_settings(self):
        return {"permissions": {"allow": ["Bash(npm test)"], "deny": ["Read(.env)"]},
                "hooks": {"SessionStart": [{"matcher": "startup",
                                            "hooks": [{"type": "command", "command": "echo mine"}]}]},
                "model": "sonnet"}

    def test_merge_keeps_user_entries(self):
        helpers.write(self.path(".claude/settings.json"), json.dumps(self.user_settings()))
        self.install()
        data = self.settings()
        self.assertEqual(data["model"], "sonnet")
        self.assertEqual(data["permissions"]["deny"], ["Read(.env)"])
        self.assertIn("Bash(npm test)", data["permissions"]["allow"])
        commands = [h["command"] for g in data["hooks"]["SessionStart"] for h in g["hooks"]]
        self.assertIn("echo mine", commands)
        self.assertEqual(sum("pk_hook.py" in c for c in commands), 1)

    def test_old_script_name_entry_is_adopted_only_with_adopt(self):
        legacy = self.user_settings()
        legacy["hooks"]["SessionStart"].append(
            {"matcher": "startup", "hooks": [{"type": "command", "command": "python .pk/old_hook.py"}]})
        helpers.write(self.path(".claude/settings.json"), json.dumps(legacy))
        self.install(adopt=True)
        commands = [h["command"] for g in self.settings()["hooks"]["SessionStart"] for h in g["hooks"]]
        self.assertFalse(any("old_hook.py" in c for c in commands))
        self.assertTrue(any("pk_hook.py" in c for c in commands))

    def test_user_edited_hook_entry_is_kept(self):
        self.install()
        data = self.settings()
        data["hooks"]["SessionStart"][0]["hooks"][0]["command"] += " --my-flag"
        helpers.write(self.path(".claude/settings.json"), json.dumps(data))
        plan, _ = self.install()
        self.assertIn(core.KEEP_USER, [op for op, _key in plan.settings["report"]])
        commands = [h["command"] for g in self.settings()["hooks"]["SessionStart"] for h in g["hooks"]]
        self.assertEqual([c for c in commands if "pk_hook.py" in c], [HOOK_GROUP["hooks"][0]["command"] + " --my-flag"])

    def test_uninstall_removes_only_own_lines(self):
        start = self.user_settings()
        start["permissions"]["allow"].append("Bash(python .pk/engine.py:*)")  # the user had it before
        helpers.write(self.path(".claude/settings.json"), json.dumps(start))
        self.install()
        core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(minutes=1))
        data = self.settings()
        self.assertIn("Bash(python .pk/engine.py:*)", data["permissions"]["allow"])
        commands = [h["command"] for g in data["hooks"]["SessionStart"] for h in g["hooks"]]
        self.assertEqual(commands, ["echo mine"])

    def test_invalid_settings_stops(self):
        helpers.write(self.path(".claude/settings.json"), "{not json")
        self.assertRaises(core.InstallError, core.plan_install, self.target, self.package())


class BackupRollback(Base):
    def test_rollback_restores_bytes(self):
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        before = self.snapshot()
        _plan, stamp = self.install()
        self.assertNotEqual(self.snapshot(), before)
        core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), before)

    def test_backup_manifest_lists_hashes(self):
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        _plan, stamp = self.install()
        manifest = json.loads(self.text(".pk/backup/%s/backup-manifest.json" % stamp))
        entry = [e for e in manifest["entries"] if e["path"] == "CLAUDE.md"][0]
        self.assertEqual(entry["before"], core.sha256_bytes(b"# notes\n"))
        self.assertEqual(entry["after"], core.sha256_file(self.path("CLAUDE.md")))

    def test_fault_during_apply_rolls_back(self):
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        self.install()
        before = self.snapshot()
        record_before = self.text(".pk/install-record.json")
        self.set_sources("engine v2\n", "rules v2\n")
        plan = core.plan_install(self.target, self.package(block="pk block v2"))

        def fault(n):
            if n == 2:
                raise OSError("disk full (simulated)")

        self.assertRaises(core.InstallError, core.apply, plan, self.clock + datetime.timedelta(minutes=5), fault)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(self.text(".pk/install-record.json"), record_before)

    def test_uninstall_then_rollback(self):
        self.install()
        installed = self.snapshot()
        stamp = core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(hours=1))
        self.assertFalse(os.path.exists(self.path(".pk/engine.py")))
        core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), installed)

    def test_uninstall_gives_claude_md_back_without_a_spare_blank_line(self):
        """the install puts one blank line before the block; the uninstall takes it out."""
        for name, before, middle in (("one newline", "# notes\n\nline kept\n", None),
                                     ("blank line at the end", "# notes\n\nline kept\n\n", None),
                                     ("no final newline", "# notes\nline kept", None),
                                     ("text after the block", "# notes\n", "\ntail kept\n")):
            with self.subTest(name):
                helpers.write(self.path("CLAUDE.md"), before)
                self.install()
                if middle:
                    helpers.write(self.path("CLAUDE.md"), self.text("CLAUDE.md") + middle)
                self.clock += datetime.timedelta(seconds=1)
                core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock)
                expect = before if before.endswith("\n") else before + "\n"
                self.assertEqual(self.text("CLAUDE.md"), expect + (middle or ""))
                shutil.rmtree(self.target)
                os.makedirs(self.target)

    # ---- files the user changed after the install: restored byte for byte, the changed version is kept first

    def kept(self, stamp, rel, number=""):
        return self.path(".pk/backup/%s/changed-after%s/%s" % (stamp, number, rel))

    def existing(self):
        """CLAUDE.md and settings.json as the user had them, then an install. Returns (stamp, files before)."""
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        helpers.write(self.path(".claude/settings.json"), '{"model": "a"}\n')
        before = self.snapshot()
        return self.install()[1], before

    def test_rollback_keeps_a_copy_of_files_changed_after_the_install(self):
        for rel, edit in (("CLAUDE.md", "\nmy rule after the install\n"), (".claude/settings.json", "\n\n")):
            with self.subTest(rel):
                stamp, before = self.existing()
                changed = self.text(rel) + edit
                helpers.write(self.path(rel), changed)
                done = core.rollback(self.target, self.package(), stamp)
                self.assertEqual(self.snapshot(), before)
                self.assertEqual(helpers.read(self.kept(stamp, rel)), changed)
                where = ".pk/backup/%s/changed-after/%s" % (stamp, rel)
                self.assertEqual([path for op, path in done if op == "saved"], ["%s -> %s" % (rel, where)])
                for code, words in (("vi", "đã giữ bản bạn sửa sau khi cài"), ("en", "kept a copy of your later changes")):
                    lines = core.describe_rollback(done, i18n.Strings(core.strings_folder(), code))
                    self.assertIn("  %s: %s -> %s" % (words, rel, where), lines)
                shutil.rmtree(self.target)
                os.makedirs(self.target)

    def test_rollback_without_later_changes_keeps_no_copy(self):
        stamp, before = self.existing()
        done = core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), before)
        self.assertFalse(os.path.exists(self.path(".pk/backup/%s/changed-after" % stamp)))
        self.assertNotIn("saved", [op for op, _path in done])

    def test_second_rollback_never_replaces_a_kept_copy(self):
        stamp, before = self.existing()
        helpers.write(self.path("CLAUDE.md"), "first edit\n")
        core.rollback(self.target, self.package(), stamp)
        self.assertNotIn("saved", [op for op, _path in core.rollback(self.target, self.package(), stamp)])
        self.assertEqual(helpers.read(self.kept(stamp, "CLAUDE.md")), "first edit\n")
        for edit, number in (("second edit\n", "-2"), ("first edit\n", ""), ("third edit\n", "-3")):
            helpers.write(self.path("CLAUDE.md"), edit)
            core.rollback(self.target, self.package(), stamp)
            self.assertEqual(helpers.read(self.kept(stamp, "CLAUDE.md", number)), edit)
        self.assertEqual(helpers.read(self.kept(stamp, "CLAUDE.md")), "first edit\n")
        self.assertEqual(helpers.read(self.kept(stamp, "CLAUDE.md", "-2")), "second edit\n")
        self.assertEqual(self.snapshot(), before)

    def test_copy_that_fails_stops_the_rollback_before_any_write(self):
        stamp, _before = self.existing()
        helpers.write(self.path("CLAUDE.md"), "my edit\n")
        helpers.write(self.path(".pk/backup/%s/changed-after" % stamp), "a file where the folder must be\n")
        installed = self.snapshot()
        record = self.text(".pk/install-record.json")
        with self.assertRaises(core.InstallError) as caught:
            core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), installed)
        self.assertEqual(self.text(".pk/install-record.json"), record)
        self.assertIn("CLAUDE.md", caught.exception.message(i18n.Strings(core.strings_folder(), "vi")))

    def test_copy_that_differs_stops_the_rollback_before_any_write(self):
        stamp, _before = self.existing()
        helpers.write(self.path("CLAUDE.md"), "my edit\n")
        installed = self.snapshot()
        real = core.write_bytes
        self.addCleanup(setattr, core, "write_bytes", real)
        core.write_bytes = lambda path, data: real(path, data[:-1] if "changed-after" in path else data)
        self.assertRaises(core.InstallError, core.rollback, self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), installed)

    def test_rollback_when_the_user_deleted_or_made_the_file(self):
        stamp, before = self.existing()
        os.remove(self.path("CLAUDE.md"))                       # had one before: comes back, nothing to keep
        os.remove(self.path(".pk/engine.py"))                   # the install made it: stays away
        helpers.write(self.path(".claude/rules/pk.md"), "my rule\n")    # the install made it, the user changed it
        done = core.rollback(self.target, self.package(), stamp)
        self.assertNotIn("saved", [op for op, _path in done])
        self.assertIn(("kept", ".claude/rules/pk.md"), done)
        self.assertEqual(self.text(".claude/rules/pk.md"), "my rule\n")
        self.assertFalse(os.path.exists(self.path(".pk/engine.py")))
        self.assertEqual(self.text("CLAUDE.md"), "# notes\n")

    def test_rollback_of_an_uninstall_keeps_a_file_made_again_by_the_user(self):
        self.install()
        installed = self.snapshot()
        stamp = core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(hours=1))
        helpers.write(self.path(".claude/rules/pk.md"), "made again\n")
        core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.snapshot(), installed)
        self.assertEqual(helpers.read(self.kept(stamp, ".claude/rules/pk.md")), "made again\n")

    def test_bad_stamp_refused(self):
        self.assertRaises(core.InstallError, core.rollback, self.target, self.package(), "../../x")


class DiskChangedAfterDryRun(Base):
    """apply re-checks the disk against the dry run. Red proof target: remove the call to _check_unchanged in a
    copy of installer_core.py; these tests must fail."""

    def assert_stopped(self, plan, rel):
        everything = self.snapshot_all()
        with self.assertRaises(core.InstallError) as caught:
            core.apply(plan, now=self.clock + datetime.timedelta(minutes=5))
        self.assertEqual(caught.exception.key, "error.changed_since_dry_run")
        self.assertEqual(caught.exception.fields["path"], rel)
        self.assertEqual(self.snapshot_all(), everything)  # nothing written, no backup folder either

    def snapshot_all(self):
        out = {}
        for base, dirs, files in os.walk(self.target):
            for name in dirs + files:
                full = os.path.join(base, name)
                out[os.path.relpath(full, self.target)] = core.sha256_file(full) if os.path.isfile(full) else "dir"
        return out

    def test_file_changed_after_dry_run(self):
        self.install()
        self.set_sources("engine v2\n", "rules v2\n")
        plan = core.plan_install(self.target, self.package())
        helpers.write(self.path(".pk/engine.py"), "engine v1 + edited after the dry run\n")
        self.assert_stopped(plan, ".pk/engine.py")
        self.assertEqual(self.text(".pk/engine.py"), "engine v1 + edited after the dry run\n")

    def test_new_file_appeared_after_dry_run(self):
        plan = core.plan_install(self.target, self.package())
        helpers.write(self.path(".claude/rules/pk.md"), "a file written by someone else\n")
        self.assert_stopped(plan, ".claude/rules/pk.md")

    def test_settings_changed_after_dry_run(self):
        helpers.write(self.path(".claude/settings.json"), json.dumps({"model": "sonnet"}))
        plan = core.plan_install(self.target, self.package())
        helpers.write(self.path(".claude/settings.json"), json.dumps({"model": "opus"}))
        self.assert_stopped(plan, ".claude/settings.json")

    def test_unchanged_disk_applies(self):
        plan = core.plan_install(self.target, self.package())
        self.assertIsNotNone(core.apply(plan, now=self.clock))


class LineEndings(Base):
    def crlf(self, rel):
        path = self.path(rel)
        with open(path, "rb") as handle:
            data = handle.read()
        with open(path, "wb") as handle:
            handle.write(data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))

    def test_crlf_clone_is_not_a_user_edit(self):
        helpers.write(self.path("CLAUDE.md"), "# notes\n")
        self.install()
        for rel in (".pk/engine.py", ".claude/rules/pk.md", "CLAUDE.md"):
            self.crlf(rel)  # as git with core.autocrlf=true checks the files out
        self.assertEqual(core.plan_install(self.target, self.package()).changes(), 0)
        self.set_sources("engine v2\n", "rules v2\n")
        plan, _ = self.install(self.package(block="pk block v2"))
        ops = dict((f["dest"], f["op"]) for f in plan.files)
        self.assertEqual(ops[".pk/engine.py"], core.UPDATE)
        self.assertEqual([b["op"] for b in plan.blocks], [core.UPDATE])
        self.assertEqual(plan.pending, [])
        self.assertEqual(self.text(".pk/engine.py"), "engine v2\n")
        self.assertIn("pk block v2", self.text("CLAUDE.md"))

    def test_real_edit_with_crlf_is_still_kept(self):
        self.install()
        helpers.write(self.path(".pk/engine.py"), "engine v1 + my change\n")
        self.crlf(".pk/engine.py")
        self.set_sources("engine v2\n", "rules v2\n")
        plan, _ = self.install()
        self.assertEqual(dict((f["dest"], f["op"]) for f in plan.files)[".pk/engine.py"], core.KEEP_USER)

    def test_binary_file_is_compared_byte_for_byte(self):
        self.assertNotEqual(core.content_sha(b"a\0\r\n"), core.content_sha(b"a\0\n"))
        self.assertEqual(core.content_sha(b"a\r\nb\r\n"), core.content_sha(b"a\nb\n"))


VIETNAMESE = re.compile("[àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ]", re.I)
ENGLISH_PHRASES = ("foreign file", "not installed by", "block pk in", "settings ", "is not in the install record",
                   "install stopped", "changed after", "removed", "restored")


class Messages(Base):
    def vi(self):
        return i18n.Strings([core.strings_folder()], "vi")

    def test_markers_before_3_1_0_are_replaced_and_rollback_restores_them(self):
        self.install()
        old = self.text("CLAUDE.md").replace("qkit:pk", "ai-skills:pk")
        helpers.write(self.path("CLAUDE.md"), old)
        plan = core.plan_install(self.target, self.package())
        self.assertEqual([b["op"] for b in plan.blocks], [core.UPDATE])
        stamp = core.apply(plan)
        text = self.text("CLAUDE.md")
        self.assertIn("<!-- BEGIN qkit:pk -->", text)
        self.assertNotIn("ai-skills:pk", text)
        core.rollback(self.target, self.package(), stamp)
        self.assertEqual(self.text("CLAUDE.md"), old)

    def test_2_x_block_under_the_old_plugin_name_is_replaced_not_doubled(self):
        """flow 2.x wrote <!-- BEGIN ai-skills:flow -->; q-flow takes that block over (3.0.1 added a second one)."""
        def pkg(name, version, text):
            return core.Package(name, version, ".pk", files=self.package().files, blocks=[("CLAUDE.md", text)])
        helpers.write(self.path("CLAUDE.md"), "# mine\n")
        core.apply(core.plan_install(self.target, pkg("flow", "2.4.0", "block v1")))
        old = self.text("CLAUDE.md").replace("qkit:flow", "ai-skills:flow")
        helpers.write(self.path("CLAUDE.md"), old)
        for inner in ("block v1", "block v2"):          # same text and new text
            plan = core.plan_install(self.target, pkg("q-flow", "4.0.0", inner))
            self.assertEqual([b["op"] for b in plan.blocks], [core.UPDATE], inner)
            stamp = core.apply(plan)
            text = self.text("CLAUDE.md")
            self.assertEqual((text.count("<!-- BEGIN "), text.count("<!-- BEGIN qkit:q-flow -->")), (1, 1), text)
            self.assertIn(inner, text)
            core.rollback(self.target, pkg("q-flow", "4.0.0", inner), stamp)
            self.assertEqual(self.text("CLAUDE.md"), old)

    def test_an_install_older_than_2_1_0_or_3_0_0_is_refused(self):
        core.apply(core.plan_install(self.target, self.package()))
        path = self.path(".pk/" + core.RECORD)
        for version, refused in (("2.0.3", True), ("3.0.0", True), ("2.1.0", False), ("2.2.1", False), ("2.4.0", False),
                                 ("3.0.1", False)):
            record = json.loads(self.text(".pk/" + core.RECORD))
            record["version"] = version
            helpers.write(path, json.dumps(record))
            plan = core.plan_install(self.target, self.package())
            self.assertEqual([k for k, _f in plan.blocked], ["blocked.too_old"] if refused else [], version)

    def test_describe_in_vietnamese_has_no_fixed_english(self):
        helpers.write(self.path(".pk/engine.py"), "a file written by someone else\n")
        helpers.write(self.path("CLAUDE.md"), "<!-- BEGIN qkit:pk -->\nx\n<!-- END qkit:pk -->\n")
        plan = core.plan_install(self.target, self.package())
        self.assertEqual(len(plan.blocked), 2)
        text = "\n".join(core.describe(plan, self.vi()))
        for phrase in ENGLISH_PHRASES:
            self.assertNotIn(phrase, text)
        self.assertIn("file trùng tên mà pk không cài", text)
        self.assertIn("khối pk trong CLAUDE.md không có trong hồ sơ cài đặt", text)
        self.assertIn(".claude/settings.json: permissions.allow Bash(python .pk/engine.py:*)", text)
        self.assertNotIn("{", text)

    def test_describe_block_and_rollback_in_vietnamese(self):
        plan = core.plan_install(self.target, self.package())
        self.assertIn("  thêm: khối pk trong CLAUDE.md", core.describe(plan, self.vi()))
        stamp = core.apply(plan, now=self.clock)
        done = core.describe_rollback(core.rollback(self.target, self.package(), stamp), self.vi())
        self.assertIn("  đã xóa: .pk/engine.py", done)

    def test_errors_in_vietnamese_and_english(self):
        with self.assertRaises(core.InstallError) as caught:
            core.safe_join(self.target, "../x")
        self.assertEqual(str(caught.exception), "bad path: ../x")
        self.assertEqual(caught.exception.message(self.vi()), "đường dẫn không hợp lệ: ../x")
        inner = core.InstallError("error.backup_differs", path="a.md")
        outer = core.InstallError("error.write_failed", stamp="20260102-030405", error=inner)
        self.assertEqual(outer.message(self.vi()), "ghi lỗi, đã hoàn tác (20260102-030405): bản sao lưu không khớp: a.md")
        self.assertEqual(str(outer), "write failed and was rolled back (20260102-030405): backup copy differs: a.md")

    def test_every_key_in_the_code_is_in_the_tables(self):
        source = helpers.read(os.path.join(helpers.SHARED, "aiskills", "installer_core.py"))
        keys = set(re.findall(r'"((?:error|blocked|what|plan|apply|rollback)\.[a-z_]+)"', source))
        keys |= set("undo." + op for op in ("removed", "kept", "saved", "restored"))
        keys |= set("op." + op for op in (core.ADD, core.UPDATE, core.SAME, core.KEEP_USER, core.FOREIGN, core.ADOPT,
                                          core.REMOVE, core.KEEP_ORPHAN, "blocked"))
        self.assertGreater(len(keys), 30)
        for code in ("vi", "en", "ja"):
            table = json.loads(helpers.read(os.path.join(core.strings_folder(), code + ".json")))
            with self.subTest(code=code):
                self.assertEqual(sorted(k for k in keys if k not in table), [])

    def test_code_has_no_vietnamese_text(self):
        for name in ("installer_core.py", "i18n.py"):
            with self.subTest(name=name):
                self.assertIsNone(VIETNAMESE.search(helpers.read(os.path.join(helpers.SHARED, "aiskills", name))))


class Paths(Base):
    def test_unsafe_destinations_refused(self):
        for bad in ("../x", "/etc/x", "C:/x", "a/../../x", "a\\b"):
            self.assertRaises(core.InstallError, core.safe_join, self.target, bad)

    def test_describe_uses_language(self):
        plan = core.plan_install(self.target, self.package())
        vi = core.describe(plan, i18n.Strings([core.strings_folder()], "vi"))
        en = core.describe(plan, i18n.Strings([core.strings_folder()], "en"))
        self.assertTrue(any(line.strip().startswith("thêm:") for line in vi))
        self.assertTrue(any(line.strip().startswith("add:") for line in en))


GUARD_GROUP = {"matcher": "Bash",
               "hooks": [{"type": "command", "command": "bash \"$CLAUDE_PROJECT_DIR/.pk/run-hook.sh\" pk_hook.py guard"}]}


class ReviewFixes(Base):
    """Installer: entries the package no longer wants are listed, files the user had are kept, allow only when
    needed, text files only get LF."""

    def uninstall(self):
        self.clock += datetime.timedelta(seconds=1)
        plan = core.plan_uninstall(self.target, self.package())
        return plan, core.apply(plan, now=self.clock)

    def test_claude_md_the_install_created_goes_away_when_only_the_block_was_in_it(self):
        self.install()
        self.assertTrue(os.path.isfile(self.path("CLAUDE.md")))
        _plan, stamp = self.uninstall()
        self.assertFalse(os.path.exists(self.path("CLAUDE.md")))
        core.rollback(self.target, self.package(), stamp)       # the uninstall can be undone
        self.assertIn("pk block v1", self.text("CLAUDE.md"))

    def test_claude_md_is_kept_when_the_user_wrote_in_it_or_had_it_before(self):
        self.install()
        with open(self.path("CLAUDE.md"), "a", encoding="utf-8") as handle:
            handle.write("\n# my notes\n")
        self.uninstall()
        self.assertEqual(self.text("CLAUDE.md").strip(), "# my notes")
        other = helpers.temp_dir(self)
        self.target = other
        helpers.write(self.path("CLAUDE.md"), "")
        self.install()
        self.uninstall()
        self.assertTrue(os.path.isfile(self.path("CLAUDE.md")))     # the user had the file: it stays, empty

    def keys(self, plan, op):
        return [k for o, k in plan.settings["report"] if o == op]

    def test_plan_lists_entries_the_package_no_longer_wants(self):
        self.install(self.package_with_guard())
        plan = core.plan_install(self.target, self.package())
        removed = self.keys(plan, core.REMOVE)
        self.assertEqual(len(removed), 1, plan.settings["report"])
        self.assertIn("pk_hook.py|guard", removed[0])
        lines = core.describe(plan, i18n.Strings([core.strings_folder()], "en"))
        self.assertTrue(any(l.strip().startswith("remove:") and "pk_hook.py|guard" in l for l in lines), lines)

    def package_with_guard(self, **kw):
        pkg = self.package(**kw)
        pkg.hooks = {"SessionStart": [HOOK_GROUP], "PreToolUse": [GUARD_GROUP]}
        return pkg

    def test_unchanged_entry_keeps_its_place_and_is_not_reported(self):
        self.install()
        data = self.settings()
        data["hooks"]["SessionStart"].append({"matcher": "startup", "hooks": [{"type": "command", "command": "echo mine"}]})
        helpers.write(self.path(".claude/settings.json"), json.dumps(data))
        plan, _ = self.install(self.package(allow=("Bash(python .pk/engine.py:*)", "Bash(python .pk/other.py:*)")))
        self.assertEqual([k for o, k in plan.settings["report"] if not k.startswith("allow:")], [])
        commands = [h["command"] for g in self.settings()["hooks"]["SessionStart"] for h in g["hooks"]]
        self.assertEqual(commands, [HOOK_GROUP["hooks"][0]["command"], "echo mine"])

    def test_no_empty_allow_and_nothing_left_after_uninstall(self):
        helpers.write(self.path(".claude/settings.json"), json.dumps({"permissions": {"deny": ["Read(.env)"]}}))
        self.install(self.package(allow=()))
        self.assertEqual(self.settings()["permissions"], {"deny": ["Read(.env)"]})
        core.apply(core.plan_uninstall(self.target, self.package(allow=())), now=self.clock + datetime.timedelta(minutes=1))
        self.assertEqual(self.settings(), {"permissions": {"deny": ["Read(.env)"]}})

    def test_permissions_made_by_the_install_go_away_on_uninstall(self):
        helpers.write(self.path(".claude/settings.json"), json.dumps({"model": "sonnet"}))
        self.install()
        self.assertIn("allow", self.settings()["permissions"])
        core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(minutes=1))
        self.assertEqual(self.settings(), {"model": "sonnet"})

    def test_uninstall_tells_about_a_kept_edited_hook(self):
        self.install()
        data = self.settings()
        data["hooks"]["SessionStart"][0]["hooks"][0]["command"] += " --my-flag"
        helpers.write(self.path(".claude/settings.json"), json.dumps(data))
        plan = core.plan_uninstall(self.target, self.package())
        self.assertIn("what.settings_hook_kept", [key for _op, key, _f in plan.lines()])
        lines = core.describe(plan, i18n.Strings([core.strings_folder()], "vi"))
        self.assertTrue(any("tự xóa" in l for l in lines), lines)

    def test_file_the_user_already_had_stays_after_uninstall(self):
        helpers.write(self.path(".claude/rules/pk.md"), "rules v1\n")        # same content as the package file
        self.install()
        record = json.loads(self.text(".pk/install-record.json"))
        self.assertIn({"dest": ".claude/rules/pk.md", "sha256": core.content_sha(b"rules v1\n", "pk.md"), "user": True},
                      record["files"])
        core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(minutes=1))
        self.assertEqual(self.text(".claude/rules/pk.md"), "rules v1\n")
        self.assertFalse(os.path.exists(self.path(".pk/engine.py")))

    def test_adopted_file_stays_after_uninstall(self):
        helpers.write(self.path(".pk/engine.py"), "someone else's file\n")
        self.install(adopt=True)
        core.apply(core.plan_uninstall(self.target, self.package()), now=self.clock + datetime.timedelta(minutes=1))
        self.assertTrue(os.path.isfile(self.path(".pk/engine.py")))

    def test_crlf_is_normalised_only_for_text_files(self):
        self.assertEqual(core.content_sha(b"a\r\nb\r\n", "x.md"), core.content_sha(b"a\nb\n", "x.md"))
        self.assertNotEqual(core.content_sha(b"PNG\r\nab", "logo.png"), core.content_sha(b"PNG\nab", "logo.png"))
        self.assertNotEqual(core.content_sha(b"a\r\nb", "LICENSE"), core.content_sha(b"a\nb", "LICENSE"))

    def test_binary_with_crlf_is_a_user_edit(self):
        logo = os.path.join(self.src, "logo.png")
        with open(logo, "wb") as handle:
            handle.write(b"PNG\nimage")
        files = [(logo, ".pk/logo.png")]
        self.install(self.package(files=files))
        with open(self.path(".pk/logo.png"), "wb") as handle:
            handle.write(b"PNG\r\nimage")
        plan = core.plan_install(self.target, self.package(files=files))
        self.assertEqual(dict((f["dest"], f["op"]) for f in plan.files)[".pk/logo.png"], core.KEEP_USER)


if __name__ == "__main__":
    unittest.main()
