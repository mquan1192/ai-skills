"""Shared helpers of the q-video tests. Standard library only."""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("QVIDEO_PLUGIN_ROOT") or os.path.dirname(HERE)   # red proofs point this at a mutated copy
SKILLS = os.path.join(PLUGIN, "skills")


def script(skill, name):
    return os.path.join(SKILLS, skill, "scripts", name)


def run(path, *args, cwd=None):
    proc = subprocess.run([sys.executable, "-I", "-B", path] + [str(a) for a in args], stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=300, cwd=cwd)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def write(path, text):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)
    return path


def tmpdir():
    return tempfile.TemporaryDirectory(prefix="qvideo-test-")
