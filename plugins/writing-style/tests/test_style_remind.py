"""Tests of hooks/style_remind.py (unittest, temporary folders only). Run: python -I -B tests/test_style_remind.py

Cases: nothing to say -> 0 bytes; a match -> one line <= 160 characters; the same
kind again in the same session -> 0 bytes (files: the same file again); "repeat" session / file / always;
a compact starts the reminders again; Bash / PowerShell commands that name a fresh document file; worst case -> still <= 160 characters; whole-word matching;
language choice and the fallback vi -> en -> ja; old v1 config files; the shipped tables and templates.
Needs lib/aiskills next to hooks/ (the shared copy that tools/sync_shared.py puts into the plugin).
"""
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOOK = os.path.join(PLUGIN, "hooks", "style_remind.py")
_spec = importlib.util.spec_from_file_location("style_remind", HOOK)
hook = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(hook)
sys.path.insert(0, os.path.join(PLUGIN, "lib"))
from aiskills import i18n  # noqa: E402


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="ws-test-")
        self.project = os.path.join(self.tmp, "project")
        self.state = os.path.join(self.tmp, "state")
        os.makedirs(self.project)
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def config(self, data, name=".writing-style/style.config.json"):
        path = os.path.join(self.project, *name.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(data, handle, ensure_ascii=False)

    def prompt(self, text, sid="s1"):
        return hook.decide({"hook_event_name": "UserPromptSubmit", "prompt": text, "session_id": sid},
                           self.project, self.state)

    def write(self, path, sid="s1", tool="Write"):
        return hook.decide({"hook_event_name": "PostToolUse", "tool_name": tool, "session_id": sid,
                            "tool_input": {"file_path": path}}, self.project, self.state)

    def shell(self, command, sid="s1", tool="Bash", cwd=None):
        data = {"hook_event_name": "PostToolUse", "tool_name": tool, "session_id": sid,
                "tool_input": {"command": command}}
        if cwd:
            data["cwd"] = cwd
        return hook.decide(data, self.project, self.state)

    def start(self, source, sid="s1"):
        return hook.decide({"hook_event_name": "SessionStart", "source": source, "session_id": sid},
                           self.project, self.state)

    def make(self, rel, age=0):
        path = os.path.join(self.project, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(b"x")
        if age:
            old = time.time() - age
            os.utime(path, (old, old))
        return path

    def run_hook(self, stdin_bytes):
        env = dict(os.environ, CLAUDE_PROJECT_DIR=self.project, AI_SKILLS_STATE_DIR=self.state)
        proc = subprocess.run([sys.executable, "-I", "-S", "-B", HOOK], input=stdin_bytes, env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
        return proc.returncode, proc.stdout, proc.stderr


class OncePerSession(Base):
    def test_nothing_to_say_is_zero_bytes(self):
        code, out, err = self.run_hook(json.dumps({"hook_event_name": "UserPromptSubmit", "session_id": "a",
                                                   "prompt": "fix the failing unit test"}).encode("utf-8"))
        self.assertEqual((code, out, err), (0, b"", b""))

    def test_match_gives_one_short_line(self):
        code, out, _ = self.run_hook(json.dumps({"hook_event_name": "UserPromptSubmit", "session_id": "a",
                                                 "prompt": "write the weekly report"}).encode("utf-8"))
        self.assertEqual(code, 0)
        data = json.loads(out.decode("ascii"))
        line = data["hookSpecificOutput"]["additionalContext"]
        self.assertEqual(data["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit")
        self.assertIn("writing-style", line)
        self.assertLessEqual(len(line), 160)

    def test_second_match_same_session_is_silent(self):
        self.assertTrue(self.prompt("write the weekly report", "s1"))
        self.assertEqual(self.prompt("now translate the report", "s1"), "")
        code, out, _ = self.run_hook(json.dumps({"hook_event_name": "UserPromptSubmit", "session_id": "s1",
                                                 "prompt": "one more report"}).encode("utf-8"))
        self.assertEqual((code, out), (0, b""))

    def test_new_session_reminds_again(self):
        self.assertTrue(self.prompt("write the weekly report", "s1"))
        self.assertTrue(self.prompt("write the weekly report", "s2"))

    def test_file_reminder_once_per_file(self):
        self.assertTrue(self.write("docs/a.md", "s1"))
        self.assertEqual(self.write("docs/a.md", "s1", tool="Edit"), "")
        self.assertTrue(self.write("docs/b.md", "s1"))
        self.assertTrue(self.write("docs/b.md", "s2"))

    def test_prompt_and_file_are_separate_kinds(self):
        self.assertTrue(self.prompt("write the weekly report", "s1"))
        self.assertTrue(self.write("reports/w48.md", "s1"))

    def test_no_session_id_still_answers(self):
        line = hook.decide({"hook_event_name": "UserPromptSubmit", "prompt": "write a report"},
                           self.project, self.state)
        self.assertTrue(line)

    def test_state_keeps_last_50_sessions(self):
        for n in range(60):
            self.prompt("write a report", "s%02d" % n)
        files = os.listdir(self.state)
        self.assertEqual(len(files), 1)
        with open(os.path.join(self.state, files[0]), encoding="utf-8") as handle:
            data = json.load(handle)
        self.assertEqual(len(data), 50)
        self.assertNotIn("s00", data)
        self.assertIn("s59", data)

    def test_worst_case_stays_within_limit(self):
        self.config({"language": "vi", "skill_name": "x" * 60})
        line = self.prompt(" ".join(hook.DEFAULT_KEYWORDS) * 50)
        self.assertTrue(line)
        self.assertLessEqual(len(line), 160)

    def test_bad_input_is_silent(self):
        for raw in (b"", b"not json", b"[1, 2]", b"\xff\xfe\x00", json.dumps({"hook_event_name": "Stop"}).encode()):
            code, out, err = self.run_hook(raw)
            self.assertEqual((code, out, err), (0, b"", b""), raw)

    def test_broken_config_falls_back_to_defaults(self):
        path = os.path.join(self.project, ".writing-style")
        os.makedirs(path)
        with open(os.path.join(path, "style.config.json"), "w", encoding="utf-8") as handle:
            handle.write("{broken")
        self.assertTrue(self.prompt("write a report"))


class Repeat(Base):
    def test_file_repeat_session(self):
        self.config({"file_reminder": {"repeat": "session"}})
        self.assertTrue(self.write("docs/a.md"))
        self.assertEqual(self.write("docs/b.md"), "")

    def test_file_repeat_always(self):
        self.config({"file_reminder": {"repeat": "always"}})
        self.assertTrue(self.write("docs/a.md"))
        self.assertTrue(self.write("docs/a.md"))

    def test_prompt_repeat_always(self):
        self.config({"prompt_reminder": {"repeat": "always"}})
        self.assertTrue(self.prompt("write a report"))
        self.assertTrue(self.prompt("write a report"))

    def test_unknown_repeat_uses_default(self):
        self.config({"prompt_reminder": {"repeat": "turn"}, "file_reminder": {"repeat": 3}})
        self.assertTrue(self.prompt("write a report"))
        self.assertEqual(self.prompt("write a report"), "")
        self.assertTrue(self.write("docs/a.md"))
        self.assertEqual(self.write("docs/a.md"), "")
        self.assertTrue(self.write("docs/b.md"))

    def test_compact_reminds_again(self):
        self.assertTrue(self.prompt("write a report"))
        self.assertTrue(self.write("docs/a.md"))
        self.assertEqual(self.start("compact"), "")
        self.assertTrue(self.prompt("write a report"))
        self.assertTrue(self.write("docs/a.md"))

    def test_other_session_start_keeps_the_marks(self):
        self.assertTrue(self.prompt("write a report", "s1"))
        self.assertTrue(self.prompt("write a report", "s2"))
        for source in ("startup", "resume", "clear"):
            self.assertEqual(self.start(source, "s1"), "")
        self.assertEqual(self.start("compact", "s2"), "")
        self.assertEqual(self.prompt("write a report", "s1"), "")
        self.assertTrue(self.prompt("write a report", "s2"))

    def test_session_start_prints_nothing(self):
        self.assertTrue(self.prompt("write a report", "s1"))
        code, out, err = self.run_hook(json.dumps({"hook_event_name": "SessionStart", "source": "compact",
                                                   "session_id": "s1"}).encode("utf-8"))
        self.assertEqual((code, out, err), (0, b"", b""))
        self.assertTrue(self.prompt("write a report", "s1"))

    def test_out_is_a_default_output_folder(self):
        self.assertTrue(self.write("out/a.md"))

    def test_file_list_is_capped(self):
        for n in range(hook.KEEP_FILES + 20):
            self.assertTrue(self.write("docs/f%03d.md" % n))
        with open(os.path.join(self.state, os.listdir(self.state)[0]), encoding="utf-8") as handle:
            self.assertEqual(len(json.load(handle)["s1"]["files"]), hook.KEEP_FILES)


class Shell(Base):
    def test_bash_command_naming_a_fresh_document(self):
        self.make("out/r.docx")
        self.assertIn(".docx", self.shell("python make_report.py --out out/r.docx"))
        self.assertEqual(self.shell("python make_report.py --out out/r.docx"), "")

    def test_powershell_quoted_backslash_path(self):
        self.make("reports/w49.xlsx")
        self.assertIn(".xlsx", self.shell('& ./build.ps1 -Path "reports\\w49.xlsx"', tool="PowerShell"))

    def test_absolute_path_and_cwd(self):
        path = self.make("docs/sub/a.pptx")
        self.assertTrue(self.shell("python x.py '%s'" % path, sid="a"))
        self.make("out/b.md")
        self.assertTrue(self.shell("cp x ../out/b.md", sid="b", cwd=os.path.join(self.project, "docs")))

    def test_old_file_is_read_not_written(self):
        self.make("out/old.md", age=3600)
        self.assertEqual(self.shell("cat out/old.md"), "")

    def test_silent_cases(self):
        self.make("src/a.md")
        self.make("out/a.py")
        self.make("out/a.md")
        self.assertEqual(self.shell("python gen.py src/a.md out/a.py out/missing.docx"), "")
        self.assertEqual(self.shell(""), "")
        self.assertEqual(self.shell("echo " + "out/a.md " * 5000), "")
        self.assertEqual(hook.decide({"hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "x",
                                      "tool_input": "out/a.md"}, self.project, self.state), "")
        self.assertEqual(self.shell("python gen.py out/a.md", tool="Grep"), "")

    def test_outside_project_is_silent(self):
        other = os.path.join(self.tmp, "elsewhere", "out")
        os.makedirs(other)
        path = os.path.join(other, "a.md")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write("x")
        self.assertEqual(self.shell("python gen.py '%s'" % path), "")
        self.assertEqual(self.shell("python gen.py ../elsewhere/out/a.md"), "")

    def test_file_reminder_switched_off(self):
        self.config({"file_reminder": {"enabled": False}})
        self.make("out/r.docx")
        self.assertEqual(self.shell("python make.py out/r.docx"), "")


class WholeWords(Base):
    def test_whole_word_matches(self):
        for text in ("write the weekly report", "Reports for Q3", "send a mail to the team",
                     "reply in the chat", "viết báo cáo tuần", "dịch sang tiếng Nhật", "release notes for 2.0",
                     "議事録を作成して", "この文章を直して"):
            self.assertTrue(hook.has_keyword(text, hook.DEFAULT_KEYWORDS), text)

    def test_parts_of_words_do_not_match(self):
        for text in ("build a chatbot", "the test reported 3 errors", "mailbox quota", "add a ticketing API",
                     "dịch vụ đăng nhập lỗi", "documentation build fails"):
            self.assertFalse(hook.has_keyword(text, hook.DEFAULT_KEYWORDS), text)

    def test_vietnamese_in_nfd_matches(self):
        import unicodedata
        self.assertTrue(hook.has_keyword(unicodedata.normalize("NFD", "viết báo cáo"), ["báo cáo"]))

    def test_unrelated_prompt_silent(self):
        self.assertEqual(self.prompt("refactor the parser module"), "")


class Language(Base):
    def test_fixed_language(self):
        for code, word in (("vi", "văn phong"), ("en", "writing style"), ("ja", "文体")):
            self.config({"language": code})
            self.assertIn(word, self.prompt("write a report", "s-" + code))

    def test_auto_follows_the_prompt(self):
        self.assertIn("writing style", self.prompt("write a report", "a"))
        self.assertIn("văn phong", self.prompt("viết báo cáo tuần", "b"))
        self.assertIn("文体", self.prompt("報告書を書いて", "c"))

    def test_common_file_sets_language(self):
        self.config({"language": "ja"}, ".ai-skills.json")
        self.assertIn("文体", self.prompt("write a report"))

    def test_plugin_file_wins_over_common_file(self):
        self.config({"language": "ja"}, ".ai-skills.json")
        self.config({"language": "en"})
        self.assertIn("writing style", self.prompt("viết báo cáo"))

    def test_file_reminder_uses_language_of_the_session(self):
        self.prompt("報告書を書いて", "s1")
        self.assertIn("文体", self.write("docs/a.md", "s1"))
        self.assertIn("văn phong", self.write("docs/a.md", "s2"))

    def _tables(self, tables):
        folder = os.path.join(self.tmp, "i18n")
        os.makedirs(folder)
        for code, data in tables.items():
            with open(os.path.join(folder, code + ".json"), "w", encoding="utf-8") as handle:
                json.dump(data, handle, ensure_ascii=False)
        old = hook.I18N
        hook.I18N = folder
        self.addCleanup(setattr, hook, "I18N", old)

    def test_fallback_vi_then_en_then_ja(self):
        self._tables({"vi": {"remind.prompt": "VI {skill}"}, "en": {"remind.prompt": "EN {skill}"},
                      "ja": {"remind.prompt": "JA {skill}"}})
        self.config({"language": "fr"})
        self.assertEqual(self.prompt("write a report", "a"), "VI writing-style")

    def test_fallback_skips_missing_tables(self):
        self._tables({"en": {"remind.prompt": "EN {skill}"}, "ja": {"remind.prompt": "JA {skill}"}})
        self.config({"language": "ja"})
        self.assertEqual(self.prompt("write a report", "a"), "JA writing-style")
        self._tables_ja_missing()

    def _tables_ja_missing(self):
        shutil.rmtree(hook.I18N)
        os.makedirs(hook.I18N)
        with open(os.path.join(hook.I18N, "en.json"), "w", encoding="utf-8") as handle:
            json.dump({"remind.prompt": "EN {skill}"}, handle)
        self.config({"language": "ja"})
        self.assertEqual(self.prompt("write a report", "b"), "EN writing-style")


class Settings(Base):
    def test_switched_off(self):
        self.config({"enabled": False})
        self.assertEqual(self.prompt("write a report"), "")
        self.assertEqual(self.write("docs/a.md"), "")

    def test_prompt_part_switched_off(self):
        self.config({"prompt_reminder": {"enabled": False}})
        self.assertEqual(self.prompt("write a report"), "")
        self.assertTrue(self.write("docs/a.md"))

    def test_own_keywords(self):
        self.config({"prompt_reminder": {"keywords": ["changelog"]}})
        self.assertEqual(self.prompt("write a report", "a"), "")
        self.assertTrue(self.prompt("update the changelog", "b"))

    def test_v1_config_is_read(self):
        self.config({"schema": 1, "enabled": True, "skill_name": "q-writing-style", "project_rules": "",
                     "prompt_reminder": {"enabled": True, "keywords": ["report"]},
                     "file_reminder": {"enabled": True, "extensions": [".md"], "output_dirs": ["out/"]}})
        line = self.prompt("write a report")
        self.assertIn("writing-style", line)
        self.assertNotIn("q-writing-style", line)
        self.assertTrue(self.write("out/a.md"))

    def test_old_name_q_doc_edit_maps_to_new_name(self):
        self.config({"skill_name": "q-doc-edit"})
        self.assertNotIn("q-doc-edit", self.prompt("write a report"))

    def test_file_filters(self):
        self.assertEqual(self.write("src/a.md", "a"), "")
        self.assertEqual(self.write("docs/a.py", "b"), "")
        self.assertEqual(self.write(os.path.join(self.tmp, "elsewhere", "docs", "a.md"), "c"), "")
        self.assertEqual(self.write("docs/a.md", "d", tool="Read"), "")
        self.assertTrue(self.write(os.path.join(self.project, "docs", "sub", "a.DOCX"), "e"))


def skip(case, reason):
    print("[SKIP] %s: %s" % (case.id().split(".")[-1], reason))
    case.skipTest(reason)


def try_symlink(case, target, link, is_dir):
    try:
        os.symlink(target, link, target_is_directory=is_dir)
    except (OSError, NotImplementedError, AttributeError) as error:
        skip(case, "cannot create a symlink here (%s)" % error.__class__.__name__)


class StateSafety(Base):
    """The state folder in the shared temp folder must not let another user redirect or read the writes."""

    def victim(self):
        path = os.path.join(self.tmp, "victim.txt")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write("keep")
        return path

    def read(self, path):
        with open(path, encoding="utf-8") as handle:
            return handle.read()

    def test_default_folder_is_per_user(self):
        folder = hook.default_folder()
        self.assertTrue(hook.user_tag())
        self.assertEqual(os.path.basename(os.path.dirname(folder)), "ai-skills-" + hook.user_tag())
        self.assertEqual(os.path.basename(folder), "writing-style")

    def test_folder_of_another_user_stays_silent(self):
        os.mkdir(self.state, 0o700)
        real = hook._current_uid
        other = (real() + 1) if real() is not None else 4242
        hook._current_uid = lambda: other
        self.addCleanup(setattr, hook, "_current_uid", real)
        self.assertEqual(self.prompt("viết báo cáo tuần"), "")
        self.assertEqual(os.listdir(self.state), [])

    def test_symlinked_folder_stays_silent(self):
        target = os.path.join(self.tmp, "elsewhere")
        os.mkdir(target)
        try_symlink(self, target, self.state, True)
        self.assertEqual(self.prompt("viết báo cáo tuần"), "")
        self.assertEqual(os.listdir(target), [])

    def test_symlinked_state_file_is_not_followed(self):
        os.mkdir(self.state, 0o700)
        victim = self.victim()
        try_symlink(self, victim, hook.State(self.project, self.state).path, False)
        self.prompt("viết báo cáo tuần")
        self.assertEqual(self.read(victim), "keep")

    def test_guessable_temp_name_is_not_used(self):
        os.mkdir(self.state, 0o700)
        victim = self.victim()
        guess = hook.State(self.project, self.state).path + ".%d.tmp" % os.getpid()
        try_symlink(self, victim, guess, False)
        self.assertTrue(self.prompt("viết báo cáo tuần"))
        self.assertEqual(self.read(victim), "keep")
        self.assertEqual([n for n in os.listdir(self.state) if n.endswith(".tmp") and n != os.path.basename(guess)], [])

    def test_folder_open_to_others_stays_silent(self):
        if os.name != "posix":
            skip(self, "POSIX permission bits; Windows keeps %TEMP% per user")
        os.mkdir(self.state)
        os.chmod(self.state, 0o777)
        self.assertEqual(self.prompt("viết báo cáo tuần"), "")
        self.assertEqual(os.listdir(self.state), [])

    def test_new_folder_is_private(self):
        if os.name != "posix":
            skip(self, "POSIX permission bits; Windows keeps %TEMP% per user")
        self.assertTrue(self.prompt("viết báo cáo tuần"))
        self.assertEqual(os.stat(self.state).st_mode & 0o777, 0o700)

    def test_unsafe_state_still_exits_zero(self):
        os.mkdir(self.state, 0o700)
        real = hook._current_uid
        hook._current_uid = lambda: 4242 if real() is None else real() + 1
        self.addCleanup(setattr, hook, "_current_uid", real)
        self.assertEqual(self.write(os.path.join(self.project, "docs", "a.md")), "")


class Package(unittest.TestCase):
    def test_tables_complete(self):
        folder = os.path.join(PLUGIN, "i18n")
        self.assertEqual(i18n.missing_keys(folder), {"vi": [], "en": []})
        self.assertEqual(i18n.field_mismatch(folder), [])

    def test_every_table_line_fits(self):
        folder = os.path.join(PLUGIN, "i18n")
        for name in os.listdir(folder):
            with open(os.path.join(folder, name), encoding="utf-8") as handle:
                for key, text in json.load(handle).items():
                    self.assertLessEqual(len(text.format(skill="writing-style", ext=".pptx")), 160, (name, key))

    def test_example_config_matches_defaults(self):
        with open(os.path.join(PLUGIN, "config", "style.config.example.json"), encoding="utf-8") as handle:
            data = json.load(handle)
        self.assertEqual(data["prompt_reminder"]["keywords"], hook.DEFAULT_KEYWORDS)
        self.assertEqual(data["file_reminder"], hook.DEFAULTS["file_reminder"])

    def test_claude_fragments(self):
        folder = os.path.join(PLUGIN, "templates")
        names = sorted(n for n in os.listdir(folder) if n.startswith("CLAUDE-fragment"))
        self.assertEqual(names, ["CLAUDE-fragment.en.md", "CLAUDE-fragment.ja.md", "CLAUDE-fragment.md"])
        for name in names:
            with open(os.path.join(folder, name), encoding="utf-8") as handle:
                text = handle.read()
            lines = text.strip().splitlines()
            self.assertEqual(lines[0], "<!-- BEGIN ai-skills:writing-style -->", name)
            self.assertEqual(lines[-1], "<!-- END ai-skills:writing-style -->", name)
            self.assertLessEqual(len(text), 400, name)
            self.assertNotIn("@", text, name)

    def test_hooks_json_uses_the_wrapper(self):
        with open(os.path.join(PLUGIN, "hooks", "hooks.json"), encoding="utf-8") as handle:
            data = json.load(handle)
        commands = [h["command"] for groups in data["hooks"].values() for g in groups for h in g["hooks"]]
        # style_remind.py is no longer registered: the shared auto.py gives the reminder
        self.assertEqual(list(data["hooks"]), ["SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure"])
        for command in commands:
            self.assertTrue(command.startswith('bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" '), command)
            self.assertTrue(command.endswith(" auto.py hook --plugin writing-style"), command)


if __name__ == "__main__":
    unittest.main(verbosity=1)
