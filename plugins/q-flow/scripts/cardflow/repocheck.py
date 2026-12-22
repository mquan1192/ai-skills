#!/usr/bin/env python3
"""repocheck.py - repo-check: what the GitHub repository of the project allows. Read only.

Usage (through flow.py, or alone for tests):
  flow.py repo-check [--repo OWNER/NAME] [--branch NAME] [--gh PROGRAM] [--json]
  python repocheck.py --root <project> ...

It asks the GitHub CLI (`gh api --method GET ...`, never another method, never a field) from the project root:
  repos/<repo>                                          allow_auto_merge, delete_branch_on_merge, default_branch
  repos/<repo>/rules/branches/<branch>                  the rulesets that apply to the branch
  repos/<repo>/branches/<branch>/protection/required_status_checks   the classic branch protection
<repo> is --repo, else {owner}/{repo} (gh fills it in from the git remote of the project). <branch> is --branch, else
the default branch of the repository.

Items, each OK / WARN / UNKNOWN with the reason:
  auto_merge       allow_auto_merge true -> OK, false -> WARN
  delete_branch    delete_branch_on_merge true -> OK, false -> WARN
  rulesets         at least one ruleset rule on the branch -> OK, none -> WARN
  required_checks  a required status check on the branch (ruleset or protection) -> OK; both answered, none -> WARN
An answer gh cannot give (HTTP 403, 404, no gh, no login, no git remote) makes the item UNKNOWN with that reason; it is
never read as "off" or "on". The summary line says whether autonomy may merge by itself: only when required_checks is
OK (design 5.2, #5 A); UNKNOWN never allows it.

Output: one line per item, then "repo-check: OK n . WARN n . UNKNOWN n . auto-merge allowed: yes|no". --json prints
one JSON object instead. Exit code: 0 every item OK, 1 at least one WARN or UNKNOWN, 2 wrong input.
--gh names the program (default: gh on the PATH); a .py file runs with this Python (used by the tests).
Standard library only, Python 3.8+. The only network access is the gh program it starts.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from . import core
except ImportError:                                   # started as a script, or loaded without its package
    _scripts = os.path.dirname(HERE)
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core

ITEMS = ("auto_merge", "delete_branch", "rulesets", "required_checks")
REPO_RE = re.compile(r"^[A-Za-z0-9_.\-]{1,100}/[A-Za-z0-9_.\-]{1,100}$")
BRANCH_RE = re.compile(r"^[A-Za-z0-9_./\-]{1,200}$")
TIMEOUT_S = 60


class Usage(Exception):
    """Wrong input (exit code 2); the message includes the fix."""


def emit(text):
    sys.stdout.write(text + "\n")


class Answer(object):
    def __init__(self, data=None, error=""):
        self.data, self.error = data, error


def gh_command(gh):
    """The argv prefix of the gh program, or None when it cannot be found."""
    if gh:
        if gh.lower().endswith(".py"):
            return [sys.executable, "-I", "-B", gh] if os.path.isfile(gh) else None
        found = shutil.which(gh)
        return [found] if found else None
    found = shutil.which("gh")
    return [found] if found else None


def why(text):
    """A short reason from gh's error output: the HTTP status when there is one; never the whole output."""
    m = re.search(r"HTTP (\d{3})", text or "")
    if m:
        code = m.group(1)
        return {"401": "HTTP 401 (gh is not logged in)", "403": "HTTP 403 (no access to this setting)",
                "404": "HTTP 404 (not found, or no access)"}.get(code, "HTTP %s" % code)
    line = core.one_line((text or "").strip().splitlines()[0] if (text or "").strip() else "")
    if core.find_secrets_in_text(line):
        line = "[MASKED]"
    return ("gh: " + line[:120]) if line else "gh gave no answer"


def make_runner(prefix, cwd):
    """runner(path) -> Answer; one read-only call: gh api --method GET <path>."""
    def run(path):
        if prefix is None:
            return Answer(error="gh not found (install the GitHub CLI and run gh auth login)")
        try:
            proc = subprocess.run(prefix + ["api", "--method", "GET", "-H", "Accept: application/vnd.github+json",
                                            path], cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True,
                                  timeout=TIMEOUT_S)
        except (OSError, subprocess.TimeoutExpired) as exc:
            return Answer(error="gh could not run (%s)" % exc.__class__.__name__)
        out = proc.stdout.decode("utf-8", "replace")
        err = proc.stderr.decode("utf-8", "replace")
        if proc.returncode != 0:
            return Answer(error=why(err + "\n" + out))
        try:
            return Answer(data=json.loads(out or "null"))
        except ValueError:
            return Answer(error="gh answer is not JSON")
    return run


def item(name, state, reason):
    return {"item": name, "state": state, "reason": reason}


def flag(name, key, repo_answer):
    if repo_answer.error:
        return item(name, "UNKNOWN", repo_answer.error)
    value = repo_answer.data.get(key) if isinstance(repo_answer.data, dict) else None
    if value is True:
        return item(name, "OK", "%s is on" % key)
    if value is False:
        return item(name, "WARN", "%s is off" % key)
    return item(name, "UNKNOWN", "%s not in the answer (no admin view of the repository?)" % key)


def ruleset_checks(rules):
    """Names of the required status checks in a rules/branches answer."""
    names = []
    for rule in rules if isinstance(rules, list) else []:
        if isinstance(rule, dict) and rule.get("type") == "required_status_checks":
            params = rule.get("parameters") if isinstance(rule.get("parameters"), dict) else {}
            for c in params.get("required_status_checks") or []:
                if isinstance(c, dict) and c.get("context"):
                    names.append(str(c["context"]))
    return names


def protection_checks(data):
    names = []
    if isinstance(data, dict):
        names += [str(c) for c in data.get("contexts") or [] if c]
        names += [str(c.get("context")) for c in data.get("checks") or [] if isinstance(c, dict) and c.get("context")]
    return names


def check(runner, repo="", branch=""):
    """[item, ...] for ITEMS plus the repository and branch used."""
    target = repo or "{owner}/{repo}"
    repo_answer = runner("repos/" + target)
    if not repo_answer.error and not isinstance(repo_answer.data, dict):
        repo_answer = Answer(error="gh answer is not a repository")
    items = [flag("auto_merge", "allow_auto_merge", repo_answer),
             flag("delete_branch", "delete_branch_on_merge", repo_answer)]
    if not branch and not repo_answer.error:
        branch = str(repo_answer.data.get("default_branch") or "")
    if not branch or not BRANCH_RE.match(branch) or ".." in branch:
        reason = repo_answer.error or "default branch not in the answer"
        items += [item("rulesets", "UNKNOWN", reason), item("required_checks", "UNKNOWN", reason)]
        return items, target, branch
    rules = runner("repos/%s/rules/branches/%s" % (target, branch))
    prot = runner("repos/%s/branches/%s/protection/required_status_checks" % (target, branch))
    if rules.error:
        items.append(item("rulesets", "UNKNOWN", rules.error))
    elif isinstance(rules.data, list) and rules.data:
        items.append(item("rulesets", "OK", "%d rule(s) on %s" % (len(rules.data), branch)))
    else:
        items.append(item("rulesets", "WARN", "no ruleset rule on %s" % branch))
    found = ([] if rules.error else ruleset_checks(rules.data)) + ([] if prot.error else protection_checks(prot.data))
    if found:
        shown = ", ".join(sorted(set(found))[:5])
        items.append(item("required_checks", "OK", "required on %s: %s" % (branch, shown)))
    elif rules.error or prot.error:
        items.append(item("required_checks", "UNKNOWN", "rulesets: %s; protection: %s" % (
            rules.error or "none", prot.error or "none")))
    else:
        items.append(item("required_checks", "WARN", "no required status check on %s" % branch))
    return items, target, branch


def auto_merge_allowed(items):
    """Autonomy may merge by itself only when required_checks is OK."""
    return any(i["item"] == "required_checks" and i["state"] == "OK" for i in items)


def parser():
    ap = argparse.ArgumentParser(prog="flow.py repo-check", description=__doc__.split("\n")[0])
    ap.add_argument("--repo", default="", help="OWNER/NAME (default: from the git remote, through gh)")
    ap.add_argument("--branch", default="", help="branch to check (default: the default branch)")
    ap.add_argument("--gh", default="", help="the gh program (default: gh on the PATH)")
    ap.add_argument("--json", action="store_true", help="one JSON object instead of the lines")
    ap.add_argument("--root", default="", help=argparse.SUPPRESS)
    return ap


def main(argv, root, runner=None):
    args = parser().parse_args(argv)
    try:
        if args.repo and not REPO_RE.match(args.repo):
            raise Usage("--repo '%s' must be OWNER/NAME (letters, digits, _ . -)." % args.repo)
        if args.branch and (not BRANCH_RE.match(args.branch) or ".." in args.branch):
            raise Usage("--branch '%s' is not a branch name." % args.branch)
        root = root or core.resolve_root(args.root, HERE)
    except Usage as exc:
        emit("ERROR: %s" % exc)
        return 2
    except core.CfError as exc:
        emit(exc.message)
        return 2
    if runner is None:
        runner = make_runner(gh_command(args.gh), root)
    items, target, branch = check(runner, args.repo, args.branch)
    allowed = auto_merge_allowed(items)
    if args.json:
        emit(json.dumps({"repo": target, "branch": branch, "items": items, "auto_merge_allowed": allowed},
                        ensure_ascii=False))
    else:
        for i in items:
            emit("%-7s %s: %s" % (i["state"], i["item"], i["reason"]))
        count = dict((s, len([i for i in items if i["state"] == s])) for s in ("OK", "WARN", "UNKNOWN"))
        emit("repo-check: OK %d %s WARN %d %s UNKNOWN %d %s auto-merge allowed: %s" % (
            count["OK"], core.DOT, count["WARN"], core.DOT, count["UNKNOWN"], core.DOT, "yes" if allowed else "no"))
    return 0 if all(i["state"] == "OK" for i in items) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], ""))
