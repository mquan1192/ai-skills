"""test_doctor_v4.py - the checks that Q Kit 4.0.0 adds to shared/aiskills/doctor.py.

K-6   D6 no longer calls a 3.x folder-install hook "2.2.0": one line, the install version when the record names it.
New   team-old, schema, env, models, tasks, runtime, bash, mkt-path, qkb-cmd; each has one OK case and one WARN case.
Kept  the checks of 3.1.0 still run (D7 both marketplaces, the router lines).

The doctor under test is shared/aiskills/doctor.py; QKIT_DOCTOR=<file> points the same tests at another copy (red
proof: the 3.1.0 file must fail the K-6 test). Every temporary folder is made with tempfile.TemporaryDirectory (prefix
qk-doctor-); tearDownModule checks that none is left (L5).
Run: python -I -B -m unittest discover -s plugins/q-core/tests -p "test_doctor_v4.py"
"""
import glob
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
DOCTOR = os.environ.get("QKIT_DOCTOR") or os.path.join(REPO, "shared", "aiskills", "doctor.py")
PREFIX = "qk-doctor-"
MADE = []
DAY = 86400


def load_doctor():
    spec = importlib.util.spec_from_file_location("doctor_under_test", DOCTOR)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


doctor = load_doctor()


def tearDownModule():
    left = [p for p in MADE if os.path.exists(p)]
    leftover = glob.glob(os.path.join(tempfile.gettempdir(), PREFIX + "*"))
    assert not left, "temporary folder(s) left behind: %s" % left
    assert not [p for p in leftover if p in MADE], leftover


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def stamp(days_ago, now=None):
    return time.strftime("%Y-%m-%d", time.gmtime((now or time.time()) - days_ago * DAY))


class Base(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix=PREFIX)
        MADE.append(tmp.name)
        self.addCleanup(tmp.cleanup)
        self.base = tmp.name
        self.project = os.path.join(self.base, "project")
        self.home = os.path.join(self.base, "home")
        self.market = os.path.join(self.base, "plugins")
        os.makedirs(self.project)
        os.makedirs(self.home)
        self._env = os.environ.get("CLAUDE_CONFIG_DIR")
        os.environ["CLAUDE_CONFIG_DIR"] = self.home          # the user's own settings are never read
        self.addCleanup(self.restore_env)

    def restore_env(self):
        if self._env is None:
            os.environ.pop("CLAUDE_CONFIG_DIR", None)
        else:
            os.environ["CLAUDE_CONFIG_DIR"] = self._env

    def path(self, rel):
        return os.path.join(self.project, *rel.split("/"))

    def put(self, rel, text):
        write(self.path(rel), text if isinstance(text, str) else json.dumps(text))

    def config(self, **extra):
        data = {"schema": 3, "mode": "multi", "environment": {"kind": "local"}}
        data.update(extra)
        self.put(".workflow/workflow.config.json", data)
        return data

    def settings(self, data):
        self.put(".claude/settings.json", data)

    def snapshot(self):
        out = []
        for current, _dirs, files in os.walk(self.project):
            for name in files:
                with open(os.path.join(current, name), "rb") as handle:
                    out.append((os.path.join(current, name), handle.read()))
        return sorted(out)

    def cli(self, plugin=None):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home, PYTHONUTF8="1")
        env.pop("AI_SKILLS_PYTHON", None)
        cmd = [sys.executable, "-I", "-B", DOCTOR, "--root", self.project]
        if plugin:
            cmd += ["--plugin", plugin]
        proc = subprocess.run(cmd, capture_output=True, timeout=60, env=env)
        return proc.returncode, proc.stdout.decode("utf-8")

    def rows(self, check, plugin=None):
        code, out = self.cli(plugin)
        self.assertIn(code, (0, 1), out)
        return [line for line in out.splitlines() if line.split()[1:2] == [check]]


# ---------------------------------------------------------------- K-6 and the duplicate install (D6)

class D6(Base):
    def plugin_core(self):
        """A q-core plugin folder whose hooks.json runs auto.py, next to the folder the doctor is told about."""
        core = os.path.join(self.market, "q-core")
        write(os.path.join(core, "MANIFEST.json"), json.dumps({"plugin": "q-core", "version": "4.0.0", "files": {}}))
        write(os.path.join(core, "hooks", "hooks.json"), json.dumps({"hooks": {"UserPromptSubmit": [
            {"hooks": [{"type": "command",
                        "command": 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin q-core'}]}]}}))
        return core

    @staticmethod
    def hook(command):
        return {"hooks": [{"type": "command", "command": command}]}

    def folder_hooks(self, enabled=True):
        self.settings({"enabledPlugins": {"q-core@qkit": enabled}, "hooks": {"UserPromptSubmit": [
            self.hook('bash "$CLAUDE_PROJECT_DIR/.workflow/hooks/run-hook.sh" flow_context.py'),
            self.hook('bash "$CLAUDE_PROJECT_DIR/.qkb/engine/hooks/run-hook.sh" kb_route.py')]}})

    def record(self, state, package, version):
        self.put("%s/install-record.json" % state, {"schema": 1, "package": package, "version": version, "files": []})

    def test_red_k6_3x_folder_hook_is_not_called_2_2_0(self):
        core = self.plugin_core()
        self.folder_hooks()
        self.record(".workflow", "q-flow", "3.1.0")
        self.record(".qkb", "q-kb", "3.1.0")
        lines = self.rows("dup", core)
        d6 = [line for line in lines if " D6 " in line]
        self.assertEqual(len(d6), 1, "one line for both scripts, not one each: %s" % lines)
        self.assertNotIn("2.2.0", d6[0])
        self.assertIn("flow_context.py (folder install 3.1.0)", d6[0])
        self.assertIn("kb_route.py (folder install 3.1.0)", d6[0])
        self.assertIn("each one comes twice", d6[0])
        self.assertIn("qkit_setup.py plan --target . --way plugin", d6[0])
        self.assertIn("--way folder", d6[0])
        self.assertNotIn("update the plugin to 2.3", d6[0])

    def test_d6_without_a_record_names_no_version(self):
        core = self.plugin_core()
        self.folder_hooks()
        d6 = [line for line in self.rows("dup", core) if " D6 " in line]
        self.assertEqual(len(d6), 1)
        self.assertIn("flow_context.py, kb_route.py are registered next to auto.py", d6[0])
        self.assertNotIn("folder install", d6[0].split(":")[0], "no record: no version is claimed")
        self.assertNotIn("2.2.0", d6[0])

    def test_d6_plugin_off_is_ok(self):
        core = self.plugin_core()
        self.folder_hooks(enabled=False)
        lines = self.rows("dup", core)
        self.assertEqual(lines, ["OK   dup       no skill or hook installed twice"])

    def test_d6_does_not_change_the_exit_code(self):
        core = self.plugin_core()
        self.folder_hooks()
        code, _out = self.cli(core)
        self.assertEqual(code, 0, "dup only warns")


class Kept(Base):
    """What 3.1.0 already checked still runs (kiểm 6 of the list: D7 and the router)."""

    def test_d7_both_marketplaces_and_the_new_advice(self):
        self.settings({"enabledPlugins": {"kb@ai-skills": True, "q-kb@qkit": True}})
        d7 = [line for line in self.rows("dup") if " D7 " in line]
        self.assertEqual(len(d7), 1)
        self.assertIn("python3 tools/install/qkit_setup.py plan --target <project>", d7[0])
        self.assertNotIn("upgrade.ps1", d7[0], "that script is gone in 4.0.0")
        self.assertIn("Do not remove a marketplace by hand", d7[0])

    def test_router_lines_still_run(self):
        lines = self.rows("router")
        self.assertTrue(any("auto.py selftest" in line for line in lines), lines)

    def test_every_new_check_is_read_only(self):
        self.config(tasks={"dir": ".workflow/tasks"})
        self.put(".workflow/tasks/T1/TASK.json", {"id": "T1"})
        self.put("kb.config.json", {"qkb_command": "python .qkb/engine/scripts/qkb.py"})
        before = self.snapshot()
        self.cli()
        self.assertEqual(self.snapshot(), before)


# ---------------------------------------------------------------- kiểm 1 and 2: the old protocol, the schema

class TeamOldAndSchema(Base):
    def test_team_old_ok_without_old_things(self):
        self.config()
        self.assertEqual(self.rows("team-old"),
                         ["OK   team-old  no team / lead skill folder, no mode team or team.* group"])

    def test_red_team_old_warns_for_skill_folder_mode_and_group(self):
        self.config(mode="team", team={"roles": {}})
        self.put(".claude/skills/flow-team/SKILL.md", "---\nname: flow-team\n---\n")
        line = self.rows("team-old")[0]
        self.assertTrue(line.startswith("WARN team-old  the old role protocol is still there: "), line)
        for part in (".claude/skills/flow-team/", "mode team", "team.* group"):
            self.assertIn(part, line)
        self.assertIn("qkit_setup.py config --target .", line)
        self.assertIn("stay in the backup", line)

    def test_team_old_mode_solo_and_no_group_is_fine(self):
        self.config(mode="solo")
        self.assertTrue(self.rows("team-old")[0].startswith("OK "))

    def test_schema_3_is_ok(self):
        self.config()
        self.assertEqual(self.rows("schema"), ["OK   schema    .workflow/workflow.config.json has schema 3"])

    def test_red_schema_2_warns_and_skips_the_later_checks(self):
        self.put(".workflow/workflow.config.json", {"schema": 2, "mode": "team"})
        line = self.rows("schema")[0]
        self.assertTrue(line.startswith("WARN schema    "), line)
        self.assertIn("schema 2, 4.0.0 uses 3", line)
        self.assertEqual(self.rows("env"), [])
        self.assertEqual(self.rows("models"), [])
        self.assertEqual(self.rows("tasks"), [])

    def test_schema_without_the_key_warns(self):
        self.put(".workflow/workflow.config.json", {"mode": "solo"})
        self.assertIn("schema (none)", self.rows("schema")[0])

    def test_env_ok_and_warn(self):
        self.config(environment={"kind": "cloud"})
        self.assertEqual(self.rows("env"), ["OK   env       environment.kind is cloud"])
        self.config(environment={"kind": "laptop"})
        line = self.rows("env")[0]
        self.assertTrue(line.startswith("WARN env       environment.kind is not set to local or cloud"), line)
        self.put(".workflow/workflow.config.json", {"schema": 3})
        self.assertTrue(self.rows("env")[0].startswith("WARN env "))


# ---------------------------------------------------------------- kiểm 5: the model table

class Models(Base):
    def table(self, days_ago, rel=".workflow/models.json", **extra):
        data = {"checked_at": stamp(days_ago), "models": []}
        data.update(extra)
        self.put(rel, data)

    def test_ok_when_fresh(self):
        self.config()
        self.table(3)
        self.assertEqual(self.rows("models"), ["OK   models    model table .workflow/models.json checked 3 day(s) ago "
                                               "(limit 30)"])

    def test_red_warns_after_the_limit(self):
        self.config()
        self.table(45)
        line = self.rows("models")[0]
        self.assertTrue(line.startswith("WARN models    model table .workflow/models.json was checked 45 days ago"), line)
        self.assertIn("nothing is fetched from the network", line)

    def test_limit_comes_from_tiers_max_age_days(self):
        self.config(tiers={"max_age_days": 90})
        self.table(45)
        self.assertTrue(self.rows("models")[0].startswith("OK "))
        self.config(tiers={"max_age_days": 10})
        self.assertTrue(self.rows("models")[0].startswith("WARN "))

    def test_table_path_comes_from_tiers_table(self):
        self.config(tiers={"table": "cfg/m.json"})
        self.table(1, "cfg/m.json")
        self.assertIn("cfg/m.json", self.rows("models")[0])
        self.assertTrue(self.rows("models")[0].startswith("OK "))

    def test_missing_table_and_bad_date_warn(self):
        self.config()
        self.assertTrue(self.rows("models")[0].startswith("WARN models    model table .workflow/models.json not found"))
        self.put(".workflow/models.json", {"checked_at": "last week"})
        self.assertIn("no readable checked_at", self.rows("models")[0])
        self.put(".workflow/models.json", "{broken")
        self.assertIn("no readable checked_at", self.rows("models")[0])

    def test_escaping_path_falls_back_to_the_default(self):
        self.config(tiers={"table": "../../outside.json"})
        self.table(1)
        self.assertIn(".workflow/models.json", self.rows("models")[0])

    def test_no_config_no_row(self):
        self.assertEqual(self.rows("models"), [])

    def test_function_with_a_given_clock(self):
        self.config()
        self.table(0)
        now = time.time() + 31 * DAY
        rows = doctor.models_rows(self.project, doctor.workflow_config(self.project), now)
        self.assertEqual(rows[0][0], "WARN")
        rows = doctor.models_rows(self.project, doctor.workflow_config(self.project), now - 5 * DAY)
        self.assertEqual(rows[0][0], "OK")


# ---------------------------------------------------------------- kiểm 7: task folders

class Tasks(Base):
    NOW = time.time()

    def rows_now(self):
        return doctor.task_rows(self.project, doctor.workflow_config(self.project), self.NOW)

    def test_no_folder_is_ok(self):
        self.config()
        self.assertEqual(self.rows("tasks"), ["OK   tasks     no task folder yet (.workflow/tasks)"])

    def test_small_files_and_held_task_are_ok(self):
        self.config()
        self.put(".workflow/tasks/A/TASK.json", {"id": "A", "created_at": stamp(30)})
        self.put(".workflow/tasks/A/CLAIM.json", {"lease_until": time.strftime("%Y-%m-%dT%H:%M:%S",
                                                                              time.gmtime(self.NOW + 3600))})
        self.put(".workflow/tasks/B/TASK.json", {"id": "B", "created_at": stamp(40)})
        self.put(".workflow/tasks/B/RESULT.json", {"files": []})
        self.put(".workflow/tasks/C/TASK.json", {"id": "C", "created_at": stamp(40)})
        self.put(".workflow/tasks/C/STOP.json", {"kind": "cancel"})
        self.put(".workflow/tasks/D/TASK.json", {"id": "D", "created_at": stamp(2)})
        rows = self.rows_now()
        self.assertEqual(rows, [("OK", "tasks", "4 task folder(s): no file over 10 KB, nothing waiting over 7 days")])

    def test_red_big_file_warns(self):
        self.config()
        self.put(".workflow/tasks/A/TASK.json", {"id": "A", "created_at": stamp(1), "pad": "x" * 11000})
        rows = self.rows_now()
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0][0], "WARN")
        self.assertIn("1 task file(s) over 10 KB: .workflow/tasks/A/TASK.json (11 KB)", rows[0][2])

    def test_limit_comes_from_limits_start_file_kb(self):
        self.config(limits={"start_file_kb": 1})
        self.put(".workflow/tasks/A/TASK.json", {"id": "A", "created_at": stamp(1), "pad": "x" * 1500})
        self.assertIn("over 1 KB", self.rows_now()[0][2])

    def test_red_open_task_waiting_over_7_days_warns(self):
        self.config()
        self.put(".workflow/tasks/OLD/TASK.json", {"id": "OLD", "created_at": stamp(9)})
        self.put(".workflow/tasks/NEW/TASK.json", {"id": "NEW", "created_at": stamp(3)})
        rows = self.rows_now()
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0][0], "WARN")
        self.assertIn("1 task(s) waiting over 7 days (open, or lease expired): OLD (9 days)", rows[0][2])
        self.assertNotIn("NEW", rows[0][2])

    def test_expired_lease_counts_from_the_lease(self):
        self.config()
        self.put(".workflow/tasks/E/TASK.json", {"id": "E", "created_at": stamp(60)})
        self.put(".workflow/tasks/E/CLAIM.json", {"lease_until": stamp(10) + "T00:00:00"})
        self.assertIn("E (10 days)", self.rows_now()[0][2])
        self.put(".workflow/tasks/E/CLAIM.json", {"lease_until": stamp(2) + "T00:00:00"})
        self.assertEqual(self.rows_now()[0][0], "OK")

    def test_without_created_at_the_file_time_is_used(self):
        self.config()
        self.put(".workflow/tasks/M/TASK.json", {"id": "M"})
        old = self.NOW - 12 * DAY
        os.utime(self.path(".workflow/tasks/M/TASK.json"), (old, old))
        self.assertIn("M (12 days)", self.rows_now()[0][2])

    def test_tasks_dir_comes_from_the_config(self):
        self.config(tasks={"dir": "work/jobs"})
        self.put("work/jobs/Z/TASK.json", {"id": "Z", "created_at": stamp(20)})
        self.assertIn("Z (20 days)", self.rows_now()[0][2])


# ---------------------------------------------------------------- kiểm 3: Python and bash

class Runtime(unittest.TestCase):
    @staticmethod
    def found(*names):
        return lambda name: "/bin/" + name if name in names else None

    def test_ok_python_and_bash(self):
        rows = doctor.runtime_rows(which=self.found("python3", "bash"), probe=lambda c: (3, 11), windows=True)
        self.assertEqual(rows, [("OK", "runtime", "hooks start Python 3.11 through python3"),
                                ("OK", "bash", "bash found: the hooks (bash run-hook.sh) can start")])

    def test_red_no_python_warns(self):
        rows = doctor.runtime_rows(which=self.found("bash"), probe=lambda c: (3, 11), windows=False)
        self.assertEqual(rows[0][:2], ("WARN", "runtime"))
        self.assertIn("tried python3, python, py -3", rows[0][2])
        self.assertEqual(len(rows), 1, "bash is checked on Windows only")

    def test_python_too_old_warns(self):
        rows = doctor.runtime_rows(which=self.found("python3", "python"), probe=lambda c: (3, 7), windows=False)
        self.assertEqual(rows[0][0], "WARN")

    def test_store_stub_is_skipped_for_the_next_launcher(self):
        seen = []

        def probe(command):
            seen.append(command)
            return None if command == ["python3"] else (3, 12)
        rows = doctor.runtime_rows(which=self.found("python3", "python"), probe=probe, windows=False)
        self.assertEqual(rows, [("OK", "runtime", "hooks start Python 3.12 through python")])
        self.assertEqual(seen, [["python3"], ["python"]])

    def test_py_launcher_is_called_with_3(self):
        seen = []
        doctor.runtime_rows(which=self.found("py"), probe=lambda c: seen.append(c) or (3, 9), windows=False)
        self.assertEqual(seen, [["py", "-3"]])

    def test_red_windows_without_bash_warns(self):
        rows = doctor.runtime_rows(which=self.found("python"), probe=lambda c: (3, 11), windows=True)
        self.assertEqual(rows[1][:2], ("WARN", "bash"))
        self.assertIn("Git for Windows", rows[1][2])

    def test_launcher_file_from_the_environment(self):
        tmp = tempfile.TemporaryDirectory(prefix=PREFIX)
        MADE.append(tmp.name)
        self.addCleanup(tmp.cleanup)
        exe = os.path.join(tmp.name, "mypython")
        write(exe, "")
        old = os.environ.get("AI_SKILLS_PYTHON")
        os.environ["AI_SKILLS_PYTHON"] = exe
        self.addCleanup(lambda: os.environ.pop("AI_SKILLS_PYTHON", None) if old is None
                        else os.environ.__setitem__("AI_SKILLS_PYTHON", old))
        rows = doctor.runtime_rows(which=self.found(), probe=lambda c: (3, 10), windows=False)
        self.assertEqual(rows, [("OK", "runtime", "hooks start Python 3.10 through $AI_SKILLS_PYTHON")])

    def test_real_probe_answers_for_this_python(self):
        self.assertGreaterEqual(doctor.python_version([sys.executable]), (3, 8))
        self.assertIsNone(doctor.python_version(["qk-no-such-program"]))


# ---------------------------------------------------------------- kiểm 4: marketplace path

class MarketPath(Base):
    def market_settings(self, path, source="directory"):
        self.settings({"extraKnownMarketplaces": {"qkit": {"source": {"source": source, "path": path}}}})

    def test_ok_when_the_path_exists(self):
        os.makedirs(os.path.join(self.base, "qkit"))
        self.market_settings(os.path.join(self.base, "qkit"))
        self.assertEqual(self.rows("mkt-path"), ["OK   mkt-path  1 marketplace path(s) exist"])

    def test_ok_when_no_marketplace_has_a_path(self):
        self.settings({"extraKnownMarketplaces": {"qkit": {"source": {"source": "github", "repo": "qkit-owner/qkit"}}}})
        self.assertEqual(self.rows("mkt-path"),
                         ["OK   mkt-path  no directory / file marketplace in the settings files"])

    def test_red_missing_path_warns_with_the_file(self):
        self.market_settings(os.path.join(self.base, "gone", "qkit"))
        line = self.rows("mkt-path")[0]
        self.assertTrue(line.startswith("WARN mkt-path  marketplace path not found on this machine: qkit -> "), line)
        self.assertIn("(.claude/settings.json)", line)
        self.assertIn("--way folder", line)

    def test_relative_path_is_read_from_the_project(self):
        os.makedirs(os.path.join(self.project, "vendor", "qkit"))
        self.market_settings("vendor/qkit")
        self.assertTrue(self.rows("mkt-path")[0].startswith("OK "))
        self.market_settings("vendor/missing")
        self.assertTrue(self.rows("mkt-path")[0].startswith("WARN "))

    def test_home_settings_are_read_too(self):
        write(os.path.join(self.home, "settings.json"), json.dumps({"extraKnownMarketplaces": {
            "qkit": {"source": {"source": "file", "path": os.path.join(self.base, "nope.json")}}}}))
        self.assertIn("qkit -> ", self.rows("mkt-path")[0])


# ---------------------------------------------------------------- qkb_command

class QkbCommand(Base):
    @staticmethod
    def found(*names):
        return lambda name: "/bin/" + name if name in names else None

    def test_ok_when_the_launcher_runs_and_the_script_exists(self):
        self.put(".qkb/engine/scripts/qkb.py", "")
        self.put("kb.config.json", {"qkb_command": "python3 -E -s -B .qkb/engine/scripts/qkb.py"})
        rows = doctor.qkb_rows(self.project, which=self.found("python3"), probe=lambda c: (3, 11))
        self.assertEqual(rows, [("OK", "qkb-cmd", "qkb_command starts here: python3 -E -s -B .qkb/engine/scripts/qkb.py")])

    def test_red_python_name_missing_on_this_machine_warns(self):
        """K-6 side: 3.1.0 wrote `python` on a machine that has only python3 (Linux, cloud)."""
        self.put(".qkb/engine/scripts/qkb.py", "")
        self.put("kb.config.json", {"qkb_command": "python -E -s -B .qkb/engine/scripts/qkb.py"})
        rows = doctor.qkb_rows(self.project, which=self.found("python3"), probe=lambda c: (3, 11))
        self.assertEqual(rows[0][:2], ("WARN", "qkb-cmd"))
        self.assertIn("'python' does not start here", rows[0][2])
        self.assertIn("python3", rows[0][2])

    def test_store_stub_counts_as_not_starting(self):
        self.put(".qkb/engine/scripts/qkb.py", "")
        self.put("kb.config.json", {"qkb_command": "python .qkb/engine/scripts/qkb.py"})
        rows = doctor.qkb_rows(self.project, which=self.found("python"), probe=lambda c: None)
        self.assertEqual(rows[0][0], "WARN")

    def test_red_engine_script_missing_warns(self):
        self.put("kb.config.json", {"qkb_command": "python3 .qkb/engine/scripts/qkb.py"})
        rows = doctor.qkb_rows(self.project, which=self.found("python3"), probe=lambda c: (3, 11))
        self.assertEqual(rows[0][0], "WARN")
        self.assertIn("the engine script .qkb/engine/scripts/qkb.py is missing", rows[0][2])

    def test_py_launcher_with_3_is_probed_as_py_3(self):
        self.put(".qkb/engine/scripts/qkb.py", "")
        self.put("kb.config.json", {"qkb_command": "py -3 -E .qkb/engine/scripts/qkb.py"})
        seen = []
        rows = doctor.qkb_rows(self.project, which=self.found("py"), probe=lambda c: seen.append(c) or (3, 12))
        self.assertEqual(rows[0][0], "OK")
        self.assertEqual(seen, [["py", "-3"]])

    def test_no_config_or_no_command_no_row(self):
        self.assertEqual(self.rows("qkb-cmd"), [])
        self.put("kb.config.json", {"mode": "solo"})
        self.assertEqual(self.rows("qkb-cmd"), [])

    def test_through_the_command_line(self):
        self.put(".qkb/engine/scripts/qkb.py", "")
        self.put("kb.config.json", {"qkb_command": "qk-no-such-python .qkb/engine/scripts/qkb.py"})
        line = self.rows("qkb-cmd")[0]
        self.assertTrue(line.startswith("WARN qkb-cmd   qkb_command in kb.config.json: 'qk-no-such-python' does not start"))


if __name__ == "__main__":
    unittest.main()
