"""tools/package.py --portable: one bundle qkit-v<version>-portable.zip (embeddable Python + plugin zips +
install-all.cmd); refusals first.

The embeddable zip here is a small fake one (names only); the start of python.exe (Windows) is replaced by a stub,
so these tests run on every OS. The real package is checked by hand (see the README of the repository)."""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import unittest
import zipfile

import helpers

GOOD = {"python.exe": b"MZ exe", "python312.dll": b"MZ dll", "python312._pth": b"python312.zip\r\n.\r\n",
        "python312.zip": b"PK stdlib", "sqlite3.dll": b"MZ sqlite", "_sqlite3.pyd": b"MZ pyd",
        "LICENSE.txt": b"license"}


def load_tool():
    spec = importlib.util.spec_from_file_location("package_tool_portable", os.path.join(helpers.TOOLS, "package.py"))
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class Portable(unittest.TestCase):
    def setUp(self):
        self.root = helpers.copy_repo(self)
        for name in ("q-kb", "q-write"):
            code, out = helpers.run_tool("build_manifest.py", "--write", "--root", self.root, "--plugin", name, "-q")
            self.assertEqual(code, 0, out)
        self.tmp = helpers.temp_dir(self)
        self.out = os.path.join(self.tmp, "dist")
        self.tool = load_tool()
        self.tool.probe_embed = lambda entries: {"python": "3.12.10", "sqlite": "3.49.1"}

    def embed(self, entries=None, name="python-3.12.10-embed-amd64.zip"):
        path = os.path.join(self.tmp, name)
        with zipfile.ZipFile(path, "w") as archive:
            for n, data in sorted((GOOD if entries is None else entries).items()):
                archive.writestr(n, data)
        with open(path, "rb") as handle:
            return path, hashlib.sha256(handle.read()).hexdigest()

    def run_main(self, *args):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = self.tool.main(["--root", self.root, "--out", self.out, "--plugin", "q-kb",
                                   "--plugin", "q-write"] + list(args))
        return code, buf.getvalue()

    def version(self, name):
        with open(os.path.join(self.root, "plugins", name, "MANIFEST.json"), encoding="utf-8") as handle:
            return json.load(handle)["version"]

    def bundle_name(self):
        return "qkit-v%s-portable" % self.version("q-kb")

    def test_bundle_has_python_plugin_zips_and_launcher(self):
        path, sha = self.embed()
        code, out = self.run_main("--portable", path, "--portable-sha256", sha)
        self.assertEqual(code, 0, out)
        prefix = self.bundle_name() + "/"
        singles = ["%s-v%s.zip" % (n, self.version(n)) for n in ("q-kb", "q-write")]
        with zipfile.ZipFile(os.path.join(self.out, prefix[:-1] + ".zip")) as archive:
            inside = set(archive.namelist())
            for n, data in GOOD.items():
                self.assertEqual(archive.read(prefix + "python/" + n), data, n)
            for name in singles:
                with open(os.path.join(self.out, name), "rb") as handle:
                    self.assertEqual(archive.read(prefix + name), handle.read(), "same bytes as the single zip")
            sums = archive.read(prefix + "SHA256SUMS.txt").decode("utf-8").splitlines()
            self.assertEqual(sorted(line.split()[1] for line in sums), sorted(singles))
            cmd = archive.read(prefix + "install-all.cmd").decode("ascii")
            self.assertIn('"%~dp0python\\python.exe" -I -B "%~dp0install_all.py" %*', cmd)
            self.assertIn("if not defined AI_SKILLS_PYTHON", cmd)
            with open(os.path.join(self.root, "tools", "portable", "install_all.py"), "rb") as handle:
                self.assertEqual(archive.read(prefix + "install_all.py"), handle.read())
            text = archive.read(prefix + "PORTABLE.txt").decode("utf-8")
            notices = archive.read(prefix + "THIRD-PARTY-NOTICES.txt").decode("utf-8")
            self.assertFalse(any(n.endswith("-portable.zip") for n in inside), "no per-plugin -portable zip inside")
        for t in (text, notices):
            self.assertIn(sha, t)
            self.assertIn("3.12.10", t)
        self.assertIn("python/LICENSE.txt", notices)
        self.assertIn("PSF", notices)
        # no per-plugin -portable zip any more; SHA256SUMS.txt lists the 2 plugin zips + the bundle
        self.assertEqual(sorted(n for n in os.listdir(self.out) if n.endswith(".zip")),
                         sorted(singles + [prefix[:-1] + ".zip"]))
        with open(os.path.join(self.out, "SHA256SUMS.txt"), encoding="utf-8") as handle:
            self.assertEqual(len(handle.read().splitlines()), 3)

    def test_plain_zips_do_not_change_with_portable(self):
        path, sha = self.embed()
        self.assertEqual(self.run_main()[0], 0)
        name = "q-kb-v%s.zip" % self.version("q-kb")
        with open(os.path.join(self.out, name), "rb") as handle:
            plain = handle.read()
        self.assertEqual(self.run_main("--portable", path, "--portable-sha256", sha)[0], 0)
        with open(os.path.join(self.out, name), "rb") as handle:
            self.assertEqual(handle.read(), plain)

    def test_second_run_gives_the_same_bytes(self):
        path, sha = self.embed()
        self.assertEqual(self.run_main("--portable", path, "--portable-sha256", sha)[0], 0)
        name = self.bundle_name() + ".zip"
        with open(os.path.join(self.out, name), "rb") as handle:
            first = handle.read()
        self.assertEqual(self.run_main("--portable", path, "--portable-sha256", sha)[0], 0)
        with open(os.path.join(self.out, name), "rb") as handle:
            self.assertEqual(handle.read(), first)

    def test_red_install_all_missing_refused(self):
        os.remove(os.path.join(self.root, "tools", "portable", "install_all.py"))
        self.assert_refused(None, "install_all.py missing")

    def assert_refused(self, entries, expect, sha=None):
        path, real = self.embed(entries)
        code, out = self.run_main("--portable", path, "--portable-sha256", sha or real)
        self.assertEqual(code, 1, out)
        self.assertIn(expect, out)
        self.assertFalse(os.path.exists(self.out), "nothing may be written on a refusal")

    def test_red_wrong_sha256_refused(self):
        self.assert_refused(None, "not the --portable-sha256 value", sha="0" * 64)

    def test_red_missing_sqlite_refused(self):
        entries = dict(GOOD)
        del entries["_sqlite3.pyd"]
        self.assert_refused(entries, "_sqlite3.pyd missing")

    def test_red_old_python_refused(self):
        entries = dict((n.replace("312", "39"), d) for n, d in GOOD.items())
        self.assert_refused(entries, "Python 3.9 is too old")

    def test_red_unsafe_name_refused(self):
        entries = dict(GOOD)
        entries["../evil.txt"] = b"x"
        self.assert_refused(entries, "unsafe name")

    def test_red_forbidden_file_refused(self):
        entries = dict(GOOD)
        entries["secret.pem"] = b"x"
        self.assert_refused(entries, "forbidden file")

    def test_red_python_without_fts5_refused(self):
        if os.name != "nt":
            self.skipTest("python.exe starts only on Windows; elsewhere the check is skipped and said so")
        self.tool.probe_embed = lambda entries: {"error": "python.exe of the embeddable zip has no SQLite FTS5 (exit 1)"}
        self.assert_refused(None, "no SQLite FTS5")

    def test_sha256_without_portable_is_a_usage_error(self):
        code, out = self.run_main("--portable-sha256", "0" * 64)
        self.assertEqual(code, 2, out)


class BundleTexts(unittest.TestCase):
    """The texts package.py writes into the bundle (install-all.cmd, PORTABLE.txt, THIRD-PARTY-NOTICES.txt) use the
    plugin names of 3.x (q-kb, q-flow, q-write ...), never the 2.x names."""
    OLD_NAME = r"(?<![\w.-])(kb|flow|design|review|code|writing-style)(?![\w-])"

    def test_no_old_plugin_name_in_the_bundle_texts(self):
        import re
        tool = load_tool()
        for label, text in (("BUNDLE_CMD", tool.BUNDLE_CMD), ("BUNDLE_TXT", tool.BUNDLE_TXT), ("NOTICES_TXT", tool.NOTICES_TXT)):
            found = [m.group(0) for m in re.finditer(self.OLD_NAME, text)]
            self.assertEqual(found, [], "%s still names an old plugin: %s" % (label, found))
        self.assertIn("q-kb q-flow", tool.BUNDLE_TXT)
        self.assertIn("q-flow --mode team", tool.BUNDLE_TXT)
        self.assertIn("q-write has no installer", tool.BUNDLE_TXT)

    def test_notices_name_third_party_files_and_the_go_library(self):
        tool = load_tool()
        self.assertIn("THIRD-PARTY-NOTICES.md of that zip", tool.NOTICES_TXT)
        self.assertIn("go/bin/q.exe", tool.NOTICES_TXT)
        self.assertIn("Go standard library", tool.NOTICES_TXT)
        self.assertIn("BSD", tool.NOTICES_TXT)


if __name__ == "__main__":
    unittest.main()
