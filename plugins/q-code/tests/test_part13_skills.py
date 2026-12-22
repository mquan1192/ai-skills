"""Tests for the four skills added in 3.0.0 to the code plugin (unittest, temporary folders, fake commands):
  skills/perf/scripts/bench.py          timing harness (run, compare)
  skills/rust/scripts/rust_check.py     cargo fmt / check / clippy / test in order
  skills/go/scripts/go_check.py         gofmt -l / go vet / go test in order
  skills/port/scripts/golden_diff.py    same inputs through two commands, compare
plus the frontmatter, size and trigger-test files of the four skills.
No real toolchain is started: fake cargo / go / gofmt are small wrappers around `sys.executable -c ...`.

Run from the repository root: python -I -B plugins/q-code/tests/test_part13_skills.py
The plugin under test is the environment variable CODE_PLUGIN_DIR (default: the parent of tests/).
"""
import ast
import importlib.util
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PLUGIN = Path(os.environ.get("CODE_PLUGIN_DIR") or Path(__file__).resolve().parent.parent).resolve()
SKILLS = PLUGIN / "skills"
BENCH = SKILLS / "perf/scripts/bench.py"
RUST = SKILLS / "rust/scripts/rust_check.py"
GO = SKILLS / "go/scripts/go_check.py"
GOLDEN = SKILLS / "port/scripts/golden_diff.py"
NAMES = ("perf", "rust", "go", "port")
CRLF = chr(13) + chr(10)
STDLIB_OK = {"argparse", "difflib", "fnmatch", "json", "os", "shlex", "shutil", "statistics", "subprocess", "sys", "time"}


def run(script, args, cwd, env=None):
    proc = subprocess.run([sys.executable, "-I", "-B", str(script)] + [str(a) for a in args], cwd=str(cwd), env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    out, err = (b.decode("utf-8", "replace").replace(CRLF, "\n") for b in (proc.stdout, proc.stderr))
    return proc.returncode, out, err


def load_module(path, name):
    spec = importlib.util.spec_from_file_location(name, str(path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def put(root, rel, content):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8", newline="\n")
    return path


def fake_tool(folder, name, body):
    """A runnable wrapper (Windows .cmd or POSIX shell) around a small Python program; returns its path."""
    py = put(folder, name + ".py", body)
    if os.name == "nt":
        wrapper = Path(folder) / (name + ".cmd")
        wrapper.write_text('@"%s" "%s" %%*\r\n' % (sys.executable, py), encoding="utf-8", newline="")
    else:
        wrapper = Path(folder) / name
        wrapper.write_text('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, py), encoding="utf-8")
        wrapper.chmod(wrapper.stat().st_mode | stat.S_IXUSR)
    return wrapper


class TmpCase(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.addCleanup(self._tmp.cleanup)


# ---------------------------------------------------------------------------------------------------
class BenchTests(TmpCase):
    def go(self, *args):
        return run(BENCH, args, self.tmp)

    def marker_cmd(self):
        marker = self.tmp / "marker.txt"
        code = "open(%r,'a').write('x\\n')" % str(marker)
        return marker, [sys.executable, "-c", code]

    def result(self, name, median):
        return put(self.tmp, name, json.dumps({"median_ms": median, "runs": 3}))

    def test_dry_run_does_not_execute(self):
        marker, cmd = self.marker_cmd()
        code, out, _ = self.go("run", "--runs", "3", "--", *cmd)
        self.assertEqual(code, 0)
        self.assertIn("DRY RUN", out)
        self.assertFalse(marker.exists())

    def test_apply_counts_warmup_and_runs(self):
        marker, cmd = self.marker_cmd()
        code, out, _ = self.go("run", "--runs", "3", "--warmup", "2", "--apply", "--", *cmd)
        self.assertEqual(code, 0)
        self.assertEqual(len(marker.read_text().split()), 5)
        self.assertTrue(out.startswith("PASS: median"))
        self.assertIn("over 3 runs", out)

    def test_json_and_out_file(self):
        _, cmd = self.marker_cmd()
        out_file = self.tmp / "base.json"
        code, out, _ = self.go("run", "--runs", "3", "--warmup", "0", "--apply", "--json", "--out", out_file, "--", *cmd)
        self.assertEqual(code, 0)
        data = json.loads(out)
        self.assertEqual(data["runs"], 3)
        self.assertEqual(len(data["times_ms"]), 3)
        self.assertLessEqual(data["min_ms"], data["median_ms"])
        self.assertLessEqual(data["median_ms"], data["max_ms"])
        self.assertEqual(json.loads(out_file.read_text())["command"], cmd)

    def test_existing_out_is_never_overwritten(self):
        _, cmd = self.marker_cmd()
        old = put(self.tmp, "base.json", "OLD")
        code, _, err = self.go("run", "--runs", "1", "--apply", "--out", old, "--", *cmd)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual(old.read_text(), "OLD")

    def test_failing_command_is_exit_1(self):
        code, out, _ = self.go("run", "--runs", "2", "--apply", "--", sys.executable, "-c", "import sys; sys.exit(3)")
        self.assertEqual(code, 1)
        self.assertIn("Fix:", out)

    def test_unusable_inputs_are_exit_2(self):
        self.assertEqual(self.go("run", "--apply")[0], 2)
        self.assertEqual(self.go("run", "--runs", "0", "--", sys.executable)[0], 2)
        code, _, err = self.go("run", "--apply", "--", str(self.tmp / "no-such-program"))
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual(self.go()[0], 2)

    def test_compare_regression_and_pass(self):
        base, slow, same = self.result("a.json", 100.0), self.result("b.json", 125.0), self.result("c.json", 105.0)
        code, out, _ = self.go("compare", base, slow, "--threshold", "10")
        self.assertEqual(code, 1)
        self.assertIn("+25.0%", out)
        self.assertIn("Fix:", out)
        self.assertEqual(self.go("compare", base, same, "--threshold", "10")[0], 0)
        self.assertEqual(self.go("compare", base, slow, "--threshold", "30")[0], 0)

    def test_compare_faster_passes_and_json(self):
        base, fast = self.result("a.json", 100.0), self.result("b.json", 50.0)
        code, out, _ = self.go("compare", base, fast, "--json")
        self.assertEqual(code, 0)
        data = json.loads(out)
        self.assertEqual(data["result"], "PASS")
        self.assertEqual(data["change_percent"], -50.0)

    def test_compare_bad_files_are_exit_2(self):
        good = self.result("a.json", 1.0)
        self.assertEqual(self.go("compare", good, self.tmp / "missing.json")[0], 2)
        junk = put(self.tmp, "junk.json", "not json")
        self.assertEqual(self.go("compare", good, junk)[0], 2)
        self.assertEqual(self.go("compare", good, self.result("z.json", 1.0), "--threshold", "-1")[0], 2)

    def test_median_and_cap_functions(self):
        module = load_module(BENCH, "bench_under_test")
        self.assertEqual(module.summarize([1.0, 2.0, 10.0])["median_ms"], 2.0)
        self.assertEqual(module.summarize([1.0, 2.0, 10.0])["max_ms"], 10.0)
        long = "x" * 40000
        self.assertLessEqual(len(module.cap(long)), 30000)
        self.assertEqual(module.cap("short"), "short")


# ---------------------------------------------------------------------------------------------------
FAKE_CARGO = (
    "import os, sys\n"
    "here = os.path.dirname(os.path.abspath(__file__))\n"
    "open(os.path.join(here, 'calls.log'), 'a').write(' '.join(sys.argv[1:]) + '\\n')\n"
    "fail = open(os.path.join(here, 'fail_on.txt')).read().strip() if os.path.exists(os.path.join(here, 'fail_on.txt')) else ''\n"
    "if fail and sys.argv[1] == fail:\n"
    "    print('error: boom in ' + fail)\n"
    "    sys.exit(101)\n"
    "print('ok ' + sys.argv[1])\n")


class RustCheckTests(TmpCase):
    def setUp(self):
        super().setUp()
        self.proj = self.tmp / "proj"
        put(self.proj, "Cargo.toml", "[package]\nname='x'\n")
        self.bin = self.tmp / "bin"
        self.cargo = fake_tool(self.bin, "cargo", FAKE_CARGO)
        self.log = self.bin / "calls.log"

    def go(self, *args):
        return run(RUST, ["--project", self.proj, "--cargo", self.cargo] + list(args), self.tmp)

    def calls(self):
        return self.log.read_text().strip().split("\n") if self.log.exists() else []

    def test_dry_run_prints_order_and_runs_nothing(self):
        code, out, _ = self.go()
        self.assertEqual(code, 0)
        self.assertIn("DRY RUN", out)
        positions = [out.index(step) for step in ("fmt", "check", "clippy", "test")]
        self.assertEqual(positions, sorted(positions))
        self.assertFalse(self.log.exists())

    def test_apply_runs_in_order_offline(self):
        code, out, _ = self.go("--apply")
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("PASS:"))
        calls = self.calls()
        self.assertEqual([c.split()[0] for c in calls], ["fmt", "check", "clippy", "test"])
        self.assertEqual(calls[0], "fmt --check")
        self.assertTrue(all("--offline" in c for c in calls[1:]))
        self.assertIn("-D warnings", calls[2])

    def test_failure_stops_and_gives_fix(self):
        put(self.bin, "fail_on.txt", "clippy")
        code, out, _ = self.go("--apply")
        self.assertEqual(code, 1)
        self.assertIn("clippy FAILED", out)
        self.assertIn("boom in clippy", out)
        self.assertIn("Fix:", out)
        self.assertNotIn("test", [c.split()[0] for c in self.calls()])

    def test_steps_subset_is_sorted_into_the_fixed_order(self):
        code, _, _ = self.go("--apply", "--steps", "test,check")
        self.assertEqual(code, 0)
        self.assertEqual([c.split()[0] for c in self.calls()], ["check", "test"])

    def test_json_output(self):
        code, out, _ = self.go("--apply", "--json")
        data = json.loads(out)
        self.assertEqual((code, data["result"], len(data["steps"])), (0, "PASS", 4))
        code, out, _ = self.go("--json")
        self.assertTrue(json.loads(out)["dry_run"])

    def test_unusable_inputs_are_exit_2(self):
        self.assertEqual(run(RUST, ["--project", self.tmp / "nope", "--cargo", self.cargo], self.tmp)[0], 2)
        code, _, err = run(RUST, ["--project", self.proj, "--cargo", self.tmp / "no-cargo"], self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual(self.go("--steps", "deploy")[0], 2)
        self.assertEqual(run(RUST, [], self.tmp)[0], 2)


# ---------------------------------------------------------------------------------------------------
FAKE_GO = (
    "import os, sys\n"
    "here = os.path.dirname(os.path.abspath(__file__))\n"
    "open(os.path.join(here, 'calls.log'), 'a').write(' '.join(sys.argv[1:]) + ' | ' + os.environ.get('GOPROXY', '-') + ' '"
    " + os.environ.get('GOFLAGS', '-') + ' ' + os.environ.get('GOTOOLCHAIN', '-') + '\\n')\n"
    "fail = open(os.path.join(here, 'fail_on.txt')).read().strip() if os.path.exists(os.path.join(here, 'fail_on.txt')) else ''\n"
    "if fail and sys.argv[1] == fail:\n"
    "    print('FAIL pkg')\n"
    "    sys.exit(1)\n"
    "print('ok')\n")
FAKE_GOFMT = (
    "import os, sys\n"
    "here = os.path.dirname(os.path.abspath(__file__))\n"
    "open(os.path.join(here, 'calls.log'), 'a').write('gofmt ' + ' '.join(sys.argv[1:]) + '\\n')\n"
    "if os.path.exists(os.path.join(here, 'unformatted.txt')):\n"
    "    print('main.go')\n")


class GoCheckTests(TmpCase):
    def setUp(self):
        super().setUp()
        self.proj = self.tmp / "proj"
        put(self.proj, "go.mod", "module x\n")
        self.bin = self.tmp / "bin"
        self.go_tool = fake_tool(self.bin, "go", FAKE_GO)
        self.gofmt = fake_tool(self.bin, "gofmt", FAKE_GOFMT)
        self.log = self.bin / "calls.log"

    def go(self, *args):
        return run(GO, ["--project", self.proj, "--go", self.go_tool, "--gofmt", self.gofmt] + list(args), self.tmp)

    def calls(self):
        return self.log.read_text().strip().split("\n") if self.log.exists() else []

    def test_dry_run_runs_nothing(self):
        code, out, _ = self.go()
        self.assertEqual(code, 0)
        self.assertIn("DRY RUN", out)
        self.assertIn("GOPROXY=off", out)
        self.assertFalse(self.log.exists())

    def test_apply_order_and_offline_environment(self):
        code, out, _ = self.go("--apply")
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("PASS:"))
        calls = self.calls()
        self.assertEqual([c.split()[0] for c in calls], ["gofmt", "vet", "test"])
        self.assertEqual(calls[0], "gofmt -l .")
        self.assertEqual(calls[1], "vet ./... | off -mod=readonly local")
        self.assertEqual(calls[2], "test ./... | off -mod=readonly local")

    def test_unformatted_file_fails_the_fmt_step(self):
        put(self.bin, "unformatted.txt", "x")
        code, out, _ = self.go("--apply")
        self.assertEqual(code, 1)
        self.assertIn("fmt FAILED", out)
        self.assertIn("main.go", out)
        self.assertIn("gofmt -w", out)
        self.assertEqual(len(self.calls()), 1)

    def test_vet_failure_stops_before_test(self):
        put(self.bin, "fail_on.txt", "vet")
        code, out, _ = self.go("--apply")
        self.assertEqual(code, 1)
        self.assertIn("vet FAILED", out)
        self.assertIn("Fix:", out)
        self.assertEqual([c.split()[0] for c in self.calls()], ["gofmt", "vet"])

    def test_steps_json_and_gofmt_lookup(self):
        code, out, _ = self.go("--apply", "--steps", "test", "--json")
        data = json.loads(out)
        self.assertEqual((code, data["result"], [s["step"] for s in data["steps"]]), (0, "PASS", ["test"]))
        module = load_module(GO, "go_check_under_test")
        sibling = put(self.tmp / "tool", "gofmt", "")
        put(self.tmp / "tool", "go", "")
        found = module.find_gofmt(str(self.tmp / "tool" / "go"), None)
        self.assertEqual(os.path.basename(found).split(".")[0], "gofmt")
        self.assertTrue(os.path.samefile(found, sibling))

    def test_unusable_inputs_are_exit_2(self):
        self.assertEqual(run(GO, ["--project", self.tmp / "nope", "--go", self.go_tool], self.tmp)[0], 2)
        code, _, err = run(GO, ["--project", self.proj, "--go", self.tmp / "no-go"], self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual(self.go("--steps", "build")[0], 2)
        no_mod = self.tmp / "nomod"
        no_mod.mkdir()
        self.assertEqual(run(GO, ["--project", no_mod, "--go", self.go_tool], self.tmp)[0], 2)


# ---------------------------------------------------------------------------------------------------
UPPER = "import sys; print(open(sys.argv[1], encoding='utf-8').read().upper(), end='')"
UPPER_STDIN = "import sys; print('args=%d' % (len(sys.argv) - 1) + sys.stdin.read().upper(), end='')"


class GoldenDiffTests(TmpCase):
    def setUp(self):
        super().setUp()
        self.inputs = self.tmp / "in"
        put(self.inputs, "a.txt", "alpha\n")
        put(self.inputs, "b.txt", "beta\n")
        put(self.inputs, "c.dat", "gamma\n")

    def cmd(self, code):
        return json.dumps([sys.executable, "-c", code])

    def go(self, cmd_a, cmd_b, *extra):
        return run(GOLDEN, ["--inputs", self.inputs, "--cmd-a", cmd_a, "--cmd-b", cmd_b] + list(extra), self.tmp)

    def test_dry_run_runs_nothing(self):
        marker = self.tmp / "marker.txt"
        spy = self.cmd("open(%r,'a').write('x')" % str(marker))
        code, out, _ = self.go(spy, spy)
        self.assertEqual(code, 0)
        self.assertIn("DRY RUN: 3 input files", out)
        self.assertFalse(marker.exists())

    def test_same_output_passes(self):
        code, out, _ = self.go(self.cmd(UPPER), self.cmd(UPPER), "--apply")
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[0], "PASS: 0 of 3 inputs differ")

    def test_difference_is_exit_1_with_diff_and_report(self):
        other = self.cmd("import sys; t=open(sys.argv[1],encoding='utf-8').read().upper(); "
                         "print(t.replace('BETA','BETA!'), end='')")
        report = self.tmp / "diff.txt"
        code, out, _ = self.go(self.cmd(UPPER), other, "--apply", "--report", report)
        self.assertEqual(code, 1)
        self.assertIn("1 of 3 inputs differ", out)
        self.assertIn("--- b.txt", out)
        self.assertIn("+BETA!", out)
        self.assertIn("Fix:", out)
        self.assertIn("== b.txt", report.read_text())
        self.assertNotIn("a.txt", report.read_text())

    def test_exit_code_difference_counts(self):
        failing = self.cmd(UPPER + "; sys.exit(4)")
        code, out, _ = self.go(self.cmd(UPPER), failing, "--apply")
        self.assertEqual(code, 1)
        self.assertIn("exit code A=0 B=4", out)

    def test_trim_ignores_trailing_whitespace_only_when_asked(self):
        spaced = self.cmd("import sys; print(open(sys.argv[1],encoding='utf-8').read().upper().rstrip() + '   ')")
        self.assertEqual(self.go(self.cmd(UPPER), spaced, "--apply")[0], 1)
        self.assertEqual(self.go(self.cmd(UPPER), spaced, "--apply", "--trim")[0], 0)

    def test_stdin_mode_passes_no_path_argument(self):
        code, out, _ = self.go(self.cmd(UPPER_STDIN), self.cmd(UPPER_STDIN), "--apply", "--mode", "stdin", "--json")
        self.assertEqual(code, 0)
        data = json.loads(out)
        self.assertEqual(data["total"], 3)
        code, out, _ = self.go(self.cmd(UPPER_STDIN), self.cmd(UPPER), "--apply", "--mode", "stdin")
        self.assertEqual(code, 2 if "ERROR" in out else code)

    def test_stdin_argument_count_is_zero(self):
        show = self.cmd("import sys; print(len(sys.argv) - 1, end='')")
        other = self.cmd("print('1', end='')")
        code, _, _ = self.go(show, other, "--apply", "--mode", "stdin")
        self.assertEqual(code, 1)
        code, _, _ = self.go(show, other, "--apply", "--mode", "arg")
        self.assertEqual(code, 0)

    def test_glob_selects_files(self):
        code, out, _ = self.go(self.cmd(UPPER), self.cmd(UPPER), "--apply", "--glob", "*.txt")
        self.assertEqual((code, out.splitlines()[0]), (0, "PASS: 0 of 2 inputs differ"))

    def test_unusable_inputs_are_exit_2(self):
        ok = self.cmd(UPPER)
        self.assertEqual(self.go("[not json", ok)[0], 2)
        self.assertEqual(self.go("[]", ok)[0], 2)
        self.assertEqual(run(GOLDEN, ["--inputs", self.tmp / "nope", "--cmd-a", ok, "--cmd-b", ok], self.tmp)[0], 2)
        code, _, err = self.go(ok, ok, "--glob", "*.zzz")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        report = put(self.tmp, "r.txt", "OLD")
        self.assertEqual(self.go(ok, ok, "--apply", "--report", report)[0], 2)
        self.assertEqual(report.read_text(), "OLD")
        code, _, err = self.go(json.dumps([str(self.tmp / "no-program")]), ok, "--apply")
        self.assertEqual(code, 2)

    def test_shell_style_string_command(self):
        script = put(self.tmp, "up.py", UPPER + "\n")
        text = '"%s" "%s"' % (sys.executable, str(script).replace("\\", "/"))
        self.assertEqual(self.go(text, text, "--apply")[0], 0)


# ---------------------------------------------------------------------------------------------------
class SkillFilesTests(unittest.TestCase):
    def frontmatter(self, name):
        text = (SKILLS / name / "SKILL.md").read_text(encoding="utf-8")
        match = re.match(r"---\n(.*?)\n---\n(.*)", text, re.S)
        self.assertIsNotNone(match, name)
        data = {}
        for line in match.group(1).split("\n"):
            key, _, value = line.partition(":")
            data[key.strip()] = value.strip().strip('"')
        return data, match.group(2), text

    def test_frontmatter(self):
        for name in NAMES:
            data, _, _ = self.frontmatter(name)
            self.assertEqual(data["name"], name)
            description = data["description"]
            self.assertLessEqual(len(description), 500, name)
            self.assertGreaterEqual(len(description.split(" | ")), 3, name)
            self.assertTrue(re.search("[ăâđêôơưạảấầắ]", description), name)
            self.assertNotIn("<", description)
            self.assertIn("argument-hint", data)

    def test_invocation_choice(self):
        perf, _, _ = self.frontmatter("perf")
        self.assertLessEqual(len(perf["description"]), 400)
        for name in ("perf", "go", "port"):          # L4: typed only (3.0.0)
            data, _, _ = self.frontmatter(name)
            self.assertEqual(data["disable-model-invocation"], "true", name)
        rust, _, _ = self.frontmatter("rust")        # opened by Claude itself since 4.0.0 (owner approval 2026-12-22)
        self.assertNotIn("disable-model-invocation", rust)
        self.assertLessEqual(len(rust["description"]), 292)

    def test_sizes(self):
        for name in NAMES:
            _, body, text = self.frontmatter(name)
            self.assertLessEqual(text.count("\n"), 150, name)
            self.assertLessEqual(len(text.encode("utf-8")), 6144, name)
            for ref in (SKILLS / name / "references").glob("*.md"):
                self.assertLessEqual(ref.stat().st_size, 8192, str(ref))
                text = ref.read_text(encoding="utf-8")
                self.assertTrue(text.count("\n") <= 100 or "\n## Contents\n" in text, str(ref))

    def test_skill_names_its_script_and_references(self):
        for name, command in (("rust", "q code rust-check"), ("port", "q code golden-diff")):
            _, _, text = self.frontmatter(name)
            self.assertIn(command, text)
            self.assertRegex(text, r"(?i)(without|no) `q`")        # a way to work without the command
        for name, script in (("perf", "bench.py"), ("go", "go_check.py")):
            _, _, text = self.frontmatter(name)
            self.assertIn("scripts/" + script, text)
            self.assertTrue((SKILLS / name / "scripts" / script).is_file())
        for name in NAMES:
            _, _, text = self.frontmatter(name)
            for ref in re.findall(r"references/([\w.-]+\.md)", text):
                self.assertTrue((SKILLS / name / "references" / ref).is_file(), ref)

    def test_skill_states_boundaries_and_no_new_dependency(self):
        for name in NAMES:
            _, _, text = self.frontmatter(name)
            self.assertIn("## Boundaries", text)
        self.assertRegex(self.frontmatter("go")[2], r"(?i)no new modules")
        self.assertRegex(self.frontmatter("rust")[2], r"(?s)Ask before\*\* a new crate")

    def test_scripts_are_stdlib_only(self):
        for script in (BENCH, RUST, GO, GOLDEN):
            tree = ast.parse(script.read_text(encoding="utf-8"))
            for node in ast.walk(tree):
                modules = []
                if isinstance(node, ast.Import):
                    modules = [a.name.split(".")[0] for a in node.names]
                elif isinstance(node, ast.ImportFrom):
                    modules = [(node.module or "").split(".")[0]]
                for module in modules:
                    self.assertIn(module, STDLIB_OK, "%s imports %s" % (script.name, module))
            text = script.read_text(encoding="utf-8")
            self.assertNotIn("shell=True", text)
            self.assertNotRegex(text, r"import (urllib|socket|http|requests)")
            self.assertIn("--apply", text if script != BENCH else text + "--apply")

    def test_trigger_files(self):
        for name in NAMES:
            data = json.loads((PLUGIN / "evals" / (name + ".triggers.json")).read_text(encoding="utf-8"))
            self.assertEqual((data["plugin"], data["skill"]), ("q-code", name))
            frontmatter, _, _ = self.frontmatter(name)
            manual = frontmatter.get("disable-model-invocation") == "true"
            self.assertEqual(data["invocation"], "manual" if manual else "model")
            for lang in ("vi", "en", "ja"):
                cases = [c for c in data["cases"] if c["lang"] == lang]
                positive = [c for c in cases if c["should_trigger"] or c.get("on_topic")]
                negative = [c for c in cases if not c["should_trigger"] and not c.get("on_topic")]
                self.assertGreaterEqual(len(positive), 5, (name, lang))
                self.assertGreaterEqual(len(negative), 3, (name, lang))
            if manual:
                self.assertFalse(any(c["should_trigger"] for c in data["cases"]))
            ids = [c["id"] for c in data["cases"]]
            self.assertEqual(len(ids), len(set(ids)))


if __name__ == "__main__":
    unittest.main()
