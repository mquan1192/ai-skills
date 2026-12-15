"""Red proof for tests/test_part13_skills.py: each mutant of a script must make the tests FAIL.

Run from the repository root: python -I -B plugins/q-code/tests/red_proof_part13.py
Each mutant is a copy of the plugin in a temporary folder with one change in one script; the tests run
on the copy through CODE_PLUGIN_DIR (stop at the first failure, several mutants in parallel). The
unmutated copy must pass first.

bench.py          dry-run-runs, out-overwrites, fail-exit-0, regress-passes, warmup-timed, median-wrong, no-cap
rust_check.py     dry-run-runs, order-lost, offline-missing, no-stop, fail-exit-0, no-toml-ok
go_check.py       dry-run-runs, fmt-output-ignored, env-missing, no-stop, fail-exit-0, no-gomod-ok
golden_diff.py    dry-run-runs, exit-code-ignored, trim-ignored, report-overwrites, diff-exit-0, glob-ignored, stdin-gets-path
Exit code 0 when every mutant fails at least one test and the real plugin passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BENCH = os.path.join("skills", "perf", "scripts", "bench.py")
RUST = os.path.join("skills", "rust", "scripts", "rust_check.py")
GO = os.path.join("skills", "go", "scripts", "go_check.py")
GOLDEN = os.path.join("skills", "port", "scripts", "golden_diff.py")
DRY_RUN = ("    if not args.apply:\n", "    if False:\n")
DRY_RUN_BENCH = ("    if not args.apply:\n        print(\"DRY RUN", "    if False:\n        print(\"DRY RUN")
EXIT = ("    return 1 if failed else 0\n", "    return 0\n")

MUTANTS = {
    "bench:dry-run-runs": (BENCH, [DRY_RUN_BENCH]),
    "bench:out-overwrites": (BENCH, [('open(args.out, "x"', 'open(args.out, "w"'),
                                     ("    if args.out and os.path.exists(args.out):", "    if False:")]),
    "bench:fail-exit-0": (BENCH, [("        if proc.returncode != 0:\n", "        if False:\n")]),
    "bench:regress-passes": (BENCH, [("    regressed = change > args.threshold\n", "    regressed = False\n")]),
    "bench:warmup-timed": (BENCH, [("        if index >= warmup:\n", "        if True:\n")]),
    "bench:median-wrong": (BENCH, [('"median_ms": round(statistics.median(times), 3)', '"median_ms": round(min(times), 3)')]),
    "bench:no-cap": (BENCH, [("    if len(text) <= OUTPUT_CAP:\n        return text\n", "    if True:\n        return text\n")]),
    "rust:dry-run-runs": (RUST, [DRY_RUN]),
    "rust:order-lost": (RUST, [("    steps.sort(key=ORDER.index)\n", "")]),
    "rust:offline-missing": (RUST, [('"check": ["check", "--offline", "--all-targets"]', '"check": ["check", "--all-targets"]')]),
    "rust:no-stop": (RUST, [("        if code != 0:\n            break\n", "")]),
    "rust:fail-exit-0": (RUST, [EXIT]),
    "rust:no-toml-ok": (RUST, [('    if not os.path.isfile(os.path.join(args.project, "Cargo.toml")):', "    if False:")]),
    "go:dry-run-runs": (GO, [DRY_RUN]),
    "go:fmt-output-ignored": (GO, [('        ok = code == 0 and not (step == "fmt" and text.strip())', "        ok = code == 0")]),
    "go:env-missing": (GO, [('ENV = {"GOPROXY": "off", "GOFLAGS": "-mod=readonly", "GOTOOLCHAIN": "local"}', "ENV = {}")]),
    "go:no-stop": (GO, [("        if not ok:\n            break\n", "")]),
    "go:fail-exit-0": (GO, [EXIT]),
    "go:no-gomod-ok": (GO, [('    if not os.path.isfile(os.path.join(args.project, "go.mod")):', "    if False:")]),
    "golden:dry-run-runs": (GOLDEN, [DRY_RUN]),
    "golden:exit-code-ignored": (GOLDEN, [("        same = code_a == code_b and out_a == out_b\n", "        same = out_a == out_b\n")]),
    "golden:trim-ignored": (GOLDEN, [("    if trim:\n", "    if False:\n")]),
    "golden:report-overwrites": (GOLDEN, [('open(args.report, "x"', 'open(args.report, "w"'),
                                          ("    if args.report and os.path.exists(args.report):", "    if False:")]),
    "golden:diff-exit-0": (GOLDEN, [("    return 1 if different else 0\n", "    return 0\n")]),
    "golden:glob-ignored": (GOLDEN, [("and fnmatch.fnmatch(n, args.glob))", "and True)")]),
    "golden:stdin-gets-path": (GOLDEN, [('([path] if mode == "arg" else [])', "[path]")]),
}


def run_tests(folder):
    env = dict(os.environ, CODE_PLUGIN_DIR=folder)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(folder, "tests", "test_part13_skills.py"), "-f"],
                          cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=1500)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    ran = [l for l in text.splitlines() if l.startswith("Ran ")]
    failing = [l for l in text.splitlines() if l.startswith(("FAIL:", "ERROR:"))]
    return proc.returncode, "%s %s %s" % ((ran[-1] if ran else "").strip(), (last[-1] if last else "no result line"),
                                          failing[0] if failing else "")


def one_mutant(item):
    name, (rel, edits) = item
    tmp = tempfile.mkdtemp(prefix="p13-red-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(copy, rel)
        with open(path, encoding="utf-8", newline="") as handle:
            source = handle.read()
        original = source
        for old, new in edits:
            if old not in source:
                return name, False, "pattern not found, mutant invalid"
            source = source.replace(old, new, 1)
        if source == original:
            return name, False, "mutant did not change the file"
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(source)
        code, line = run_tests(copy)
        return name, code != 0, line
    finally:
        shutil.rmtree(tmp, True)


def main():
    tmp = tempfile.mkdtemp(prefix="p13-red-real-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        code, line = run_tests(copy)
    finally:
        shutil.rmtree(tmp, True)
    print("real scripts: %s" % line, flush=True)
    ok = code == 0
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(one_mutant, MUTANTS.items()))
    for name, red, line in results:
        print("mutant %-26s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
        ok = ok and red
    print("red proof part13: %s (%d mutants)" % ("OK" if ok else "FAILED", len(results)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
