"""Tests of shared/aiskills/config.py and i18n.py, and completeness of every string table in the repository."""
import datetime
import json
import os
import unittest

import helpers
from aiskills import config, i18n


class ConfigLoad(unittest.TestCase):
    def setUp(self):
        self.project = helpers.temp_dir(self)

    def put(self, rel, data):
        helpers.write(os.path.join(self.project, *rel.split("/")),
                      data if isinstance(data, str) else json.dumps(data))

    def test_defaults(self):
        cfg = config.load(self.project)
        self.assertEqual((cfg["mode"], cfg["language"], cfg["approver"]), ("solo", "auto", "user"))
        self.assertEqual(cfg.sources["mode"], "default")

    def test_order_plugin_then_common_then_default(self):
        self.put(".qkit.json", {"mode": "team", "language": "en"})
        self.put(".pk/config.json", {"language": "ja"})
        cfg = config.load(self.project, plugin_file=".pk/config.json")
        self.assertEqual(cfg["language"], "ja")
        self.assertEqual(cfg["mode"], "team")
        self.assertEqual(cfg["approver"], "user")
        self.assertEqual(cfg.sources["language"], "plugin")
        self.assertEqual(cfg.sources["mode"], "common")

    def test_old_common_file_is_read_until_the_new_one_exists(self):
        self.put(".ai-skills.json", {"mode": "team"})
        self.assertEqual(config.load(self.project)["mode"], "team")
        self.put(".qkit.json", {"language": "en"})
        self.assertEqual(config.load(self.project)["mode"], "solo")

    def test_invalid_value_warns_and_falls_through(self):
        self.put(".qkit.json", {"mode": "crowd", "language": "en"})
        cfg = config.load(self.project)
        self.assertEqual(cfg["mode"], "solo")
        self.assertEqual(cfg["language"], "en")
        self.assertTrue(cfg.warnings)

    def test_broken_json_warns(self):
        self.put(".qkit.json", "{oops")
        cfg = config.load(self.project)
        self.assertEqual(cfg["mode"], "solo")
        self.assertTrue(cfg.warnings)

    def test_legacy_key_is_read_and_logged(self):
        self.put(".pk/config.json", {"lang": "en"})
        cfg = config.load(self.project, plugin_file=".pk/config.json", legacy_keys={"lang": "language"})
        self.assertEqual(cfg["language"], "en")
        self.assertTrue(cfg.legacy)
        state = os.path.join(self.project, ".pk")
        config.log_legacy(state, cfg, now=datetime.datetime(2026, 1, 1))
        self.assertIn("old key lang read as language", helpers.read(os.path.join(state, "legacy-keys.log")))

    def test_detect_language(self):
        self.assertEqual(config.detect_language("Tóm tắt tài liệu này giúp tôi"), "vi")
        self.assertEqual(config.detect_language("この資料を要約してください"), "ja")
        self.assertEqual(config.detect_language("Summarise this document"), "en")
        self.assertEqual(config.resolve_language("auto", ""), "vi")
        self.assertEqual(config.resolve_language("en", "Tóm tắt"), "en")


class Strings(unittest.TestCase):
    def setUp(self):
        self.a = helpers.temp_dir(self)
        self.b = helpers.temp_dir(self)
        helpers.write(os.path.join(self.a, "vi.json"), json.dumps({"k1": "một", "k2": "hai {n}"}))
        helpers.write(os.path.join(self.a, "en.json"), json.dumps({"k1": "one"}))
        helpers.write(os.path.join(self.a, "ja.json"), json.dumps({"k3": "三"}))
        helpers.write(os.path.join(self.b, "en.json"), json.dumps({"k4": "four"}))

    def test_fallback_vi_en_ja(self):
        self.assertEqual(i18n.order("ja"), ["ja", "vi", "en"])
        self.assertEqual(i18n.order("en"), ["en", "vi", "ja"])
        s = i18n.Strings([self.a, self.b], "en")
        self.assertEqual(s.lookup("k1"), ("one", "en"))
        self.assertEqual(s.lookup("k2"), ("hai {n}", "vi"))
        self.assertEqual(s.lookup("k3"), ("三", "ja"))
        self.assertEqual(s.lookup("k4"), ("four", "en"))
        self.assertEqual(s.t("k2", n=2), "hai 2")
        self.assertEqual(s.t("missing"), "missing")

    def test_missing_keys_reported(self):
        # a key of any table must be in vi and en (ja may lag behind)
        self.assertEqual(i18n.missing_keys(self.a), {"vi": ["k3"], "en": ["k2", "k3"]})


def string_folders():
    """Every i18n/ folder in the repository (shared core, plugins, sample plugin), copies excluded."""
    out = []
    for base, dirs, _files in os.walk(helpers.ROOT):
        dirs[:] = [d for d in dirs if d not in ("__pycache__", ".git", "lib", "target")]
        if os.path.basename(base) == "i18n" and os.path.isfile(os.path.join(base, "vi.json")):
            out.append(base)
    return out


class TablesComplete(unittest.TestCase):
    def test_folders_found(self):
        self.assertTrue(any(f.endswith(os.path.join("aiskills", "i18n")) for f in string_folders()))

    def test_vi_and_en_complete(self):
        for folder in string_folders():
            with self.subTest(folder=os.path.relpath(folder, helpers.ROOT)):
                self.assertEqual(i18n.missing_keys(folder), {"vi": [], "en": []})
                self.assertEqual(i18n.field_mismatch(folder), [])


if __name__ == "__main__":
    unittest.main()
