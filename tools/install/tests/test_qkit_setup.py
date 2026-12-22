"""Tests of tools/install/qkit_setup.py (standard library unittest; Windows and Linux).

Every case builds sample project folders in a temporary folder (prefix qk-setup-) and runs the installer as a program:
plan -> apply --expect <digest> -> doctor of the installed q-core has no FAIL -> rollback --apply -> the project is
byte for byte as before (the backup folder .qkit-backup/ aside). Sources: fresh, ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0,
2.3.1, 2.4.0, Q Kit 3.0.1, 3.1.0. Red cases: K-2 (--enable q-flow from 2.x), K-3 (child project sharing the parent's
package folder), both ways at once (apply refused without --way), L-1 / L-2 of P5-2a (rollback over folder installs
leaves nothing of the run, else exit 5; plugin way refreshes folder records of q-kb / q-flow). The source repo is a copy of this repository's
plugins with every version set to NEW (the installer refuses to install a version over itself).

  python -I -B tools/install/tests/test_qkit_setup.py [--log <file>] [Class[.test] ...]   (one summary line on stdout)
QKIT_SETUP_PATH=<file> runs another copy of the installer (red proof: tools/install/tests/red_proof.py).
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
TOOL = os.environ.get("QKIT_SETUP_PATH") or os.path.join(REPO, "tools", "install", "qkit_setup.py")
NEW = "4.0.0"
PREFIX = "qk-setup-"
PLUGINS = ("q-core", "q-kb", "q-flow", "q-write", "q-design", "q-review", "q-code", "q-lab", "q-motion",
           "q-research", "q-video")
OLD2_NAMES = {"kb": "q-kb", "flow": "q-flow", "writing-style": "q-write", "design": "q-design", "review": "q-review",
              "code": "q-code"}
SOURCE = None
_ROOT = None


# ---------------------------------------------------------------- helpers

def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def write_json(path, obj):
    write(path, json.dumps(obj, indent=2) + "\n")


def read_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def tree(root, skip=(".qkit-backup",)):
    """{rel: sha256} of every file and 'D' for every empty folder under root, without the skipped top folders."""
    out = {}
    for d, dirs, files in os.walk(root):
        rel = os.path.relpath(d, root).replace(os.sep, "/")
        if rel == ".":
            dirs[:] = [x for x in dirs if x not in skip]
            rel = ""
        dirs[:] = [x for x in dirs if x != "__pycache__"]
        if not dirs and not files and rel:
            out[rel + "/"] = "D"
        for f in files:
            with open(os.path.join(d, f), "rb") as handle:
                out[(rel + "/" if rel else "") + f] = hashlib.sha256(handle.read()).hexdigest()
    return out


def run(args, cwd=None):
    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run([sys.executable, "-B", TOOL] + args, cwd=cwd, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, env=env, timeout=900)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def doctor(target, core_dir):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(core_dir, "lib", "aiskills", "doctor.py"),
                           "--root", target, "--plugin", core_dir], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          timeout=300)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def make_source(root):
    """Copy of this repository's plugins (+ marketplace.json, rename-map.json) with every version set to NEW."""
    src = os.path.join(root, "src")
    for p in PLUGINS:
        shutil.copytree(os.path.join(REPO, "plugins", p), os.path.join(src, "plugins", p),
                        ignore=shutil.ignore_patterns("__pycache__", ".pytest_cache"))
        pj = os.path.join(src, "plugins", p, ".claude-plugin", "plugin.json")
        data = read_json(pj)
        data["version"] = NEW
        write_json(pj, data)
    mp = read_json(os.path.join(REPO, ".claude-plugin", "marketplace.json"))
    mp["metadata"]["version"] = NEW
    write_json(os.path.join(src, ".claude-plugin", "marketplace.json"), mp)
    os.makedirs(os.path.join(src, "shared"))
    shutil.copy2(os.path.join(REPO, "shared", "rename-map.json"), os.path.join(src, "shared", "rename-map.json"))
    # versions changed: MANIFEST.json of every plugin again (folder installers check every file against it)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(REPO, "tools", "build_manifest.py"), "--write",
                           "--root", src, "-q"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    if proc.returncode != 0:
        raise RuntimeError("build_manifest --write: " + proc.stdout.decode("utf-8", "replace")[-300:])
    return src


def common_project(t, schema1=False):
    """Files every sample project has: a user skill, CLAUDE.md, a flow config of the old schema, a user setting."""
    write(os.path.join(t, "CLAUDE.md"), "# sample project\n")
    write(os.path.join(t, ".claude", "skills", "my-skill", "SKILL.md"), "---\nname: my-skill\n---\nuser skill\n")
    cfg = {"schema": 1, "mode": "team", "approval_name": "owner"} if schema1 else {
        "schema": 2, "mode": "team", "team": {"stale": {"accepted_hours": 2, "sent_minutes": 30},
                                              "report": {"max_waiting_items": 4, "batch_minute": 30},
                                              "roles": {"LEAD": {"writes": ["docs/"], "session_title": "x"}}}}
    write_json(os.path.join(t, ".workflow", "workflow.config.json"), cfg)


def project_2x(t, version, keys):
    """ai-skills 2.x: marketplace 'ai-skills' -> an unpacked folder; keys {old name: True/False}."""
    common_project(t, schema1=version in ("2.1.0", "2.2.0", "2.2.1"))
    old = os.path.join(t, "vendor", "ai-skills-v" + version)
    meta = {} if version == "2.1.0" else {"metadata": {"version": version}}
    mp = dict({"name": "ai-skills", "plugins": [{"name": n, "source": "./plugins/" + n} for n in OLD2_NAMES]}, **meta)
    write_json(os.path.join(old, ".claude-plugin", "marketplace.json"), mp)
    for n in OLD2_NAMES:
        write_json(os.path.join(old, "plugins", n, ".claude-plugin", "plugin.json"), {"name": n, "version": version})
    settings = {"model": "opus", "extraKnownMarketplaces": {"ai-skills": {"source": {"source": "directory", "path": old}}},
                "enabledPlugins": dict(("%s@ai-skills" % k, v) for k, v in keys.items())}
    write_json(os.path.join(t, ".claude", "settings.json"), settings)
    write_json(os.path.join(t, ".claude", "ai-skills.auto.json"), {"seen": 1})
    write_json(os.path.join(t, ".ai-skills.json"), {"x": 1})


def project_3x(t, version, enabled=("q-core", "q-kb", "q-write"), root=None):
    """Q Kit 3.0.1 (.claude/ai-skills/v3.0.1, with the 2.x alias) or 3.1.0 (.claude/qkit/v3.1.0), installed by script.
    root: the folder that holds the version folder (a parent project for K-3); settings go to t."""
    root = root or t
    rel = (".claude", "ai-skills", "v3.0.1") if version == "3.0.1" else (".claude", "qkit", "v3.1.0")
    d = os.path.join(root, *rel)
    names = ["q-core", "q-kb", "q-flow", "q-write"]
    write_json(os.path.join(d, ".claude-plugin", "marketplace.json"),
               {"name": "qkit", "metadata": {"version": version},
                "plugins": [{"name": n, "source": "./%s-v%s" % (n, version)} for n in names]})
    for n in names:
        write_json(os.path.join(d, "%s-v%s" % (n, version), ".claude-plugin", "plugin.json"), {"name": n, "version": version})
    write_json(os.path.join(d, "qkit-install.json"), {"schema": 1, "version": version})
    settings = {"extraKnownMarketplaces": {"qkit": {"source": {"source": "directory", "path": d}}},
                "enabledPlugins": dict(("%s@qkit" % n, True) for n in enabled), "permissions": {"allow": ["Bash(ls)"]}}
    if version == "3.0.1" and root == t:
        alias = d + "-alias"
        write_json(os.path.join(alias, ".claude-plugin", "marketplace.json"), {"name": "ai-skills"})
        settings["extraKnownMarketplaces"]["ai-skills"] = {"source": {"source": "directory", "path": alias}}
        settings["enabledPlugins"]["kb@ai-skills"] = True
        write_json(os.path.join(t, ".claude", "ai-skills.auto.json"), {"seen": 1})
    write_json(os.path.join(t, ".claude", "settings.json"), settings)
    if root == t:
        common_project(t)
    return d


def digest_of(out):
    m = re.search(r"digest ([0-9a-f]{12})", out)
    return m.group(1) if m else ""


class Base(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix=PREFIX, dir=_ROOT)
        self.t = os.path.join(self.tmp, "proj")
        os.makedirs(self.t)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def plan(self, *extra, target=None):
        code, out = run(["plan", "--target", target or self.t, "--source", SOURCE, "--router", "python",
                         "--log", os.path.join(self.tmp, "plan.log")] + list(extra))
        return code, out

    def apply(self, *extra, target=None, expect=None):
        args = ["apply", "--target", target or self.t, "--source", SOURCE, "--router", "python"] + list(extra)
        if expect:
            args += ["--expect", expect]
        return run(args)

    def plan_log(self):
        with open(os.path.join(self.tmp, "plan.log"), encoding="utf-8") as handle:
            return handle.read()

    def settings(self, target=None):
        return read_json(os.path.join(target or self.t, ".claude", "settings.json"))

    def new_dir(self, target=None):
        return os.path.join(target or self.t, ".claude", "qkit", "v" + NEW)

    def full_cycle(self, *extra, check=None):
        """plan -> apply --expect -> doctor no FAIL -> rollback --apply -> same bytes. Returns settings after apply."""
        before = tree(self.t)
        code, out = self.plan(*extra)
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before, "plan wrote something")
        self.assertIn("PLAN OK", out)
        code, out = self.apply(*extra, expect=digest_of(out))
        self.assertEqual(code, 0, out)
        self.assertIn("APPLY OK", out)
        s = self.settings()
        self.assertEqual(s["extraKnownMarketplaces"]["qkit"]["source"]["path"], self.new_dir())
        self.assertNotIn("ai-skills", s["extraKnownMarketplaces"])
        self.assertFalse([k for k in s["enabledPlugins"] if k.endswith("@ai-skills")])
        self.assertTrue(s["enabledPlugins"].get("q-core@qkit"))
        core_dir = os.path.join(self.new_dir(), "q-core-v" + NEW)
        code_d, out_d = doctor(self.t, core_dir)
        self.assertEqual(code_d, 0, out_d)
        self.assertNotIn("doctor: FAIL", out_d)
        cfg = os.path.join(self.t, ".workflow", "workflow.config.json")
        if os.path.isfile(cfg):
            self.assertEqual(read_json(cfg).get("schema"), 3)
            self.assertEqual(read_json(cfg).get("mode"), "multi")
        if check:
            check(s)
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before, "rollback is not byte for byte")
        return s


# ---------------------------------------------------------------- cases

class FromVersions(Base):
    def test_fresh(self):
        write(os.path.join(self.t, "CLAUDE.md"), "# p\n")

        def check(s):
            self.assertNotIn("q-video@qkit", s["enabledPlugins"])           # optional stays off
            self.assertTrue(os.path.isdir(os.path.join(self.new_dir(), "q-video-v" + NEW)))
            self.assertFalse(os.path.isdir(os.path.join(self.new_dir(), "q-design-v" + NEW, "skills", "extract")))
            st = read_json(os.path.join(self.new_dir(), "qkit-install.json"))
            self.assertEqual(st["router"]["choice"], "python")
        self.full_cycle(check=check)
        self.assertFalse(os.path.exists(os.path.join(self.t, ".claude")), "created .claude not taken back")

    def _two(self, version):
        project_2x(self.t, version, {"kb": True, "writing-style": False})

        def check(s):
            self.assertTrue(s["enabledPlugins"]["q-kb@qkit"])
            self.assertIs(s["enabledPlugins"]["q-write@qkit"], False)          # off stays off
            self.assertEqual(s["model"], "opus")
            self.assertTrue(os.path.isfile(os.path.join(self.t, ".claude", "qkit.auto.json")))
            self.assertTrue(os.path.isfile(os.path.join(self.t, ".qkit.json")))
            self.assertFalse(os.path.isdir(os.path.join(self.new_dir(), "q-flow-v" + NEW)))   # no key, no --enable
        self.full_cycle(check=check)

    def test_from_210(self):
        self._two("2.1.0")

    def test_from_220(self):
        self._two("2.2.0")

    def test_from_221(self):
        self._two("2.2.1")

    def test_from_230(self):
        self._two("2.3.0")

    def test_from_231(self):
        self._two("2.3.1")

    def test_from_240(self):
        self._two("2.4.0")

    def test_from_301(self):
        old = project_3x(self.t, "3.0.1")
        keep = tree(old)

        def check(s):
            self.assertTrue(s["enabledPlugins"]["q-kb@qkit"])
            self.assertFalse(os.path.isdir(old + "-alias"))                     # alias moved into the backup
            self.assertEqual(tree(old), keep)                                   # v3.0.1 left as it was
            self.assertTrue(os.path.isfile(os.path.join(self.t, ".claude", "qkit.auto.json")))
        self.full_cycle(check=check)

    def test_from_310(self):
        old = project_3x(self.t, "3.1.0")
        keep = tree(old)

        def check(s):
            self.assertEqual(s["permissions"], {"allow": ["Bash(ls)"]})
            self.assertTrue(os.path.isdir(os.path.join(self.new_dir(), "q-flow-v" + NEW)))
            self.assertNotIn("q-flow@qkit", s["enabledPlugins"])               # installed in 3.1.0 but off
            self.assertEqual(tree(old), keep)
        self.full_cycle(check=check)

    def test_already_current(self):
        project_3x(self.t, "3.1.0")
        code, out = self.apply()
        self.assertEqual(code, 0, out)
        code, out = self.plan()
        self.assertEqual(code, 0, out)
        self.assertIn("DA CAI " + NEW, out)


class Refusals(Base):
    def test_old_versions_refused(self):
        for version in ("2.0.1", "3.0.0", "1.0.0"):
            t = os.path.join(self.tmp, "p" + version)
            os.makedirs(t)
            if version == "3.0.0":
                project_3x(t, "3.1.0")
                st = os.path.join(t, ".claude", "qkit", "v3.1.0", "qkit-install.json")
                write_json(st, {"schema": 1, "version": "3.0.0"})
            elif version == "1.0.0":
                write_json(os.path.join(t, ".qkb", "install", "installed.json"), {"version": "1"})
            else:
                project_2x(t, version, {"kb": True})
            before = tree(t)
            code, out = run(["apply", "--target", t, "--source", SOURCE])
            self.assertEqual(code, 1, version + out)
            self.assertIn("DUNG:", out)
            self.assertEqual(tree(t), before, version)

    def test_bad_argument_named(self):
        code, out = run(["plan", "--target", self.t, "--router", "rust"])
        self.assertEqual(code, 2, out)
        self.assertIn("--router", out)

    def test_expect_mismatch(self):
        project_3x(self.t, "3.1.0")
        code, out = self.plan()
        d = digest_of(out)
        write(os.path.join(self.t, ".qkit.json"), "{}\n")      # touched path changes after plan
        write(os.path.join(self.t, ".claude", "ai-skills.auto.json"), "{}\n")
        code, out = self.apply(expect=d)
        self.assertEqual(code, 3, out)
        self.assertFalse(os.path.exists(os.path.join(self.t, ".qkit-backup")))

    def test_rollback_mismatch_exit5(self):
        project_3x(self.t, "3.1.0")
        code, out = self.apply()
        self.assertEqual(code, 0, out)
        stamp = os.listdir(os.path.join(self.t, ".qkit-backup"))[0]
        write(os.path.join(self.t, ".qkit-backup", stamp, "before", ".claude", "settings.json"), "{}\n")
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 5, out)

    def test_claude_plugin_install_refused(self):
        write_json(os.path.join(self.t, ".claude", "settings.json"), {"enabledPlugins": {"q-kb@qkit": True}})
        code, out = self.plan()
        self.assertEqual(code, 1, out)
        self.assertIn("install-cli.ps1", out)


class RedK2(Base):
    """K-2: from 2.x, --enable q-flow installs and turns on a package that had no key."""

    def test_enable_q_flow_from_2x(self):
        project_2x(self.t, "2.3.1", {"kb": True})
        code, out = self.apply("--enable", "q-flow")
        self.assertEqual(code, 0, out)
        s = self.settings()
        self.assertTrue(s["enabledPlugins"].get("q-flow@qkit"))
        self.assertTrue(os.path.isdir(os.path.join(self.new_dir(), "q-flow-v" + NEW)))


class RedK3(Base):
    """K-3: a child project whose marketplace points into the parent's .claude folder is accepted."""

    def test_child_of_parent(self):
        parent = self.t
        project_3x(parent, "3.1.0")
        child = os.path.join(parent, "sub")
        os.makedirs(child)
        project_3x(child, "3.1.0", root=parent)
        before = tree(child)
        code, out = self.plan(target=child)
        self.assertEqual(code, 0, out)
        self.assertIn("du an cha da nhan (K-3): " + parent, self.plan_log())
        # parent not upgraded yet: the child gets its own copy
        code, out = self.apply(target=child)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.settings(child)["extraKnownMarketplaces"]["qkit"]["source"]["path"], self.new_dir(child))
        code, out = run(["rollback", "--target", child, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(child), before)
        # parent first, then the child shares the parent's new folder
        code, out = self.apply(target=parent)
        self.assertEqual(code, 0, out)
        code, out = self.apply(target=child)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.settings(child)["extraKnownMarketplaces"]["qkit"]["source"]["path"], self.new_dir(parent))
        self.assertFalse(os.path.isdir(self.new_dir(child)))


class RedDup(Base):
    """Both ways at once: folder skills / hooks next to the q-core plugin."""

    def _folder_record(self):
        hook = {"type": "command", "command": 'bash "$CLAUDE_PROJECT_DIR/.qkb/engine/hooks/run-hook.sh" kb_route.py',
                "timeout": 10}
        sys.path.insert(0, os.path.join(REPO, "shared"))
        from aiskills import installer_core as core
        key = core.entry_key("UserPromptSubmit", {}, hook, ("kb_route.py",))
        rec = {"schema": 1, "package": "q-kb", "version": "3.1.0", "installed_at": "2026-12-01T00:00:00",
               "files": [{"dest": ".claude/skills/kb-search/SKILL.md", "sha256": "0" * 64}],
               "settings": {"entries": {key: core.sha256_json(hook)}}, "blocks": [], "history": []}
        write_json(os.path.join(self.t, ".qkb", "install-record.json"), rec)
        write(os.path.join(self.t, ".claude", "skills", "kb-search", "SKILL.md"), "folder skill\n")
        s = self.settings()
        user_hook = {"type": "command", "command": "echo mine", "timeout": 5}
        s["hooks"] = {"UserPromptSubmit": [{"hooks": [hook]}, {"hooks": [user_hook]}]}
        write_json(os.path.join(self.t, ".claude", "settings.json"), s)

    def test_apply_refused_without_way(self):
        project_3x(self.t, "3.1.0")
        self._folder_record()
        before = tree(self.t)
        code, out = self.plan()
        self.assertEqual(code, 0, out)
        self.assertIn("HAI CACH CAI TRUNG NHAU", out)
        code, out = self.apply()
        self.assertEqual(code, 1, out)
        self.assertIn("--way plugin", out)
        self.assertEqual(tree(self.t), before)
        self.assertFalse(os.path.exists(os.path.join(self.t, ".qkit-backup")))

    def test_way_plugin_removes_folder_parts(self):
        project_3x(self.t, "3.1.0")
        self._folder_record()
        before = tree(self.t)
        code, out = self.apply("--way", "plugin")
        self.assertEqual(code, 0, out)
        s = self.settings()
        cmds = [h["command"] for g in s["hooks"]["UserPromptSubmit"] for h in g["hooks"]]
        self.assertEqual(cmds, ["echo mine"])                                  # only the recorded entry went
        self.assertFalse(os.path.isdir(os.path.join(self.t, ".claude", "skills", "kb-search")))
        self.assertTrue(os.path.isdir(os.path.join(self.t, ".claude", "skills", "my-skill")))
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before)


class Config(Base):
    def test_config_only(self):
        common_project(self.t)
        before = tree(self.t)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--log", os.path.join(self.tmp, "c.log")])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--apply"])
        self.assertEqual(code, 0, out)
        cfg = read_json(os.path.join(self.t, ".workflow", "workflow.config.json"))
        self.assertEqual(cfg["schema"], 3)
        self.assertEqual(cfg["tasks"]["lease_minutes"], 120)
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before)


class Cloud(Base):
    def test_cloud_fresh_folder_way(self):
        shutil.copytree(SOURCE, os.path.join(self.t, "qkit"))
        write(os.path.join(self.t, "CLAUDE.md"), "# p\n")
        before = tree(self.t)
        src = os.path.join(self.t, "qkit")
        code, out = run(["plan", "--target", self.t, "--source", src, "--env", "cloud",
                         "--log", os.path.join(self.tmp, "plan.log")])
        self.assertEqual(code, 0, out)
        code, out = run(["apply", "--target", self.t, "--source", src, "--env", "cloud"])
        self.assertEqual(code, 0, out)
        s = self.settings()
        self.assertEqual(s["extraKnownMarketplaces"]["qkit"]["source"]["path"], "./qkit")
        self.assertTrue(s["enabledPlugins"]["q-core@qkit"])
        self.assertNotIn("q-kb@qkit", s["enabledPlugins"])
        text = json.dumps(s)
        self.assertNotIn(self.t.replace("\\", "\\\\"), text)                      # no machine path in settings
        self.assertTrue(os.path.isfile(os.path.join(self.t, ".qkb", "install-record.json")))
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before)


class RedL1L2(Base):
    """P5-2a. L-1: rollback over folder installs that existed before (.qkb/, .workflow/) leaves no <state>/backup/<stamp>
    of the run, and anything left is exit 5. L-2: plugin way over folder records runs their install.py again
    (scripts, .workflow/models.json from the new version) and rollback takes it all back."""

    def installer(self, src, plugin, *args):
        inst = os.path.join(src, "plugins", plugin, "setup", "install.py")
        proc = subprocess.run([sys.executable, "-I", "-B", inst, "--target", self.t] + list(args),
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=600,
                              env=dict(os.environ, PYTHONIOENCODING="utf-8"))
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, out)

    def folder_project(self):
        """Cloud project with folder installs of q-kb and q-flow made before (each with its own backup folder)."""
        src = os.path.join(self.t, "qkit")
        shutil.copytree(SOURCE, src)
        common_project(self.t)
        self.installer(src, "q-kb", "--apply")
        self.installer(src, "q-flow", "--folder", "--env", "cloud", "--apply")
        for st in (".qkb", ".workflow"):
            self.assertTrue(os.listdir(os.path.join(self.t, st, "backup")), st)
        return src

    def cloud(self, cmd, src, *extra):
        return run([cmd, "--target", self.t, "--source", src, "--env", "cloud"] + list(extra))

    def test_cloud_rollback_over_folder_install(self):
        src = self.folder_project()
        before = tree(self.t)
        code, out = self.cloud("plan", src, "--log", os.path.join(self.tmp, "plan.log"))
        self.assertEqual(code, 0, out)
        code, out = self.cloud("apply", src, "--expect", digest_of(out))
        self.assertEqual(code, 0, out)
        self.assertNotEqual(tree(self.t), before)
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before, "rollback left the installers' backup of the run (L-1)")

    def test_rollback_left_is_exit5(self):
        src = self.folder_project()
        code, out = self.cloud("apply", src)
        self.assertEqual(code, 0, out)
        stamp = os.listdir(os.path.join(self.t, ".qkit-backup"))[0]
        st_path = os.path.join(self.t, ".qkit-backup", stamp, "state.json")
        state = read_json(st_path)
        entry = [f for f in state["folder"] if f["plugin"] == "q-kb"][0]
        entry["backup_root"] = False          # as if the run had made .qkb/backup/: it cannot go, old backups are in it
        write_json(st_path, state)
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 5, out)
        self.assertIn(".qkb/backup", out)

    def test_plugin_way_refreshes_folder_records(self):
        project_3x(self.t, "3.1.0")
        for st, p in ((".qkb", "q-kb"), (".workflow", "q-flow")):
            write_json(os.path.join(self.t, st, "install-record.json"),
                       {"schema": 1, "package": p, "version": "3.1.0", "installed_at": "2026-12-01T00:00:00",
                        "files": [], "settings": {"entries": {}}, "blocks": [], "history": []})
        models = os.path.join(self.t, ".workflow", "models.json")
        self.assertFalse(os.path.exists(models))

        def check(s):
            self.assertTrue(os.path.isfile(models), "models.json not copied (L-2)")
            self.assertTrue(os.path.isfile(os.path.join(self.t, ".workflow", "scripts", "flow.py")))
            self.assertTrue(os.path.isdir(os.path.join(self.t, ".qkb", "engine")))
            for st in (".qkb", ".workflow"):
                self.assertEqual(read_json(os.path.join(self.t, st, "install-record.json"))["version"], NEW, st)
            self.assertFalse(os.path.isdir(os.path.join(self.t, ".claude", "skills", "kb-search")), "q-kb --init-data")
            with open(os.path.join(self.t, "CLAUDE.md"), encoding="utf-8") as handle:
                self.assertTrue(handle.read().startswith("# sample project\n"))
            self.assertTrue(os.path.isdir(os.path.join(self.t, ".claude", "skills", "my-skill")))
            code_d, out_d = doctor(self.t, os.path.join(self.new_dir(), "q-core-v" + NEW))
            self.assertNotIn("models.json not found", out_d)
            self.assertNotIn("is older than the plugin", out_d)
        self.full_cycle(check=check)
        self.assertIn("lam moi ban chep thu muc", self.plan_log())


class Env(Base):
    """environment.kind (design 1.7, P4-1b): --env reaches the q-flow config; without --env the value is kept, and
    the question is printed only while the config has none."""

    def cfg(self, target=None):
        return read_json(os.path.join(target or self.t, ".workflow", "workflow.config.json"))

    def flow_install(self, *args, source=None):
        inst = os.path.join(source or SOURCE, "plugins", "q-flow", "setup", "install.py")
        proc = subprocess.run([sys.executable, "-I", "-B", inst, "--target", self.t] + list(args),
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300,
                              env=dict(os.environ, PYTHONIOENCODING="utf-8"))
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def test_config_env_cloud_written_and_rolled_back(self):
        common_project(self.t)
        before = tree(self.t)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--env", "cloud", "--apply"])
        self.assertEqual(code, 0, out)
        self.assertNotIn("QUESTION env", out)
        self.assertEqual(self.cfg()["environment"], {"kind": "cloud"})
        code, out = run(["rollback", "--target", self.t, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(tree(self.t), before)

    def test_config_question_once_then_kept(self):
        common_project(self.t)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--log", os.path.join(self.tmp, "c.log")])
        self.assertEqual(code, 0, out)
        self.assertIn("CANH BAO QUESTION env: does this project run on this machine (local) or in a cloud", out)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(self.cfg()["environment"], {"kind": "local"})
        code, out = run(["config", "--target", self.t, "--source", SOURCE])
        self.assertEqual(code, 0, out)
        self.assertNotIn("QUESTION env", out, "asked once only")
        self.assertIn("CONFIG OK", out)
        # an answer already given is kept without --env, and changed only by --env
        path = os.path.join(self.t, ".workflow", "workflow.config.json")
        data = self.cfg()
        data["environment"]["kind"] = "cloud"
        write_json(path, data)
        code, out = run(["config", "--target", self.t, "--source", SOURCE])
        self.assertIn("CONFIG OK", out)
        self.assertNotIn("QUESTION env", out)
        code, out = run(["config", "--target", self.t, "--source", SOURCE, "--env", "local", "--apply"])
        self.assertEqual(code, 0, out)
        self.assertEqual(self.cfg()["environment"], {"kind": "local"})

    def test_plan_with_env_on_an_old_config(self):
        common_project(self.t)
        before = tree(self.t)
        code, out = self.plan("--env", "local")
        self.assertEqual(code, 0, out)
        self.assertNotIn("QUESTION env", out)
        self.assertEqual(tree(self.t), before)
        code, out = self.plan()
        self.assertIn("CANH BAO QUESTION env", out)

    def test_flow_install_env(self):
        code, out = self.flow_install("--env", "cloud", "--apply")
        self.assertEqual(code, 0, out)
        self.assertNotIn("QUESTION env", out)
        self.assertEqual(self.cfg()["environment"], {"kind": "cloud"})
        code, out = self.flow_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertNotIn("QUESTION env", out)
        self.assertEqual(self.cfg()["environment"], {"kind": "cloud"}, "kept without --env")
        code, out = self.flow_install("--migrate-only", "--env", "local", "--apply", "--json")
        self.assertEqual(code, 0, out)
        info = json.loads(out.strip().splitlines()[-1])
        self.assertEqual((info["environment"], info["env_question"]), ("local", None))
        self.assertEqual(self.cfg()["environment"], {"kind": "local"})

    def test_flow_install_question_when_missing(self):
        code, out = self.flow_install()
        self.assertEqual(code, 0, out)
        self.assertIn("QUESTION env: does this project run", out)
        common_project(self.t)
        code, out = self.flow_install("--migrate-only", "--json")
        info = json.loads(out.strip().splitlines()[-1])
        self.assertTrue(info["env_question"].startswith("QUESTION env"), info)
        self.assertEqual(info["environment"], "local")
        code, out = self.flow_install("--migrate-only")
        self.assertIn("QUESTION env", out)
        self.assertTrue(out.strip().splitlines()[-1].startswith("migrate-only: OK"), "summary stays the last line")
        code, out = self.flow_install("--env", "server")
        self.assertEqual(code, 2, out)

    def test_red_proof_install_py_without_env(self):
        """Red (LESSON-9): a copy of q-flow whose install.py drops --env writes local for --env cloud."""
        common_project(self.t)
        red = os.path.join(self.tmp, "red-src")
        shutil.copytree(os.path.join(SOURCE, "plugins", "q-flow"), os.path.join(red, "plugins", "q-flow"),
                        ignore=shutil.ignore_patterns("__pycache__"))
        inst = os.path.join(red, "plugins", "q-flow", "setup", "install.py")
        with open(inst, encoding="utf-8") as handle:
            text = handle.read()
        old = "    if args.env:\n        data = autonomy.with_environment(data, args.env)\n"
        self.assertEqual(text.count(old), 1, "mutation point moved")
        write(inst, text.replace(old, "    if False:\n        data = autonomy.with_environment(data, args.env)\n"))
        code, out = self.flow_install("--migrate-only", "--env", "cloud", "--apply", source=red)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.cfg()["environment"], {"kind": "local"}, "the mutated copy must lose the answer")
        code, out = self.flow_install("--migrate-only", "--env", "cloud", "--apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.cfg()["environment"], {"kind": "cloud"}, "the real installer keeps it")


class Zz(unittest.TestCase):
    def test_no_temp_folders_left(self):
        left = [x for x in os.listdir(_ROOT) if x.startswith(PREFIX)]
        self.assertEqual(left, [])


def setUpModule():
    global SOURCE, _ROOT, _HOLD
    _HOLD = tempfile.TemporaryDirectory(prefix="qk-setup-root-")
    _ROOT = _HOLD.name
    SOURCE = make_source(os.path.join(_ROOT, "_shared"))


def tearDownModule():
    _HOLD.cleanup()


class Result(unittest.TextTestResult):
    pass


def main():
    argv = sys.argv[1:]
    log_path = None
    if argv[:1] == ["--log"] and len(argv) > 1:
        log_path, argv = argv[1], argv[2:]
    stream = open(log_path, "w", encoding="utf-8") if log_path else sys.stdout
    loader = unittest.TestLoader()
    names = argv
    suite = loader.loadTestsFromNames(names, sys.modules[__name__]) if names else loader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(stream=stream, verbosity=2).run(suite)
    bad = [t.id() for t, _ in result.failures + result.errors]
    if log_path:
        stream.close()
    line = "test_qkit_setup: %s - %d/%d dat" % ("OK" if not bad else "FAIL", result.testsRun - len(bad), result.testsRun)
    sys.stdout.write(line + ("" if not bad else " - FAIL: " + ", ".join(b.split(".", 1)[-1] for b in bad)) + "\n")
    return 0 if not bad else 1


if __name__ == "__main__":
    sys.exit(main())
