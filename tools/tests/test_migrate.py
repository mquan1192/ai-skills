"""Tests of shared/migrate/migrate.py, run through each plugin's copy (plugins/<name>/setup/migrate.py).

Every plugin gets a small version 1 install made here in the format its old installer wrote (KB: files as a
list in .qkb/install/installed.json; the other bundles: files as a dict), with the old names of
setup/rename-map.json. The five required cases:
  (a) a file the user changed is never overwritten        test_a_*
  (b) rollback gives back every byte                        test_b_*
  (c) a second run changes nothing                          test_c_*
  (d) an interrupted run, run again, ends in the right state test_d_*
  (e) both record formats move to the version 2 record      test_e_*
The installs of the real old release zips are tested outside the repository (they are not part of it).
"""
import hashlib
import importlib.util
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import helpers  # noqa: E402

PLUGINS_DIR = os.path.join(helpers.ROOT, "plugins")
RUNPY = ("python -I -S -c \"import os,runpy;p=os.path.join(os.environ.get('CLAUDE_PROJECT_DIR') or '.',"
         "'.claude','hooks','%s');os.path.isfile(p) and runpy.run_path(p,run_name='__main__')\"")
USER_HOOK = {"type": "command", "command": "python my_own_hook.py", "timeout": 5}
_MODULES = {}


def plugins():
    """Plugins that ship setup/migrate.py."""
    if not os.path.isdir(PLUGINS_DIR):
        return []
    return sorted(n for n in os.listdir(PLUGINS_DIR) if os.path.isfile(os.path.join(PLUGINS_DIR, n, "setup",
                                                                                    "migrate.py")))


def module(plugin):
    if plugin not in _MODULES:
        path = os.path.join(PLUGINS_DIR, plugin, "setup", "migrate.py")
        spec = importlib.util.spec_from_file_location("migrate_" + plugin.replace("-", "_"), path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        _MODULES[plugin] = mod
    return _MODULES[plugin]


def sha_file(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def snapshot(project, skip_backups=True, skip=()):
    """{relative path: sha256} of every file; backup folders (and paths in skip) left out."""
    out = {}
    for base, dirs, names in os.walk(project):
        rel_base = os.path.relpath(base, project).replace(os.sep, "/")
        dirs[:] = [d for d in dirs if not is_link(os.path.join(base, d))]
        if skip_backups:
            dirs[:] = [d for d in dirs if not (d == "backup" and rel_base.startswith("."))]
        for name in names:
            rel = os.path.normpath(os.path.join(rel_base, name)).replace(os.sep, "/")
            if rel not in skip:
                out[rel] = sha_file(os.path.join(base, name))
    return out


def is_link(path):
    """A symbolic link or a Windows junction (os.path.islink is False for a junction)."""
    return os.path.islink(path) or \
        os.path.normcase(os.path.realpath(path)) != os.path.normcase(os.path.abspath(path))


def make_link(test, link, target):
    """A folder link link -> target: a junction on Windows, else a symbolic link. Skips the test when this system
    can make neither. The link is removed before the temporary folders."""
    os.makedirs(os.path.dirname(link), exist_ok=True)
    try:
        import _winapi
        _winapi.CreateJunction(target, link)
    except (ImportError, AttributeError):
        try:
            os.symlink(target, link, target_is_directory=True)
        except (OSError, NotImplementedError) as exc:
            test.skipTest("no folder links on this system (%s)" % exc.__class__.__name__)
    test.addCleanup(lambda: os.path.lexists(link) and (os.unlink(link) if os.path.islink(link) else os.rmdir(link)))


def add_to_record(project, facts, dest):
    """List the project file dest (with its current SHA-256) in the version 1 install record."""
    path = os.path.join(project, *facts.v1_record.split("/"))
    record = json.loads(helpers.read(path))
    sha = sha_file(os.path.join(project, *dest.split("/")))
    if isinstance(record["files"], list):
        record["files"].append({"dest": dest, "sha256": sha, "action": "add"})
    else:
        record["files"][dest] = sha
    put(project, facts.v1_record, json.dumps(record, indent=1) + "\n")


def migrate_record(project, facts):
    return json.loads(helpers.read(os.path.join(project, *(facts.state + "/migrate-record.json").split("/"))))


class HardStop(BaseException):
    """The process ends here: no handler of migrate.py runs (raised from a test hook)."""


def put(project, rel, data):
    path = os.path.join(project, *rel.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as handle:
        handle.write(data if isinstance(data, bytes) else data.encode("utf-8"))
    return hashlib.sha256(data if isinstance(data, bytes) else data.encode("utf-8")).hexdigest()


def make_v1(project, plugin):
    """A version 1 install of plugin in project; returns facts about it."""
    mod = module(plugin)
    facts = mod.Facts(plugin, "test", mod.load_rows(plugin))
    files = {}
    skills = [r["old"] for r in facts.skills]
    for old in skills:
        files[".claude/skills/%s/SKILL.md" % old] = put(
            project, ".claude/skills/%s/SKILL.md" % old, "---\nname: %s\ndescription: v1 test skill\n---\nv1 body\n" % old)
        files[".claude/skills/%s/references/notes.md" % old] = put(
            project, ".claude/skills/%s/references/notes.md" % old, "v1 notes of %s\n" % old)
    hook_names = [n for n in facts.old_scripts if n not in ("kbcommon.py", "hook_reminder.py")][:2]
    for name in facts.old_scripts:
        files[".claude/hooks/" + name] = put(project, ".claude/hooks/" + name, "print('v1 %s')\n" % name)
    v1_dir = os.path.dirname(facts.v1_record)
    files[v1_dir + "/README_VN.md"] = put(project, v1_dir + "/README_VN.md", "v1 doc\n")
    entries = [{"type": "command", "command": RUNPY % n, "timeout": 10} for n in hook_names]
    settings = {"hooks": {"UserPromptSubmit": [{"hooks": entries + [USER_HOOK]}]}} if entries else \
        {"hooks": {"UserPromptSubmit": [{"hooks": [USER_HOOK]}]}}
    perm = "Bash(python -E -s -B .claude/skills/q-knowledgebase/scripts/qkb.py status *)"
    if plugin == "q-kb":
        settings["permissions"] = {"allow": [perm, "Bash(git status)"]}
    settings_sha = put(project, ".claude/settings.json", json.dumps(settings, indent=2) + "\n")
    seeded = {}
    if facts.markers:
        old_begin, old_end = facts.markers[0], facts.markers[1]
        seeded["CLAUDE.md"] = put(project, "CLAUDE.md", "%s\nv1 rules of %s\n%s\n" % (old_begin, plugin, old_end))
    for old, new in facts.state_moves:
        put(project, old + "/backup/20260101-000000/x.md", "v1 backup copy\n")
    if plugin == "q-kb":
        put(project, "00_KB_Manager/kb.config.json",
            json.dumps({"manager": {"folder": "00_KB_Manager", "solo": True}, "hooks": {"mode": "observe"}}) + "\n")
        record = {"bundle_version": "2.1.0", "engine_version": "2.1.0-e3", "at": "2026-01-01T00:00:00",
                  "files": [{"dest": d, "sha256": s, "action": "add"} for d, s in sorted(files.items())],
                  "created": [], "settings": {"blocks": {"UserPromptSubmit": [{"hooks": entries}]},
                                              "permissions": [perm]},
                  "options": {"manager_folder": "00_KB_Manager", "profile": "solo", "python": "python"},
                  "backup": None, "previous": None}
    else:
        if facts.markers:
            seeded[".claude/settings.json"] = settings_sha
        record = {"bundle": "test", "files": files, "seeded": seeded, "backups": {}, "created_dirs": [],
                  "complete": True, "pending": [], "version": "1.2.1", "installed_at": "2026-01-01T00:00:00"}
    put(project, facts.v1_record, json.dumps(record, indent=1) + "\n")
    return facts, skills, hook_names


def run(plugin, project, *args, **hooks):
    """(exit code, output) of migrate main() of the plugin's copy, in-process (test hooks: fault, stop_after)."""
    lines = []
    code = module(plugin).main(["--target", project, "--language", "en"] + list(args), out=lines.append, **hooks)
    return code, "\n".join(str(x) for x in lines)


def can_run(plugin):
    """None when the plugin's install step can run here, else the reason to skip."""
    if plugin != "q-kb":
        return None
    sys.path.insert(0, os.path.join(PLUGINS_DIR, "q-kb", "setup"))
    try:
        import pylauncher
        pylauncher.choose((3, 10), need_fts5=True)
    except Exception as exc:  # noqa: BLE001 - any failure means: no Python 3.10+ with FTS5 here
        return "q-kb: no Python 3.10+ with SQLite FTS5 on this machine (%s)" % exc.__class__.__name__
    finally:
        sys.path.pop(0)
    return None


class Base(unittest.TestCase):
    def each(self):
        found = plugins()
        if not found:
            self.skipTest("no plugin ships setup/migrate.py")
        for plugin in found:
            reason = can_run(plugin)
            if reason:
                print("[SKIP] %s: %s" % (self.id(), reason))
                continue
            yield plugin

    def project(self):
        return os.path.join(helpers.temp_dir(self), "project")

    def migrated(self, plugin, edit=None):
        project = self.project()
        facts, skills, hooks = make_v1(project, plugin)
        if edit:
            edit(project, skills)
        code, out = run(plugin, project, "--apply")
        self.assertEqual(code, 0, out)
        return project, facts, skills, hooks, out


class DryRun(Base):
    def test_dry_run_writes_nothing_and_lists_three_groups(self):
        for plugin in self.each():
            project = self.project()
            make_v1(project, plugin)
            before = snapshot(project, skip_backups=False)
            code, out = run(plugin, project)
            self.assertEqual(code, 0, out)
            self.assertEqual(snapshot(project, skip_backups=False), before)
            for head in ("1. Replaced or removed", "2. Changed", "3. For you to do", "Dry run"):
                self.assertIn(head, out)

    def test_json_plan_lists_everything(self):
        for plugin in self.each():
            project = self.project()
            _facts, skills, _h = make_v1(project, plugin)
            code, out = run(plugin, project, "--json")
            self.assertEqual(code, 0, out)
            data = json.loads(out)
            self.assertIn(".claude/skills/%s/SKILL.md" % skills[0], data["replace_or_remove"])

    def test_no_install_and_traces_without_record(self):
        for plugin in self.each():
            project = self.project()
            os.makedirs(project)
            code, out = run(plugin, project, "--apply")
            self.assertEqual((code, "nothing to move" in out), (0, True), out)
            facts = module(plugin).Facts(plugin, "t", module(plugin).load_rows(plugin))
            put(project, ".claude/skills/%s/SKILL.md" % facts.skills[0]["old"], "---\nname: x\n---\n")
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 2, out)
            self.assertIn("no install record", out)


class UserEdits(Base):
    """(a) a file the user changed is never overwritten."""

    def test_a_user_edited_files_are_kept_and_listed(self):
        def edit(project, skills):
            put(project, ".claude/skills/%s/references/notes.md" % skills[0], "MY OWN NOTES\n")
            put(project, ".claude/skills/%s/SKILL.md" % skills[-1], "---\nname: %s\n---\nMY SKILL\n" % skills[-1])
        for plugin in self.each():
            project, _facts, skills, _h, out = self.migrated(plugin, edit)
            with open(os.path.join(project, ".claude", "skills", skills[0], "references", "notes.md"), "rb") as h:
                self.assertEqual(h.read(), b"MY OWN NOTES\n")
            with open(os.path.join(project, ".claude", "skills", skills[-1], "SKILL.md"), "rb") as h:
                self.assertIn(b"MY SKILL", h.read())      # no redirect written over the user's SKILL.md
            mod = module(plugin)
            report = helpers.read(os.path.join(project, *(_facts.state + "/" + mod.REPORT).split("/")))
            self.assertIn(".claude/skills/%s/references/notes.md" % skills[0], report)

    def test_a_user_hook_entry_and_allow_line_are_kept(self):
        for plugin in self.each():
            project, _f, _s, _h, _out = self.migrated(plugin)
            settings = json.loads(helpers.read(os.path.join(project, ".claude", "settings.json")))
            commands = [e["command"] for g in settings.get("hooks", {}).get("UserPromptSubmit", []) for e in g["hooks"]]
            self.assertIn(USER_HOOK["command"], commands)
            if plugin == "q-kb":
                self.assertEqual(settings["permissions"]["allow"], ["Bash(git status)"])


class Rollback(Base):
    """(b) rollback gives back every byte."""

    def test_b_rollback_restores_every_byte(self):
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            before = snapshot(project)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertNotEqual(snapshot(project), before)
            mrec = json.loads(helpers.read(os.path.join(project, *(facts.state + "/migrate-record.json").split("/"))))
            code, out = run(plugin, project, "--rollback", mrec["stamps"][0])
            self.assertEqual(code, 0, out)
            self.assertEqual(snapshot(project), before)

    def test_b_rollback_refuses_an_unknown_stamp(self):
        for plugin in self.each():
            project, _f, _s, _h, _out = self.migrated(plugin)
            code, out = run(plugin, project, "--rollback", "20000101-000000")
            self.assertEqual(code, 2, out)


class SecondRun(Base):
    """(c) a second run changes nothing."""

    def test_c_second_run_has_nothing_to_do(self):
        for plugin in self.each():
            project, _f, _s, _h, _out = self.migrated(plugin)
            after = snapshot(project, skip_backups=False)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertIn("nothing to do", out)
            self.assertEqual(snapshot(project, skip_backups=False), after)


def comparable(project, facts):
    """Snapshot for comparing two migrations: the record files with their times are compared by key set."""
    volatile = set(facts.state + "/" + n for n in ("migrate-record.json", "MIGRATE-REPORT.md", "install-record.json"))
    snap = snapshot(project, skip=volatile)
    return snap, sorted(p for p in volatile if os.path.isfile(os.path.join(project, *p.split("/"))))


class Interrupted(Base):
    """(d) an interrupted run, run again, ends in the same state as an uninterrupted one."""

    def reference(self, plugin):
        project = self.project()
        facts, _s, _h = make_v1(project, plugin)
        code, out = run(plugin, project, "--apply")
        self.assertEqual(code, 0, out)
        return comparable(project, facts)

    def test_d_crash_inside_the_convert_step_rolls_back_then_rerun(self):
        def crash(n):
            if n == 2:
                raise OSError("simulated crash")
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            before = snapshot(project)
            code, out = run(plugin, project, "--apply", fault=crash)
            self.assertEqual(code, 1, out)
            self.assertEqual(snapshot(project), before)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertEqual(comparable(project, facts), self.reference(plugin))

    def test_d_stop_after_convert_then_rerun_continues(self):
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            code, out = run(plugin, project, "--apply", stop_after="convert")
            self.assertEqual(code, 0, out)
            code, out = run(plugin, project)
            self.assertIn("stopped at step converted", out)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertEqual(comparable(project, facts), self.reference(plugin))

    def test_d_a_failed_write_is_undone_by_the_commit_itself(self):
        def crash(n):
            if n == 3:
                raise OSError("simulated crash")
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            before = snapshot(project)
            mod = module(plugin)
            writes = [(facts.v1_record, b"SAMPLE changed record\n"), ("SAMPLE-new.md", b"SAMPLE new file\n"),
                      ("SAMPLE-third.md", b"SAMPLE third file\n")]
            with self.assertRaises(mod.core.InstallError):
                mod.commit(project, facts, writes, fault=crash)
            self.assertEqual(snapshot(project), before, plugin)


class RecordFormats(Base):
    """(e) both version 1 record formats end in a version 2 install without old names."""

    def test_e_old_names_are_gone_and_redirects_made(self):
        for plugin in self.each():
            project, facts, skills, hooks, _out = self.migrated(plugin)
            mod = module(plugin)
            self.assertFalse(os.path.isfile(os.path.join(project, *facts.v1_record.split("/")))
                             and "schema" not in json.loads(helpers.read(os.path.join(project, *facts.v1_record.split("/")))))
            for name in facts.old_scripts:
                self.assertFalse(os.path.exists(os.path.join(project, ".claude", "hooks", name)), name)
            settings = json.loads(helpers.read(os.path.join(project, ".claude", "settings.json")))
            commands = [e.get("command", "") for _ev, _g, e in mod.hook_entries(settings)]
            for name in hooks:
                self.assertEqual([c for c in commands if mod.owned(c, [name])], [], name)
            mrec = json.loads(helpers.read(os.path.join(project, *(facts.state + "/migrate-record.json").split("/"))))
            rows = dict((r["old"], r) for r in facts.skills)
            for old in skills:
                folder = os.path.join(project, ".claude", "skills", old)
                self.assertFalse(os.path.exists(os.path.join(folder, "references", "notes.md")), old)
                want = rows[old].get("redirect") and not (rows[old].get("only_mode") and mrec.get("mode")
                                                          and rows[old]["only_mode"] != mrec["mode"])
                if want:
                    text = helpers.read(os.path.join(folder, "SKILL.md"))
                    self.assertTrue(text.startswith("---\nname: %s\n" % old), text)
                    self.assertIn("disable-model-invocation: true", text)
                    self.assertIn(mod.new_command(rows[old], mrec["route"], facts.chain), text)
                else:
                    self.assertFalse(os.path.exists(os.path.join(folder, "SKILL.md")), old)
            if mrec["route"] == "folder":
                record = json.loads(helpers.read(os.path.join(project, *(facts.state + "/install-record.json").split("/"))))
                self.assertEqual(record.get("schema"), 1)

    def test_e_claude_md_block_is_moved_to_the_new_markers(self):
        for plugin in self.each():
            mod = module(plugin)
            facts = mod.Facts(plugin, "t", mod.load_rows(plugin))
            if not facts.markers:
                continue
            project, _f, _s, _h, _out = self.migrated(plugin)
            path = os.path.join(project, "CLAUDE.md")
            text = helpers.read(path) if os.path.isfile(path) else ""
            self.assertNotIn(facts.markers[0], text)
            self.assertNotIn("v1 rules of", text)

    def test_e_old_state_folder_moves(self):
        for plugin in self.each():
            mod = module(plugin)
            facts = mod.Facts(plugin, "t", mod.load_rows(plugin))
            if not facts.state_moves:
                continue
            project, _f, _s, _h, _out = self.migrated(plugin)
            for old, new in facts.state_moves:
                self.assertFalse(os.path.exists(os.path.join(project, old)), old)
                self.assertTrue(os.path.isfile(os.path.join(project, new, "v1", "backup", "20260101-000000", "x.md")))

    def test_drop_redirects_then_nothing_to_do(self):
        for plugin in self.each():
            project, facts, skills, _h, _out = self.migrated(plugin)
            code, out = run(plugin, project, "--drop-redirects", "--apply")
            self.assertEqual(code, 0, out)
            for old in skills:
                self.assertFalse(os.path.isfile(os.path.join(project, ".claude", "skills", old, "SKILL.md")), old)
            code, out = run(plugin, project, "--apply")
            self.assertIn("nothing to do", out)


def with_state_move(plugins_found):
    """Plugins whose rename map moves an old state folder (design: .webdesign/ -> .design/)."""
    out = []
    for plugin in plugins_found:
        mod = module(plugin)
        if mod.Facts(plugin, "t", mod.load_rows(plugin)).state_moves:
            out.append(plugin)
    return out


class Links(Base):
    """Links and junctions are never followed: nothing behind them is moved, removed or read."""

    def state_move_plugins(self):
        found = [p for p in self.each() if p in with_state_move(plugins())]
        if not found:
            self.skipTest("no plugin moves an old state folder")
        return found

    def test_junction_inside_the_project_is_left_alone_and_rollback_is_exact(self):
        for plugin in self.state_move_plugins():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            put(project, "docs/spec.md", "SAMPLE user spec\n")
            old = facts.state_moves[0][0]
            make_link(self, os.path.join(project, *(old + "/lnk").split("/")), os.path.join(project, "docs"))
            before = snapshot(project)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertIn(old + "/lnk", out)
            self.assertEqual(helpers.read(os.path.join(project, "docs", "spec.md")), "SAMPLE user spec\n")
            self.assertTrue(is_link(os.path.join(project, *(old + "/lnk").split("/"))))
            new = facts.state_moves[0][1]
            self.assertFalse(os.path.exists(os.path.join(project, *(new + "/v1/lnk").split("/"))))
            code, out = run(plugin, project, "--rollback", migrate_record(project, facts)["stamps"][0])
            self.assertEqual(code, 0, out)
            self.assertEqual(snapshot(project), before)

    def test_junction_out_of_the_project_is_not_read_and_leaves_no_empty_backup(self):
        for plugin in self.state_move_plugins():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            outside = helpers.temp_dir(self)
            put(outside, "SAMPLE-outside.md", "SAMPLE outside file\n")
            old = facts.state_moves[0][0]
            make_link(self, os.path.join(project, *(old + "/out").split("/")), outside)
            for apply in ((), ("--apply",)):
                code, out = run(plugin, project, *apply)
                self.assertEqual(code, 0, out)
                self.assertIn(old + "/out", out)
            self.assertEqual(sorted(os.listdir(outside)), ["SAMPLE-outside.md"])
            self.assertEqual(helpers.read(os.path.join(outside, "SAMPLE-outside.md")), "SAMPLE outside file\n")
            backups = os.path.join(project, *(facts.state + "/backup").split("/"))
            for stamp in os.listdir(backups):
                self.assertTrue(os.path.isfile(os.path.join(backups, stamp, "backup-manifest.json")), stamp)

    def test_state_folder_that_is_a_junction_stops_before_writing(self):
        for plugin in self.state_move_plugins():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            old = facts.state_moves[0][0]
            os.rename(os.path.join(project, old), os.path.join(project, "SAMPLE-real-state"))
            make_link(self, os.path.join(project, old), os.path.join(project, "SAMPLE-real-state"))
            before = snapshot(project, skip_backups=False)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 2, out)
            self.assertIn("link or junction", out)
            self.assertEqual(snapshot(project, skip_backups=False), before)

    def test_record_path_through_a_junction_stops_before_writing(self):
        for plugin in self.each():
            project = self.project()
            facts, skills, _h = make_v1(project, plugin)
            put(project, "docs/spec.md", "SAMPLE user spec\n")
            make_link(self, os.path.join(project, ".claude", "skills", skills[0], "linked"),
                      os.path.join(project, "docs"))
            add_to_record(project, facts, ".claude/skills/%s/linked/spec.md" % skills[0])
            before = snapshot(project, skip_backups=False)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 2, out)
            self.assertIn("link or junction", out)
            self.assertEqual(snapshot(project, skip_backups=False), before)

    def test_a_failed_backup_leaves_no_backup_folder(self):
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            before = snapshot(project, skip_backups=False)
            mod = module(plugin)
            with self.assertRaises(mod.core.InstallError):
                mod.commit(project, facts, [(facts.v1_record, b"x"), ("SAMPLE/../../x", b"y")])
            self.assertEqual(snapshot(project, skip_backups=False), before)
            self.assertFalse(os.path.exists(os.path.join(project, *(facts.state + "/backup").split("/"))))


class Zone(Base):
    """Only paths of the version 1 package are taken from the old record."""

    def test_record_paths_outside_the_package_are_never_removed(self):
        for plugin in self.each():
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            put(project, "src/app.py", "print('SAMPLE app')\n")
            if not os.path.isfile(os.path.join(project, "CLAUDE.md")):
                put(project, "CLAUDE.md", "SAMPLE user rules\n")
            add_to_record(project, facts, "src/app.py")
            add_to_record(project, facts, "CLAUDE.md")
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertEqual(helpers.read(os.path.join(project, "src", "app.py")), "print('SAMPLE app')\n")
            self.assertTrue(os.path.isfile(os.path.join(project, "CLAUDE.md")))
            self.assertIn("src/app.py: listed in the old install record but outside", out)
            report = helpers.read(os.path.join(project, *(facts.state + "/MIGRATE-REPORT.md").split("/")))
            self.assertIn("src/app.py", report)


class Interrupts(Base):
    """Ctrl+C at any write undoes the run; a run that ended without undoing itself is undone or finished by the
    next run and by --rollback."""

    def writes_of_a_run(self, plugin):
        project = self.project()
        make_v1(project, plugin)
        seen = []
        code, out = run(plugin, project, "--apply", fault=seen.append)
        self.assertEqual(code, 0, out)
        return len(seen)

    def test_ctrl_c_at_every_write_undoes_the_whole_run(self):
        for plugin in self.each():
            total = self.writes_of_a_run(plugin)
            self.assertGreater(total, 3)
            reference = Interrupted.reference(self, plugin)
            for n in range(1, total + 1):
                def stop(k, n=n):
                    if k == n:
                        raise KeyboardInterrupt()
                project = self.project()
                facts, _s, _h = make_v1(project, plugin)
                before = snapshot(project)
                try:
                    code, out = run(plugin, project, "--apply", fault=stop)
                except KeyboardInterrupt:
                    code, out = None, "KeyboardInterrupt escaped"
                self.assertEqual(code, 1, "%s write %d/%d: %s" % (plugin, n, total, out))
                self.assertIn("Ctrl+C", out)
                self.assertEqual(snapshot(project), before, "%s write %d/%d" % (plugin, n, total))
                if n in (1, total):
                    code, out = run(plugin, project, "--apply")
                    self.assertEqual(code, 0, out)
                    self.assertEqual(comparable(project, facts), reference, "%s rerun after write %d" % (plugin, n))

    def test_process_ended_inside_the_convert_step_rerun_and_rollback(self):
        for plugin in self.each():
            mod = module(plugin)
            reference = Interrupted.reference(self, plugin)
            for n in (2, 3):
                for after in ("rerun", "rollback"):
                    project = self.project()
                    facts, _s, _h = make_v1(project, plugin)
                    before = snapshot(project)

                    def stop(k, n=n):
                        if k == n:
                            raise KeyboardInterrupt()
                    real = mod.core.rollback
                    mod.core.rollback = lambda *a, **k: []          # the process ends: no handler undoes anything
                    try:
                        run(plugin, project, "--apply", fault=stop)
                    except KeyboardInterrupt:
                        pass
                    finally:
                        mod.core.rollback = real
                    label = "%s write %d, %s" % (plugin, n, after)
                    if after == "rerun":
                        code, out = run(plugin, project, "--apply")
                        self.assertEqual(code, 0, label + ": " + out)
                        self.assertEqual(comparable(project, facts), reference, label)
                        # the rerun undid the stopped run first: its own rollback gives the version 1 project back
                        stamp = migrate_record(project, facts)["stamps"][0]
                        code, out = run(plugin, project, "--rollback", stamp)
                        self.assertEqual(code, 0, label + " then --rollback: " + out)
                        self.assertEqual(snapshot(project), before, label + " then --rollback")
                    else:
                        stamp = migrate_record(project, facts)["stamps"][0]
                        code, out = run(plugin, project, "--rollback", stamp)
                        self.assertEqual(code, 0, label + ": " + out)
                        self.assertEqual(snapshot(project), before, label)

    def test_block_with_the_new_markers_counts_as_converted(self):
        for plugin in self.each():
            mod = module(plugin)
            facts = mod.Facts(plugin, "t", mod.load_rows(plugin))
            if not facts.markers:
                continue
            project = self.project()
            make_v1(project, plugin)
            path = os.path.join(project, "CLAUDE.md")
            text = helpers.read(path).replace(facts.markers[0], facts.markers[2]).replace(facts.markers[1],
                                                                                           facts.markers[3])
            put(project, "CLAUDE.md", text)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertNotIn("v1 rules of", helpers.read(path) if os.path.isfile(path) else "")


class PluginRoute(Base):
    """A package without a folder installer (writing-style) leaves no skill behind after the move: the report says
    to install the plugin (the old report said "Nothing")."""

    def test_plugin_route_report_asks_for_the_plugin(self):
        for plugin in self.each():
            mod = module(plugin)
            facts = mod.Facts(plugin, "test", mod.load_rows(plugin))
            if facts.uses_installer("folder"):
                continue
            project, facts, _s, _h, _out = self.migrated(plugin)
            report = helpers.read(os.path.join(project, *(facts.state + "/MIGRATE-REPORT.md").split("/")))
            self.assertIn("Install the %s plugin in Claude Code (/plugin install)" % plugin, report)


class AfterInstall(Base):
    """A run that ended right after the install step: the next run finishes it and --rollback undoes the install
    step's backup too, although the run could not list it."""

    def test_process_ended_after_the_install_step_rerun_then_rollback_is_exact(self):
        for plugin in self.each():
            mod = module(plugin)
            project = self.project()
            facts, _s, _h = make_v1(project, plugin)
            before = snapshot(project)
            real = mod.install_step

            def install_then_end(*a, **k):
                result = real(*a, **k)
                raise HardStop()
            mod.install_step = install_then_end
            try:
                with self.assertRaises(HardStop):
                    run(plugin, project, "--apply")
            finally:
                mod.install_step = real
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            code, out = run(plugin, project, "--rollback", migrate_record(project, facts)["stamps"][0])
            self.assertEqual(code, 0, out)
            self.assertEqual(snapshot(project), before, plugin)


class LaterRuns(Base):
    """A finished migration stays finished; hook entries of an edited settings.json stay."""

    def test_a_removed_redirect_skill_is_not_made_again(self):
        for plugin in self.each():
            project, facts, _s, _h, _out = self.migrated(plugin)
            redirects = sorted(migrate_record(project, facts).get("redirects") or {})
            if not redirects:
                continue
            os.remove(os.path.join(project, *redirects[0].split("/")))
            after = snapshot(project, skip_backups=False)
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            self.assertIn("nothing to do", out)
            self.assertEqual(snapshot(project, skip_backups=False), after)

    def test_old_hook_entries_of_an_edited_settings_file_are_kept_and_listed(self):
        for plugin in self.each():
            project = self.project()
            facts, _s, hooks = make_v1(project, plugin)
            path = os.path.join(project, ".claude", "settings.json")
            settings = json.loads(helpers.read(path))
            record = json.loads(helpers.read(os.path.join(project, *facts.v1_record.split("/"))))
            if not hooks or isinstance(record.get("files"), list):
                continue                                  # the KB record lists its hook entries
            settings["SAMPLE-user-key"] = True
            put(project, ".claude/settings.json", json.dumps(settings, indent=2) + "\n")
            code, out = run(plugin, project, "--apply")
            self.assertEqual(code, 0, out)
            mod = module(plugin)
            after = json.loads(helpers.read(path))
            commands = [e.get("command", "") for _ev, _g, e in mod.hook_entries(after)]
            for name in hooks:
                self.assertEqual(len([c for c in commands if mod.owned(c, [name])]), 1, name)
            self.assertIn("differs from the install, so it stays", out)



class RedirectNames(unittest.TestCase):
    """3.0.1: a version 1 redirect sends to the 3.0 name: the plugin name q-<package>:<skill>, or the folder the
    folder install really writes ("folder" of the 3.0 row); never the 2.3 plugin name (kb:search) that 3.0 dropped."""

    WANT = {
        "q-kb": {"q-kb-search": ("/q-kb:search", "/kb-search"), "q-knowledgebase": ("/q-kb:index", "/kb-index"),
                 "q-kb-ingest": ("/q-kb:update ingest", "/kb-update ingest")},
        "q-flow": {"q-wf-card": ("/q-flow:card", "/flow-card")},
        "q-write": {"q-writing-style": ("/q-write:edit", "/writing-style-check")},
        "q-design": {"q-webdesign": ("/q-design:web", "/design-web")},
    }

    def test_version_1_redirects_name_the_3_0_skill(self):
        for plugin, cases in self.WANT.items():
            if plugin not in plugins():
                continue
            mod = module(plugin)
            facts = mod.Facts(plugin, "3.0.1", mod.load_rows(plugin))
            rows = dict((r["old"], r) for r in facts.skills)
            for old, (plugin_cmd, folder_cmd) in cases.items():
                with self.subTest(plugin=plugin, old=old):
                    self.assertEqual(mod.new_command(rows[old], "plugin", facts.chain), plugin_cmd)
                    self.assertEqual(mod.new_command(rows[old], "folder", facts.chain), folder_cmd)


if __name__ == "__main__":
    unittest.main()
