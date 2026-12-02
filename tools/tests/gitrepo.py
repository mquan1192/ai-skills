"""Throw-away git repositories for the tests of the git modes of scan_terms.py and of tools/githooks."""
import os
import shutil
import subprocess
import sys

from helpers import TOOLS, temp_dir, write

GIT = shutil.which("git")
# Neutral test words: an order system. The word list of the tests holds only these.
TERMS = "# test words\norderzeta\n=inv42\n"


def git_env(extra=None):
    env = dict(os.environ)
    for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "AI_SKILLS_TERMS", "AI_SKILLS_ALLOW"):
        env.pop(key, None)
    env.update({
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_AUTHOR_NAME": "Test Author", "GIT_AUTHOR_EMAIL": "test-author",  # git does not check the form
        "GIT_COMMITTER_NAME": "Test Author", "GIT_COMMITTER_EMAIL": "test-author",
        "PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8", "PYTHONDONTWRITEBYTECODE": "1",
    })
    env.update(extra or {})
    return env


def run_scan(*args, cwd=None):
    """(exit code, output) of python -I -B tools/scan_terms.py <args>, without AI_SKILLS_* from the caller."""
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(TOOLS, "scan_terms.py")] + list(args),
                          cwd=cwd or TOOLS, env=git_env(), stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", errors="replace")


def run_git(repo, *args, env=None, data=None):
    """(exit code, output) of git -C <repo> <args>."""
    proc = subprocess.run([GIT, "-C", repo] + list(args), env=env or git_env(), input=data,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", errors="replace")


def git_ok(repo, *args, env=None):
    code, out = run_git(repo, *args, env=env)
    if code != 0:
        raise AssertionError("test setup: git %s failed: %s" % (" ".join(args), out))
    return out


def new_repo(test, name="work"):
    """An empty repository with branch main, plus a word list file outside it. Returns (repo, terms path)."""
    base = temp_dir(test)
    repo = os.path.join(base, name)
    os.makedirs(repo)
    git_ok(repo, "init", "-q", "-b", "main")
    terms = os.path.join(base, "terms.txt")
    write(terms, TERMS)
    return repo, terms


def commit_file(repo, rel, text, message="add file", extra=()):
    write(os.path.join(repo, rel), text)
    git_ok(repo, "add", "--", rel)
    git_ok(repo, "commit", "-q", "--no-verify", "-m", message, *extra)
