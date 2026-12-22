"""Shared helpers of the repository tests (standard library only)."""
import os
import shutil
import subprocess
import sys
import tempfile

TESTS = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(TESTS)
ROOT = os.path.dirname(TOOLS)
SHARED = os.path.join(ROOT, "shared")
if SHARED not in sys.path:
    sys.path.insert(0, SHARED)

IGNORE = shutil.ignore_patterns("__pycache__", "*.pyc", ".git", "target")     # target: cargo build output


def temp_dir(test):
    path = tempfile.mkdtemp(prefix="aiskills-test-")
    test.addCleanup(shutil.rmtree, path, True)
    return path


def copy_repo(test):
    """A throw-away copy of the repository (for red proofs: break the copy, the check must fail)."""
    dest = os.path.join(temp_dir(test), "repo")
    shutil.copytree(ROOT, dest, ignore=IGNORE)
    return dest


def run_tool(script, *args, cwd=None):
    """(exit code, output) of python -I -B tools/<script> <args>."""
    env = dict(os.environ)
    env["PYTHONUTF8"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(TOOLS, script)] + list(args),
                          cwd=cwd or ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", errors="replace")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def replace_in(path, old, new):
    text = read(path)
    if old not in text:
        raise AssertionError("test setup: text not found in %s" % path)
    write(path, text.replace(old, new, 1))
