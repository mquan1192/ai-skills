#!/usr/bin/env python3
"""test_ci.py - tests of the CI part of Q Kit 4.0.0 (design 5.2): flow.py ci-check (cardflow/cicheck.py),
flow.py repo-check (cardflow/repocheck.py) and the template templates/ci/qkit-check.yml.example.

Usage: python -I -B tests/test_ci.py
No network: repo-check talks to a fake gh (a small Python script written into a temporary folder) that answers like
GitHub in four cases (full access, HTTP 403, HTTP 404, no gh) and logs every call. ci-check runs on a copy of the
sample project (tools/sample-project). Every temporary folder starts with qk-ci- and the last test checks none is left.
The data is invented (owner qkit-owner, repository sample-project, a fake key built at run time).
"""
import contextlib
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import PLUGIN  # noqa: E402

SCRIPTS = os.path.join(PLUGIN, "scripts")
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)
from cardflow import cicheck, cli, repocheck  # noqa: E402

REPO = os.path.dirname(os.path.dirname(PLUGIN))
SAMPLE = os.path.join(REPO, "tools", "sample-project")
TEMPLATE = os.path.join(PLUGIN, "templates", "ci", "qkit-check.yml.example")
FLOW = os.path.join(SCRIPTS, "flow.py")
TMP_PREFIX = "qk-ci-"
FAKE_KEY = "sk-ant-" + "api03-" + "Q" * 24 + "sampleOnly"      # built here, never a real key

FAKE_GH = r'''
import json, os, sys
case = os.environ.get("FAKE_GH_CASE", "full")
log = os.environ.get("FAKE_GH_LOG")
if log:
    with open(log, "a", encoding="utf-8") as h:
        h.write(json.dumps(sys.argv[1:]) + "\n")
path = sys.argv[-1]
REPO = {"full_name": "qkit-owner/sample-project", "default_branch": "main", "allow_auto_merge": True,
        "delete_branch_on_merge": True}
def answer(data):
    sys.stdout.write(json.dumps(data)); sys.exit(0)
def http(code, text):
    sys.stderr.write("gh: %s (HTTP %d)\n" % (text, code)); sys.exit(1)
if case == "403":
    if path.endswith("sample-project") or path.endswith("{repo}"):
        answer(dict(REPO, allow_auto_merge=False))
    http(403, "Resource not accessible by integration")
if case == "404":
    if "/rules/" in path or "/protection/" in path:
        http(404, "Not Found")
    answer(REPO)
if case == "nochecks":
    if "/rules/" in path:
        answer([{"type": "pull_request", "ruleset_id": 7}])
    if "/protection/" in path:
        http(404, "Branch not protected")
    answer(dict(REPO, delete_branch_on_merge=False))
if case == "leak":
    http(500, "token " + os.environ.get("FAKE_GH_SECRET", ""))
# full
if "/rules/" in path:
    answer([{"type": "required_status_checks", "ruleset_id": 7,
             "parameters": {"required_status_checks": [{"context": "qkit-check (ubuntu-latest)"}]}}])
if "/protection/" in path:
    answer({"contexts": ["qkit-check (windows-latest)"], "checks": []})
answer(REPO)
'''


def tree_hash(top):
    h = hashlib.sha256()
    for base, dirs, names in sorted(os.walk(top)):
        dirs.sort()
        for n in sorted(names):
            full = os.path.join(base, n)
            h.update(os.path.relpath(full, top).replace("\\", "/").encode("utf-8"))
            with open(full, "rb") as f:
                h.update(f.read())
    return h.hexdigest()


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def run_main(module, argv, root, **kw):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
        code = module.main(list(argv), root, **kw)
    return code, buf.getvalue()


class Tmp(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix=TMP_PREFIX)
        self.tmp = self._tmp.name

    def tearDown(self):
        self._tmp.cleanup()


# ---------------------------------------------------------------- ci-check

class CiCheck(Tmp):
    def setUp(self):
        super().setUp()
        self.root = os.path.join(self.tmp, "sample-project")
        shutil.copytree(SAMPLE, self.root)
        self.cfg_path = os.path.join(self.root, ".workflow", "workflow.config.json")

    def tests(self, *entries):
        with open(self.cfg_path, encoding="utf-8") as h:
            cfg = json.load(h)
        cfg["gate"]["tests"] = [dict(name=n, run=r, cwd=".", timeout_s=60) for n, r in entries]
        write(self.cfg_path, json.dumps(cfg, indent=2) + "\n")

    def py(self, code):
        return '"%s" -I -B -c "%s"' % (sys.executable, code)

    def test_sample_project_passes_as_shipped(self):
        before = tree_hash(self.root)
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 0, out)
        self.assertIn("ci-check: PASS", out)
        self.assertIn("tests 1/1 PASS", out)
        self.assertEqual(tree_hash(self.root), before, "ci-check writes nothing")

    def test_sample_test_catches_a_changed_input(self):
        """Red proof of the sample's own test: a changed task input makes ci-check FAIL with the test's name."""
        with open(os.path.join(self.root, "notes", "todo-sample.md"), "a", encoding="utf-8") as h:
            h.write("SAMPLE change\n")
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 1, out)
        self.assertIn("TEST FAIL inputs (exit 1)", out)
        self.assertIn("SAMPLE-1: input notes/todo-sample.md changed", out)

    def test_project_without_tests_fails_with_the_fix(self):
        self.tests()
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 1, out)
        self.assertIn("no gate.tests command", out)
        self.assertIn("--allow-no-tests", out)
        code, out = run_main(cicheck, ["--allow-no-tests"], self.root)
        self.assertEqual(code, 0, out)
        self.assertIn("ci-check: PASS", out)

    def test_passing_tests_pass_and_nothing_is_written(self):
        self.tests(("unit", self.py("print(1)")), ("lint", self.py("pass")))
        before = tree_hash(self.root)
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 0, out)
        self.assertIn("tests 2/2 PASS", out)
        self.assertEqual(out.strip().splitlines()[-1].split()[1], "PASS")
        self.assertEqual(tree_hash(self.root), before, "ci-check writes nothing")

    def test_failing_test_is_named_with_its_last_lines(self):
        self.tests(("unit", self.py("print(1)")), ("broken", self.py("import sys; print('SAMPLE-boom'); sys.exit(3)")))
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 1, out)
        self.assertIn("TEST FAIL broken (exit 3)", out)
        self.assertIn("SAMPLE-boom", out)
        self.assertIn("tests 1/2 PASS", out)

    def test_secret_is_reported_without_its_value(self):
        self.tests(("unit", self.py("pass")))
        write(os.path.join(self.root, "notes", "SAMPLE-leak.md"), "line one\nkey " + FAKE_KEY + "\n")
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 1, out)
        self.assertIn("SECRET notes/SAMPLE-leak.md:2 (anthropic-key) - value not shown", out)
        self.assertNotIn(FAKE_KEY, out)
        code, out = run_main(cicheck, ["--json"], self.root)
        self.assertEqual(json.loads(out)["secrets"], [{"file": "notes/SAMPLE-leak.md", "line": 2,
                                                       "rule": "anthropic-key"}])
        self.assertNotIn(FAKE_KEY, out)

    def test_ignored_folders_trash_and_log_are_not_scanned(self):
        self.tests(("unit", self.py("pass")))
        for rel in ("node_modules/pkg/SAMPLE.js", ".workflow/log/SAMPLE.log", ".workflow/trash/x/SAMPLE.md"):
            write(os.path.join(self.root, *rel.split("/")), FAKE_KEY + "\n")
        with open(os.path.join(self.root, "notes", "SAMPLE.bin"), "wb") as h:
            h.write(b"\x00\x01" + FAKE_KEY.encode("ascii"))
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 0, out)
        self.assertIn("SKIPPED notes/SAMPLE.bin (binary)", out)

    def test_test_output_with_a_secret_is_masked(self):
        self.tests(("broken", self.py("import sys; print('%s'); sys.exit(1)" % FAKE_KEY)))
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 1, out)
        self.assertNotIn(FAKE_KEY, out)
        self.assertIn("[MASKED line]", out)

    def test_bad_gate_tests_is_wrong_input(self):
        self.tests(("bad name!", self.py("pass")))
        code, out = run_main(cicheck, [], self.root)
        self.assertEqual(code, 2, out)
        self.assertIn("gate.tests", out)

    def test_through_flow_py_on_the_sample_project(self):
        self.tests(("unit", self.py("pass")))
        proc = subprocess.run([sys.executable, "-I", "-B", FLOW, "ci-check", "--root", self.root],
                              capture_output=True, timeout=120)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, out + proc.stderr.decode("utf-8", "replace"))
        self.assertIn("ci-check: PASS", out)

    def test_red_proof_without_the_scan_the_secret_test_fails(self):
        """LESSON-9: a copy of the scripts whose scan finds nothing lets the planted key pass; the test above would
        catch it (it asks for exit 1 and the SECRET line)."""
        scripts = os.path.join(self.tmp, "scripts")
        shutil.copytree(SCRIPTS, scripts, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(scripts, "cardflow", "cicheck.py")
        with open(path, encoding="utf-8") as h:
            text = h.read()
        mutated = text.replace("            hits.append({\"file\": e.rel, \"line\": line, \"rule\": rule})",
                               "            pass")
        self.assertNotEqual(mutated, text, "the mutation must apply")
        write(path, mutated)
        self.tests(("unit", self.py("pass")))
        write(os.path.join(self.root, "notes", "SAMPLE-leak.md"), FAKE_KEY + "\n")
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(scripts, "flow.py"), "ci-check", "--root",
                               self.root], capture_output=True, timeout=120)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, out)
        self.assertNotIn("SECRET", out)


# ---------------------------------------------------------------- repo-check

class RepoCheck(Tmp):
    def setUp(self):
        super().setUp()
        self.gh = os.path.join(self.tmp, "fake_gh.py")
        write(self.gh, FAKE_GH)
        self.log = os.path.join(self.tmp, "gh.log")
        self.root = os.path.join(self.tmp, "sample-project")
        shutil.copytree(SAMPLE, self.root)

    def go(self, case, *argv):
        env = dict(os.environ, FAKE_GH_CASE=case, FAKE_GH_LOG=self.log)
        proc = subprocess.run([sys.executable, "-I", "-B", FLOW, "repo-check", "--root", self.root, "--gh", self.gh]
                              + list(argv), capture_output=True, timeout=120, env=env)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def states(self, out):
        return dict((m.group(2), m.group(1)) for m in re.finditer(r"^(OK|WARN|UNKNOWN)\s+(\w+):", out, re.M))

    def calls(self):
        with open(self.log, encoding="utf-8") as h:
            return [json.loads(line) for line in h if line.strip()]

    def test_full_access_all_ok_and_auto_merge_allowed(self):
        code, out = self.go("full")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.states(out), {"auto_merge": "OK", "delete_branch": "OK", "rulesets": "OK",
                                            "required_checks": "OK"})
        self.assertIn("qkit-check (ubuntu-latest), qkit-check (windows-latest)", out)
        self.assertIn("auto-merge allowed: yes", out)

    def test_403_is_unknown_never_assumed(self):
        code, out = self.go("403")
        self.assertEqual(code, 1, out)
        st = self.states(out)
        self.assertEqual(st["auto_merge"], "WARN")
        self.assertEqual(st["rulesets"], "UNKNOWN")
        self.assertEqual(st["required_checks"], "UNKNOWN")
        self.assertIn("HTTP 403", out)
        self.assertIn("auto-merge allowed: no", out)

    def test_404_is_unknown_with_the_reason(self):
        code, out = self.go("404", "--json")
        self.assertEqual(code, 1, out)
        data = json.loads(out)
        st = dict((i["item"], i) for i in data["items"])
        self.assertEqual(st["required_checks"]["state"], "UNKNOWN")
        self.assertIn("HTTP 404", st["required_checks"]["reason"])
        self.assertEqual(st["rulesets"]["state"], "UNKNOWN")
        self.assertFalse(data["auto_merge_allowed"])
        self.assertEqual(data["branch"], "main")

    def test_no_gh_every_item_unknown(self):
        code, out = self.go("full", "--gh", os.path.join(self.tmp, "SAMPLE-missing-gh.py"))
        self.assertEqual(code, 1, out)
        self.assertEqual(set(self.states(out).values()), {"UNKNOWN"})
        self.assertIn("gh not found", out)
        self.assertFalse(os.path.exists(self.log), "nothing ran")

    def test_rules_without_required_checks_warn_and_no_auto_merge(self):
        code, out = self.go("nochecks")
        self.assertEqual(code, 1, out)
        st = self.states(out)
        self.assertEqual((st["delete_branch"], st["rulesets"]), ("WARN", "OK"))
        self.assertEqual(st["required_checks"], "UNKNOWN", "protection answered 404: not read as 'none'")
        self.assertIn("auto-merge allowed: no", out)

    def test_every_call_is_a_read(self):
        self.go("full", "--repo", "qkit-owner/sample-project", "--branch", "main")
        calls = self.calls()
        self.assertEqual(len(calls), 3)
        for argv in calls:
            self.assertEqual(argv[:3], ["api", "--method", "GET"], argv)
            for flag in ("-f", "-F", "--field", "--raw-field", "--input", "-X"):
                self.assertNotIn(flag, argv)
        self.assertEqual(calls[0][-1], "repos/qkit-owner/sample-project")
        self.assertEqual(calls[1][-1], "repos/qkit-owner/sample-project/rules/branches/main")

    def test_default_repo_is_the_gh_placeholder(self):
        self.go("full")
        self.assertEqual(self.calls()[0][-1], "repos/{owner}/{repo}")

    def test_gh_error_text_with_a_secret_is_not_shown(self):
        env_secret = FAKE_KEY
        env = dict(os.environ, FAKE_GH_CASE="leak", FAKE_GH_SECRET=env_secret)
        proc = subprocess.run([sys.executable, "-I", "-B", FLOW, "repo-check", "--root", self.root, "--gh", self.gh],
                              capture_output=True, timeout=120, env=env)
        out = proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, out)
        self.assertNotIn(env_secret, out)
        self.assertIn("HTTP 500", out)

    def test_bad_repo_or_branch_is_wrong_input(self):
        self.assertEqual(self.go("full", "--repo", "no-slash")[0], 2)
        self.assertEqual(self.go("full", "--branch", "../x")[0], 2)

    def test_red_proof_reading_an_error_as_none_is_caught(self):
        """LESSON-9: a copy of the scripts that reads a gh error as 'no check' turns the 404 case into WARN; the 404
        and nochecks tests above ask for UNKNOWN, so they catch it."""
        scripts = os.path.join(self.tmp, "scripts")
        shutil.copytree(SCRIPTS, scripts, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(scripts, "cardflow", "repocheck.py")
        with open(path, encoding="utf-8") as h:
            text = h.read()
        mutated = text.replace("    elif rules.error or prot.error:", "    elif False:")
        self.assertNotEqual(mutated, text, "the mutation must apply")
        write(path, mutated)
        env = dict(os.environ, FAKE_GH_CASE="404", FAKE_GH_LOG=self.log)
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(scripts, "flow.py"), "repo-check", "--root",
                               self.root, "--gh", self.gh], capture_output=True, timeout=120, env=env)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(self.states(out)["required_checks"], "WARN", out)

    def test_auto_merge_rule_in_process(self):
        """The function autonomy uses: only required_checks OK allows a merge."""
        ok = [{"item": "required_checks", "state": "OK", "reason": ""}]
        self.assertTrue(repocheck.auto_merge_allowed(ok))
        for state in ("WARN", "UNKNOWN"):
            self.assertFalse(repocheck.auto_merge_allowed([{"item": "required_checks", "state": state,
                                                            "reason": ""}]))
        answers = {"repos/x/y": repocheck.Answer(data={"default_branch": "main", "allow_auto_merge": True,
                                                       "delete_branch_on_merge": True})}
        code, out = run_main(repocheck, ["--repo", "x/y"], self.root,
                             runner=lambda path: answers.get(path, repocheck.Answer(error="HTTP 404 (not found)")))
        self.assertEqual(code, 1, out)
        self.assertIn("auto-merge allowed: no", out)


# ---------------------------------------------------------------- the template

def template_problems(text):
    """Structure check of a CI template (no YAML library in the standard library, design CHOICE-10)."""
    lines = [l for l in text.replace("\r\n", "\n").split("\n") if not l.lstrip().startswith("#")]
    body = "\n".join(lines)
    problems = []
    for key in ("name:", "on:", "jobs:", "runs-on:", "permissions:"):
        if not re.search(r"^\s*" + re.escape(key), body, re.M):
            problems.append("missing " + key)
    for event in ("pull_request:", "push:"):
        if not re.search(r"^\s+" + event, body, re.M):
            problems.append("missing event " + event)
    for os_name in ("ubuntu-latest", "windows-latest"):
        if os_name not in body:
            problems.append("matrix without " + os_name)
    if re.search(r"^\s*paths(-ignore)?:", body, re.M):
        problems.append("paths filter on a required job")
    if "q flow ci-check" not in body:
        problems.append("no ci-check step")
    elif "sha256sum -c" not in body.split("q flow ci-check")[0]:
        problems.append("q runs before its SHA-256 is checked")
    if re.search(r"^\s*contents:\s*write", body, re.M):
        problems.append("write permission")
    return problems


class Template(unittest.TestCase):
    def setUp(self):
        with open(TEMPLATE, encoding="utf-8") as h:
            self.text = h.read()

    def test_template_structure(self):
        self.assertEqual(template_problems(self.text), [])
        self.assertTrue(TEMPLATE.endswith(".yml.example"), "never an active workflow file")
        self.assertNotIn("\r", self.text)

    def test_red_proof_the_structure_check_sees_a_paths_filter(self):
        bad = self.text.replace("  pull_request:\n", "  pull_request:\n    paths: [\"src/**\"]\n", 1)
        self.assertNotEqual(bad, self.text)
        self.assertIn("paths filter on a required job", template_problems(bad))
        self.assertIn("no ci-check step", template_problems(self.text.replace("ci-check", "gate")))
        self.assertIn("q runs before its SHA-256 is checked", template_problems(self.text.replace("sha256sum -c", "cat")))

    def test_command_of_the_template_exists(self):
        self.assertEqual(cli.MODULES["ci-check"], "cicheck")
        self.assertEqual(cli.MODULES["repo-check"], "repocheck")
        with open(os.path.join(PLUGIN, "config", "workflow.config.example.json"), encoding="utf-8") as h:
            self.assertEqual(json.load(h)["paths"]["scripts"], ".workflow/scripts", "where the installer puts flow.py")
        self.assertTrue(os.path.isfile(FLOW))

    def test_no_workflow_folder_in_the_plugin(self):
        for base, dirs, _names in os.walk(PLUGIN):
            self.assertNotIn(".github", dirs, base)


class ZCleanup(unittest.TestCase):
    def test_no_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(TMP_PREFIX)]
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main()
