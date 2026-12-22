"""tools/package.py: one zip per plugin, SHA256SUMS.txt, byte-identical runs, refusals before anything is written."""
import hashlib
import importlib.util
import json
import os
import unittest
import zipfile

import helpers


def plugins(root):
    pdir = os.path.join(root, "plugins")
    return sorted(n for n in os.listdir(pdir) if os.path.isdir(os.path.join(pdir, n)))


def manifest(root, name):
    with open(os.path.join(root, "plugins", name, "MANIFEST.json"), encoding="utf-8") as handle:
        return json.load(handle)


def digest(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


class Package(unittest.TestCase):
    def setUp(self):
        self.root = helpers.copy_repo(self)
        self.out = os.path.join(helpers.temp_dir(self), "dist")

    def run_package(self, *extra, out=None):
        return helpers.run_tool("package.py", "--root", self.root, "--out", out or self.out, *extra)

    def test_one_zip_per_plugin_with_its_manifest_files_under_one_folder(self):
        code, out = self.run_package()
        self.assertEqual(code, 0, out)
        names = plugins(self.root)
        zips = sorted(n for n in os.listdir(self.out) if n.endswith(".zip"))
        expected = sorted("%s-v%s.zip" % (n, manifest(self.root, n)["version"]) for n in names)
        self.assertEqual(zips, expected)
        for n in names:
            m = manifest(self.root, n)
            prefix = "%s-v%s/" % (n, m["version"])
            with zipfile.ZipFile(os.path.join(self.out, prefix[:-1] + ".zip")) as archive:
                inside = sorted(archive.namelist())
                self.assertEqual(inside, sorted(prefix + rel for rel in list(m["files"]) + ["MANIFEST.json", "LICENSE"]), n)
                self.assertIn(prefix + ".claude-plugin/plugin.json", inside)
                for rel, meta in m["files"].items():
                    self.assertEqual(hashlib.sha256(archive.read(prefix + rel)).hexdigest(), meta["sha256"], rel)

    def test_every_plugin_zip_carries_the_repository_licence(self):
        code, out = self.run_package()
        self.assertEqual(code, 0, out)
        with open(os.path.join(self.root, "LICENSE"), "rb") as handle:
            licence = handle.read()
        for n in plugins(self.root):
            prefix = "%s-v%s" % (n, manifest(self.root, n)["version"])
            with zipfile.ZipFile(os.path.join(self.out, prefix + ".zip")) as archive:
                self.assertEqual(archive.read(prefix + "/LICENSE"), licence, n)

    def test_repository_without_licence_is_refused(self):
        os.remove(os.path.join(self.root, "LICENSE"))
        code, out = self.run_package()
        self.assertEqual(code, 1, out)
        self.assertIn("LICENSE missing", out)
        self.assertFalse(os.path.isdir(self.out) and os.listdir(self.out))

    def test_sha256sums_lists_every_zip(self):
        code, out = self.run_package()
        self.assertEqual(code, 0, out)
        with open(os.path.join(self.out, "SHA256SUMS.txt"), encoding="utf-8", newline="") as handle:
            lines = handle.read().splitlines()
        zips = sorted(n for n in os.listdir(self.out) if n.endswith(".zip"))
        self.assertEqual(lines, ["%s  %s" % (digest(os.path.join(self.out, z)), z) for z in zips])

    def test_second_run_gives_the_same_bytes(self):
        out2 = os.path.join(helpers.temp_dir(self), "dist2")
        self.assertEqual(self.run_package()[0], 0)
        self.assertEqual(self.run_package(out=out2)[0], 0)
        first = sorted(os.listdir(self.out))
        self.assertEqual(first, sorted(os.listdir(out2)))
        for name in first:
            self.assertEqual(digest(os.path.join(self.out, name)), digest(os.path.join(out2, name)), name)

    def test_all_zips_the_repository_without_git_dist_cache_or_probe(self):
        for extra in (".git/config", "dist/old.zip", ".probe/hook-runs.log", "tools/__pycache__/x.pyc"):
            helpers.write(os.path.join(self.root, *extra.split("/")), "x\n")
        code, out = self.run_package("--all")
        self.assertEqual(code, 0, out)
        version = manifest(self.root, plugins(self.root)[0])["version"]
        with zipfile.ZipFile(os.path.join(self.out, "qkit-v%s.zip" % version)) as archive:
            inside = archive.namelist()
        prefix = "qkit-v%s/" % version
        self.assertIn(prefix + "README.md", inside)
        self.assertIn(prefix + "tools/package.py", inside)
        for page in ("UPGRADE-WITH-CLAUDE.md", "UPGRADE-WITH-CLAUDE.en.md", "tools/install/qkit_setup.py"):
            self.assertIn(prefix + page, inside)           # the upgrade page (both languages) and its script travel in the zip
        for bad in (".git/", "dist/", ".probe/", "__pycache__/"):
            self.assertEqual([n for n in inside if bad in n], [], bad)

    def test_only_the_named_plugin(self):
        name = plugins(self.root)[0]
        code, out = self.run_package("--plugin", name)
        self.assertEqual(code, 0, out)
        self.assertEqual([n for n in os.listdir(self.out) if n.endswith(".zip")],
                         ["%s-v%s.zip" % (name, manifest(self.root, name)["version"])])

    def test_unknown_plugin_is_a_usage_error(self):
        code, out = self.run_package("--plugin", "no-such-plugin")
        self.assertEqual(code, 2, out)
        self.assertFalse(os.path.exists(self.out))


class QExe(unittest.TestCase):
    """--qexe (3.0.1): the Go router build goes into the q-core zip only when its SHA-256 is listed in gorouter.py."""

    def setUp(self):
        self.root = helpers.copy_repo(self)
        self.out = os.path.join(helpers.temp_dir(self), "dist")
        self.exe = os.path.join(helpers.temp_dir(self), "q.exe")
        with open(self.exe, "wb") as handle:
            handle.write(b"stand-in build for the test")
        self.sha = digest(self.exe)

    def list_sha(self):
        """Add the stand-in SHA-256 to QEXE_SHA256 of the copy (and rebuild its MANIFEST.json)."""
        path = os.path.join(self.root, "plugins", "q-core", "lib", "aiskills", "gorouter.py")
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        text = text.replace("QEXE_SHA256 = {\n", 'QEXE_SHA256 = {\n    "%s": "test",\n' % self.sha, 1)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        code, out = helpers.run_tool("build_manifest.py", "--root", self.root, "--write")
        self.assertEqual(code, 0, out)

    def test_unknown_build_is_refused(self):
        code, out = helpers.run_tool("package.py", "--root", self.root, "--out", self.out, "--qexe", self.exe)
        self.assertEqual(code, 1, out)
        self.assertIn("not in QEXE_SHA256", out)
        self.assertFalse(os.path.exists(self.out))

    def test_listed_build_goes_into_the_q_core_zip_and_the_sums(self):
        self.list_sha()
        code, out = helpers.run_tool("package.py", "--root", self.root, "--out", self.out, "--all", "--qexe", self.exe)
        self.assertEqual(code, 0, out)
        version = manifest(self.root, "q-core")["version"]
        prefix = "q-core-v%s" % version
        with zipfile.ZipFile(os.path.join(self.out, prefix + ".zip")) as archive:
            self.assertEqual(hashlib.sha256(archive.read(prefix + "/go/bin/q.exe")).hexdigest(), self.sha)
        with zipfile.ZipFile(os.path.join(self.out, "qkit-v%s.zip" % version)) as archive:
            self.assertIn("qkit-v%s/plugins/q-core/go/bin/q.exe" % version, archive.namelist())
        other = [n for n in plugins(self.root) if n != "q-core"][0]
        with zipfile.ZipFile(os.path.join(self.out, "%s-v%s.zip" % (other, manifest(self.root, other)["version"]))) as archive:
            self.assertFalse([n for n in archive.namelist() if n.endswith("q.exe")])
        with open(os.path.join(self.out, "SHA256SUMS.txt"), encoding="utf-8") as handle:
            lines = handle.read().splitlines()
        self.assertEqual(lines[-1], "%s  %s/go/bin/q.exe" % (self.sha, prefix))


class Refusals(unittest.TestCase):
    """Each problem stops the run before anything is written; the file content is never printed."""

    VALUE = "ZQXV-not-a-real-value-7731"

    def setUp(self):
        self.root = helpers.copy_repo(self)
        self.out = os.path.join(helpers.temp_dir(self), "dist")
        self.name = plugins(self.root)[0]
        self.folder = os.path.join(self.root, "plugins", self.name)

    def refused(self, needle):
        code, out = helpers.run_tool("package.py", "--root", self.root, "--out", self.out)
        self.assertEqual(code, 1, out)
        self.assertIn(needle, out)
        self.assertIn("nothing written", out)
        self.assertNotIn(self.VALUE, out)
        self.assertFalse(os.path.exists(self.out), "the output folder must not be created")

    def test_forbidden_file_in_a_plugin_is_refused(self):
        helpers.write(os.path.join(self.folder, "setup", ".env"), "TOKEN=%s\n" % self.VALUE)
        self.refused("%s: setup/.env: forbidden file" % self.name)

    def test_private_word_list_file_is_refused(self):
        helpers.write(os.path.join(self.folder, "solo-terms.local.txt"), self.VALUE + "\n")
        self.refused("solo-terms.local.txt: forbidden file")

    def test_file_not_in_the_manifest_is_refused(self):
        helpers.write(os.path.join(self.folder, "docs", "notes.md"), self.VALUE + "\n")
        self.refused("%s: docs/notes.md: not in MANIFEST.json" % self.name)

    def test_file_changed_after_the_manifest_is_refused(self):
        path = os.path.join(self.folder, "README.md")
        with open(path, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(self.VALUE + "\n")
        self.refused("%s: README.md: changed since MANIFEST.json" % self.name)

    def test_file_missing_from_disk_is_refused(self):
        os.remove(os.path.join(self.folder, "README.md"))
        self.refused("%s: README.md: listed in MANIFEST.json but missing" % self.name)

    def test_plugin_without_plugin_json_is_refused(self):
        path = os.path.join(self.folder, "MANIFEST.json")
        data = manifest(self.root, self.name)
        del data["files"][".claude-plugin/plugin.json"]
        helpers.write(path, json.dumps(data, ensure_ascii=False, indent=2) + "\n")
        os.remove(os.path.join(self.folder, ".claude-plugin", "plugin.json"))
        self.refused("%s: .claude-plugin/plugin.json missing or unreadable" % self.name)

    def test_manifest_version_other_than_plugin_json_is_refused(self):
        path = os.path.join(self.folder, "MANIFEST.json")
        data = manifest(self.root, self.name)
        data["version"] = "9.9.9"
        helpers.write(path, json.dumps(data, ensure_ascii=False, indent=2) + "\n")
        self.refused("MANIFEST.json version 9.9.9 differs from plugin.json")

    def test_forbidden_file_elsewhere_in_the_repository_is_refused_with_all(self):
        helpers.write(os.path.join(self.root, "docs", "server.pem"), self.VALUE + "\n")
        code, out = helpers.run_tool("package.py", "--root", self.root, "--out", self.out, "--all")
        self.assertEqual(code, 1, out)
        self.assertIn("repository: docs/server.pem: forbidden file", out)
        self.assertNotIn(self.VALUE, out)
        self.assertFalse(os.path.exists(self.out))


class OutFolder(unittest.TestCase):
    """--out may be inside the repository (left out of --all) or anywhere else, also on another drive."""

    def setUp(self):
        spec = importlib.util.spec_from_file_location("package_tool", os.path.join(helpers.TOOLS, "package.py"))
        self.tool = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.tool)

    def test_out_inside_the_repository_is_left_out(self):
        root = os.path.abspath("repo-x")
        self.assertEqual(self.tool.out_inside(os.path.join(root, "dist", "v2"), root), "dist/v2")

    def test_out_outside_the_repository_is_not_left_out(self):
        root = os.path.abspath("repo-x")
        self.assertIsNone(self.tool.out_inside(os.path.abspath("dist"), root))
        self.assertIsNone(self.tool.out_inside(root, root))

    def test_out_on_another_drive_is_not_an_error(self):
        real = self.tool.os.path.relpath

        def other_drive(path, start=os.curdir):
            raise ValueError("path is on mount 'C:', start on mount 'D:'")
        self.tool.os.path.relpath = other_drive
        try:
            self.assertIsNone(self.tool.out_inside("/other/dist", "/repo"))
        finally:
            self.tool.os.path.relpath = real


if __name__ == "__main__":
    unittest.main()
