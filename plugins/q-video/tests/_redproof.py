"""Helper of the red proofs of q-video: a mutant is a copy of the plugin with one check of one script switched off;
the test file of that script must FAIL on it (and pass on the untouched copy). Standard library only."""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def off(line):
    """Mutant that switches off the condition on this line."""
    stripped = line.lstrip()
    if stripped.startswith("if "):
        return (line, line.replace("if ", "if False and ", 1))
    return (line, line.replace("elif ", "elif False and ", 1))


def run_tests(root, test_file, cwd):
    env = dict(os.environ, QVIDEO_PLUGIN_ROOT=root)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(root, "tests", test_file)], stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, env=env, cwd=cwd, timeout=900)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def main(script_rel, test_file, mutants):
    """mutants: {name: [(old, new), ...]}; script_rel is relative to the plugin folder. Exit 0 = all mutants die."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", nargs="*")
    args = ap.parse_args()
    bad = []
    with tempfile.TemporaryDirectory(prefix="qvideo-red-") as base:
        work = os.path.join(base, "cwd")
        os.makedirs(work)
        real = os.path.join(base, "real")
        shutil.copytree(PLUGIN, real, ignore=shutil.ignore_patterns("__pycache__"))
        code, out = run_tests(real, test_file, work)
        print("untouched copy: %s" % ("tests pass" if code == 0 else "TESTS FAIL (fix the tests first)"))
        if code != 0:
            print(out[-1500:])
            return 1
        for name, edits in mutants.items():
            if args.only and name not in args.only:
                continue
            root = os.path.join(base, "m-" + name)
            shutil.copytree(real, root)
            path = os.path.join(root, script_rel)
            with open(path, "r", encoding="utf-8", newline="") as handle:
                text = handle.read()
            for old, new in edits:
                if old not in text:
                    print("mutant %s: line not found in the script (update the red proof): %s" % (name, old.strip()))
                    return 2
                text = text.replace(old, new, 1)
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(text)
            code, _out = run_tests(root, test_file, work)
            print("mutant %-28s %s" % (name, "killed (tests FAIL)" if code != 0 else "SURVIVED (tests still pass)"))
            if code == 0:
                bad.append(name)
            shutil.rmtree(root, ignore_errors=True)
    print("red proof: %s (%d survivor(s))" % ("OK" if not bad else "FAIL", len(bad)))
    return 1 if bad else 0
