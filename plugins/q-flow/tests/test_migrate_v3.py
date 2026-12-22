"""test_migrate_v3.py - flow config schema 1 / 2 -> 3 (Q Kit 4.0.0): setup/migrate_v3.map_v3 on sample configs of
2.2.0 (schema 1), 2.3.1, 3.0.1 and 3.1.0 (schema 2), checked key by key against the move table (DESIGN table 5),
and setup/install.py --migrate-only: dry run writes nothing, --apply keeps a byte-for-byte backup, the backup copied
back gives the old file again, a second run has nothing to change, bad input exits 1 without writing, no config
file exits 0.

Run: python -I -B tests/test_migrate_v3.py   (or tests/run_tests.py).
Red proof: set QK_P22_INSTALL to an older setup/install.py (3.1.0 has no --migrate-only) and the CLI cases fail.
"""
import copy
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "setup"))
sys.path.insert(0, os.path.join(ROOT, "lib"))

import migrate_v3  # noqa: E402

INSTALL = os.environ.get("QK_P22_INSTALL") or os.path.join(ROOT, "setup", "install.py")
CONFIG = ".workflow/workflow.config.json"

ROLES_231 = {
    "LEAD": {"session_title": "Lead", "session_id": "", "model": "Opus - high", "writes": ["lead/", "docs/process/STATUS.md"]},
    "BUILD_M": {"session_title": "Build 2", "session_id": "s-1", "model": "Opus - medium", "writes": ["<task>/out/_m/<part>/"]},
}
TEAM_231 = {
    "roles": ROLES_231,
    "session_map_file": ".workflow/sessions.local.json",
    "shared_paths": ["docs/process/"],
    "shared_paths_except": ["docs/process/STATUS.md"],
    "report": {"batch_minute": 30, "from": "09:30", "to": "17:30", "max_waiting_items": 4},
    "sprint": {"length_days": 5, "report_day": "Friday"},
    "docs": {"publish_windows": ["12:00", "17:30"]},
    "stale": {"sent_minutes": 30, "accepted_hours": 3},
    "limits": {"start_file_kb": 12, "rules_file_kb": 20},
    "policy_file": "docs/process/POLICY.md",
}
BASE_2 = {
    "schema": 2, "mode": "team", "language": "vi", "approver": "SAMPLE-APPROVER", "project_name": "demo",
    "paths": {"cards": "docs/cards", "scripts": ".workflow/scripts", "process_log": ".workflow/log"},
    "context": {"enabled": True, "warn_tokens": 250000},
    "models": {"table": {"opus": "SAMPLE-model"}},
    "integrations": {"writing_style_skill": "auto", "kb": "auto"},
}


def sample(version):
    """A config as written by the installer of that version (sample values)."""
    if version == "2.2.0":                            # schema 1: team keys at the top level
        return {"schema": 1, "project_name": "demo", "owner_name": "SAMPLE owner",
                "writing_style_skill": "q-writing-style",
                "roles": {"LEAD": {"session_title": "Lead", "writes": ["lead/"]}},
                "report": {"batch_minute": 30, "max_waiting_items": 5},
                "sprint": {"length_days": 5}, "stale": {"sent_minutes": 30, "accepted_hours": 2},
                "paths": {"cards": "docs/cards", "scripts": "scripts/process", "process_log": "process-log"},
                "protected_paths": ["AGENTS.md", "scripts/process/"]}
    data = copy.deepcopy(BASE_2)
    data["team"] = copy.deepcopy(TEAM_231)
    if version in ("3.0.1", "3.1.0"):
        data["team"]["steplog"] = {"purge_enabled": True, "purge_days": 60}
    if version == "3.1.0":
        data["donewatch"] = {"enabled": True}
        data["SAMPLE_custom"] = {"x": 1}              # a key no version knows: kept, listed as unknown
        data["team"]["docs"]["SAMPLE_extra"] = "kept"
    return data


def sha(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


class MapV3(unittest.TestCase):
    """map_v3 alone (schema 2 -> 3), DESIGN table 5 row by row."""

    def check_schema2(self, version):
        data = sample(version)
        moved, dropped, unknown = migrate_v3.map_v3(data)
        old = dict((m[0], m[1]) for m in moved)
        gone = set(d[0] for d in dropped)
        self.assertEqual(data["schema"], 3)
        self.assertEqual(data["mode"], "multi")                                   # mode team -> multi
        self.assertNotIn("models", data)
        self.assertIn("models", gone)                                             # models.* dropped
        self.assertEqual(data["write_set_templates"], {"lead": ["lead/", "docs/process/STATUS.md"],
                                                       "build_m": ["<task>/out/_m/<part>/"]})
        for role in ROLES_231:
            for sub in ("session_title", "session_id", "model"):
                self.assertIn("team.roles.%s.%s" % (role, sub), gone)
        for key in ("team.session_map_file", "team.sprint", "team.stale.sent_minutes", "team.report.batch_minute",
                    "team.report.from", "team.report.to", "team.docs.publish_windows"):
            self.assertIn(key, gone)
        self.assertEqual(data["tasks"], {"lease_minutes": 180})                   # 3 h x 60
        self.assertEqual(old["team.stale.accepted_hours"], "tasks.lease_minutes")
        self.assertEqual(data["report"], {"max_waiting_items": 4})
        self.assertEqual(data["limits"], {"start_file_kb": 12, "rules_file_kb": 20})
        self.assertEqual(data["policy_file"], "docs/process/POLICY.md")
        self.assertEqual(data["shared_paths"], ["docs/process/"])
        self.assertEqual(data["shared_paths_except"], ["docs/process/STATUS.md"])
        self.assertEqual(data["context"]["warn_tokens"], 250000, "other values untouched")
        return data, unknown

    def test_231(self):
        data, unknown = self.check_schema2("2.3.1")
        self.assertNotIn("team", data)
        self.assertNotIn("steplog", data)
        self.assertEqual(unknown, [])

    def test_301_steplog_moves_up(self):
        data, unknown = self.check_schema2("3.0.1")
        self.assertEqual(data["steplog"], {"purge_enabled": True, "purge_days": 60})
        self.assertNotIn("team", data)
        self.assertEqual(unknown, [])

    def test_310_donewatch_kept_unknown_kept(self):
        data, unknown = self.check_schema2("3.1.0")
        self.assertEqual(data["donewatch"], {"enabled": True})
        self.assertEqual(data["SAMPLE_custom"], {"x": 1})
        self.assertEqual(data["team"], {"docs": {"SAMPLE_extra": "kept"}})
        self.assertEqual(unknown, ["team.docs", "SAMPLE_custom"])

    def test_value_at_new_place_wins(self):
        data = sample("3.1.0")
        data["report"] = {"max_waiting_items": 9}
        _moved, dropped, _unknown = migrate_v3.map_v3(data)
        self.assertEqual(data["report"], {"max_waiting_items": 9})
        self.assertIn(("team.report.max_waiting_items", "4"), dropped)

    def test_schema3_is_unchanged(self):
        data = sample("3.1.0")
        migrate_v3.map_v3(data)
        again = copy.deepcopy(data)
        moved, dropped, unknown = migrate_v3.map_v3(again)
        self.assertEqual((again, moved, dropped), (data, [], []))
        self.assertEqual(unknown, ["team.docs", "SAMPLE_custom"])

    def test_norm_mode(self):
        self.assertEqual([migrate_v3.norm_mode(m) for m in ("solo", "multi", "team", "SAMPLE", None)],
                         ["solo", "multi", "multi", None, None])


class MigrateOnly(unittest.TestCase):
    """setup/install.py --migrate-only on a temporary project."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix="qk-p22-")
        self.target = os.path.join(self._tmp.name, "project")
        os.makedirs(os.path.join(self.target, ".workflow"))
        self.cfg = os.path.join(self.target, *CONFIG.split("/"))

    def tearDown(self):
        self._tmp.cleanup()

    def run_cli(self, *args):
        cmd = [sys.executable, "-I", "-B", INSTALL, "--target", self.target, "--migrate-only"] + list(args)
        proc = subprocess.run(cmd, capture_output=True, timeout=120)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def write_cfg(self, data):
        text = data if isinstance(data, str) else json.dumps(data, ensure_ascii=False, indent=4) + "\n"
        with open(self.cfg, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        return sha(self.cfg)

    def read_cfg(self):
        with open(self.cfg, encoding="utf-8") as handle:
            return json.load(handle)

    def check_version(self, version):
        before = self.write_cfg(sample(version))
        code, out = self.run_cli()                                                # dry run
        self.assertEqual(code, 0, out)
        self.assertIn("dry run", out.splitlines()[-1])
        self.assertEqual(sha(self.cfg), before, "dry run writes nothing")
        backup = os.path.join(self._tmp.name, "bk")
        code, out = self.run_cli("--apply", "--backup-dir", backup)
        self.assertEqual(code, 0, out)
        last = out.splitlines()[-1]
        self.assertTrue(last.startswith("migrate-only: OK - schema %s -> 3" % sample(version)["schema"]), last)
        self.assertIn("dropped team.", out)
        copy_path = os.path.join(backup, "workflow.config.json")
        self.assertEqual(sha(copy_path), before, "backup is byte for byte")
        cfg = self.read_cfg()
        self.assertEqual((cfg["schema"], cfg["mode"]), (3, "multi"))
        for key in ("tasks", "tiers", "autonomy", "report", "limits", "write_set_templates", "api", "environment"):
            self.assertIn(key, cfg)
        self.assertNotIn("models", cfg)
        self.assertEqual(cfg["api"]["key_env"], "ANTHROPIC_API_KEY")
        code, out = self.run_cli("--apply")                                       # second run
        self.assertEqual(code, 0, out)
        self.assertIn("nothing to change", out.splitlines()[-1])
        shutil.copyfile(copy_path, self.cfg)                                      # roll back
        self.assertEqual(sha(self.cfg), before, "rollback gives the old file byte for byte")
        return cfg, out

    def test_220_schema1(self):
        cfg, _out = self.check_version("2.2.0")
        self.assertEqual(cfg["approver"], "SAMPLE owner")
        self.assertEqual(cfg["integrations"]["writing_style_skill"], "writing-style")
        self.assertEqual(cfg["write_set_templates"], {"lead": ["lead/"]})
        self.assertEqual(cfg["report"]["max_waiting_items"], 5)
        self.assertEqual(cfg["tasks"]["lease_minutes"], 120)                      # 2 h x 60
        self.assertEqual(cfg["paths"]["scripts"], ".workflow/scripts")
        self.assertNotIn("team", cfg)

    def test_231(self):
        cfg, _out = self.check_version("2.3.1")
        self.assertEqual(cfg["tasks"]["lease_minutes"], 180)
        self.assertEqual(cfg["tasks"]["max_active_per_worker"], 1, "missing schema 3 keys added")
        self.assertNotIn("team", cfg)

    def test_301(self):
        cfg, _out = self.check_version("3.0.1")
        self.assertEqual(cfg["steplog"]["purge_days"], 60)

    def test_310_unknown_warned_and_kept(self):
        cfg, out = self.check_version("3.1.0")
        self.assertTrue(cfg["donewatch"]["enabled"])
        self.assertEqual(cfg["SAMPLE_custom"], {"x": 1})
        self.assertIn("WARN unknown key SAMPLE_custom", out)

    def test_json_output(self):
        self.write_cfg(sample("3.1.0"))
        code, out = self.run_cli("--json")
        self.assertEqual(code, 0, out)
        data = json.loads(out.strip().splitlines()[-1])
        self.assertEqual((data["status"], data["from_schema"], data["to_schema"], data["applied"]), ("ok", 2, 3, False))
        self.assertIn("team.sprint", [d[0] for d in data["dropped"]])

    def test_refused_inputs_write_nothing(self):
        for text in ("{not json", json.dumps({"schema": 9}) + "\n", json.dumps(dict(BASE_2, mode="SAMPLE")) + "\n"):
            before = self.write_cfg(text)
            code, out = self.run_cli("--apply")
            self.assertEqual(code, 1, out)
            self.assertIn("REFUSED", out)
            self.assertEqual(sha(self.cfg), before)
            self.assertFalse(os.path.exists(os.path.join(self.target, ".workflow", "backup")))

    def test_no_config_file(self):
        code, out = self.run_cli("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("nothing to change", out)
        self.assertFalse(os.path.exists(self.cfg))


if __name__ == "__main__":
    unittest.main()
