"""cardtest.py - shared helpers of the card-flow tests (tests/test_cards_*.py). Standard library only.

Every test works on a FAKE project in a temporary folder (the project folder name holds a space and Japanese /
Vietnamese letters) with .workflow/workflow.config.json (a copy of config/workflow.config.example.json); nothing here
touches a real project. tree() sets the fake project to mode team + task-folder zones (the full role flow) and adds
the team keys of config/workflow.config.team.json, as the installer does in team mode; tree(solo=True) keeps the
example as shipped (mode solo, in-place zones, no team keys). The commands run in this process through
cardflow.cli.main (fast); test_cards_cli.py also runs scripts/flow.py as a program. Fake secrets are assembled at run
time so no source file matches the secret scan.
"""
import contextlib
import hashlib
import io
import json
import os
import re
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import PLUGIN  # noqa: E402

SCRIPTS = os.path.join(PLUGIN, "scripts")
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)
from cardflow import cli, core, gate  # noqa: E402

CONFIG_EXAMPLE = os.path.join(PLUGIN, "config", "workflow.config.example.json")
CONFIG_TEAM = os.path.join(PLUGIN, "config", "workflow.config.team.json")
DOT = "\u00b7"
ARROW = "\u2192"
DASH = "\u2014"
PY = '"%s"' % sys.executable                 # this Python, quoted for a gate.tests command line
TEST_OK = "import sys\n\nif __name__ == \"__main__\":\n    sys.exit(0)\n"
TEST_FAIL = "import sys\n\nif __name__ == \"__main__\":\n    print(\"boom\")\n    sys.exit(3)\n"
Z1 = "2026-11/09_01-fake-task/out/tools/fake"
Z2 = "2026-11/09_01-fake-task/out/scripts/process"
APPROVE = 'owner 09/11 09:40: "ok, build and install it" -> approves scripts/process/'
SAMPLE_PREFIX = "flowtest-cards-"


class R(object):
    def __init__(self, code, text):
        self.exit = code
        self.out = text

    def __repr__(self):
        return "exit {}:\n{}".format(self.exit, self.out)


def wf(path, text="x", encoding="utf-8"):
    folder = os.path.dirname(path)
    if folder and not os.path.isdir(folder):
        os.makedirs(folder)
    with open(path, "wb") as handle:
        handle.write(text.encode(encoding))


def rf(path):
    with open(path, "rb") as handle:
        return handle.read().decode("utf-8")


def rj(path):
    return json.loads(rf(path))


def P(w, rel):
    return os.path.join(w, *rel.split("/"))


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def run(cmd, args, w, cwd=None):
    """One flow.py command in this process: run('ticket', ['send', '001-fake', '--as', 'LEAD'], W)."""
    argv = [cmd] + list(args) + (["--root", w] if w else [])
    buf = io.StringIO()
    old = os.getcwd()
    try:
        if cwd:
            os.chdir(cwd)
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
            code = cli.main(argv, SCRIPTS)
    finally:
        os.chdir(old)
    return R(code, buf.getvalue())


def tree_hash(folder):
    lines = []
    for base, dirs, names in os.walk(folder):
        dirs.sort()
        for name in sorted(names):
            full = os.path.join(base, name)
            with open(full, "rb") as handle:
                lines.append(os.path.relpath(full, folder) + "|" + hashlib.sha256(handle.read()).hexdigest())
    return "\n".join(lines)


def reasons(text):
    return [l.strip() for l in text.replace("\r\n", "\n").split("\n") if l.startswith("  - ")]


def set_cfg(w, change):
    """change(config dict) edits the fake project's config in place."""
    f = P(w, ".workflow/workflow.config.json")
    data = json.loads(rf(f))
    change(data)
    wf(f, json.dumps(data, indent=2, ensure_ascii=False))


def digest(w, card="001-fake"):
    r = run("manifest", [card], w)
    m = re.search(r"digest: ([0-9a-f]{64})", r.out)
    return m.group(1) if m else "(no digest: %s)" % r.out.strip()


def new_card(w, card="001-fake", zones=(Z1,), protected=(), decisions=(), state="BUILDING"):
    d = P(w, "docs/cards/" + card)
    os.makedirs(os.path.join(d, "handoff"), exist_ok=True)
    fm = ("---\ncard: %s\ntitle: fake card\ntask: T-20260109-99\nzones: [%s]   # comment, with: [brackets]\n"
          "state: %s\nrisk_class: low\nprotected_paths: [%s]\n---\n" % (card, ", ".join(zones), state,
                                                                      ", ".join(protected)))
    dec = "\n".join("- " + x for x in decisions)
    body = ("\n# fake card\n\n## Decisions\n%s\n\n## Takeover\n- x\n\n## State log\n- 09/11 09:00 DRAFT - LEAD\n\n"
            "## NEXT\n- x\n" % dec)
    wf(os.path.join(d, "CARD.md"), fm + body)
    wf(os.path.join(d, "log.md"), "# log - %s\n\n- 09/11 09:00 LEAD %s done: card %s doing: - %s next: - %s check: -\n"
       % (card, DOT, DOT, DOT, DOT))
    for z in zones:
        try:
            os.makedirs(P(w, z), exist_ok=True)
        except (OSError, ValueError):
            pass                                  # invalid test zones: no folder
    return d


def add_ticket(w, card, n, frm, to, phase, state, digest_value="", hist=None, verdict="PASS", verdict_agent=""):
    """A hand-made ticket (as LEAD writes them). hist entries: 'at|by|state|note' or 'at|by|state|note|agent'."""
    if not hist:
        import datetime
        at = (datetime.datetime.now() - datetime.timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M")
        hist = ["%s|%s|SENT|sent" % (at, frm)]
        if state != "SENT":
            note = "x"
            if state == "DONE" and to == "REVIEW":
                note = "%s reviewed" % verdict
            if state == "DONE":
                hist.append("%s|%s|ACCEPTED|ok" % (at, to))
            hist.append("%s|%s|%s|%s%s" % (at, to, state, note,
                                           "|" + verdict_agent if verdict_agent and state == "DONE" else ""))
    entries = []
    for h in hist:
        parts = h.split("|")
        e = {"at": parts[0], "by": parts[1], "state": parts[2], "note": parts[3]}
        if len(parts) > 4 and parts[4]:
            e["agent"] = parts[4]
        entries.append(e)
    data = {"card": card, "n": n, "from": frm, "to": to, "phase": phase, "manifest_digest": digest_value,
            "state": state, "agent": "test", "history": entries}
    wf(P(w, "docs/cards/%s/handoff/H-%02d.json" % (card, n)), json.dumps(data, indent=2))


def policy_hash(w):
    return gate.policy_hash(core.Project(w))


def write_gate(w, digest_value, result="PASS", card="001-fake", ps_hosts=("ps7",), python=True, no_policy=False):
    """A hand-made receipt: one PASS entry per test file under the fake task folders (2026-11/): test_*.py on host
    python (unless python=False), *.Tests.ps1 on each host of ps_hosts. policy_sha256 = the release rules of the
    config now (no_policy: a receipt of the old form, made before the policy check)."""
    tests = []
    top = P(w, "2026-11")
    for base, dirs, names in os.walk(top):
        dirs.sort()
        for name in sorted(names):
            rel = os.path.relpath(os.path.join(base, name), w).replace(os.sep, "/")
            kind = gate.test_kind(rel)
            hosts = ["python"] if kind == "python" and python else (list(ps_hosts) if kind == "ps" else [])
            for h in hosts:
                tests.append({"file": rel, "host": h, "version": "x", "exit": 0, "result": "PASS"})
    rec = {"manifest_digest": digest_value, "tests": tests}
    if not no_policy:
        rec["policy_sha256"] = policy_hash(w)
    rec["result"] = result
    rec["at"] = "2026-11-09T10:00"
    wf(P(w, "docs/cards/%s/receipts/gate.json" % card), core.to_json(rec) + "\n")


class CardCase(unittest.TestCase):
    """Base class: fake projects in temporary folders, removed after each test."""

    def tree(self, tag="t", solo=False):
        top = tempfile.mkdtemp(prefix=SAMPLE_PREFIX + tag + "-")
        self.addCleanup(shutil.rmtree, top, True)
        w = os.path.join(top, "Proj Work \u30c6\u1ea1")
        for d in ("kb", "docs/cards", "docs/process", "lead", ".workflow"):
            os.makedirs(P(w, d))
        wf(P(w, ".workflow/workflow.config.json"), rf(CONFIG_EXAMPLE))
        if not solo:
            team = rj(CONFIG_TEAM)

            def change(c):
                c.setdefault("team", team["team"])
                c["mode"] = "team"
                c["zones"]["mode"] = "task-folder"
                c["paths"]["scripts"] = "scripts/process"
                c["paths"]["process_log"] = "process-log"
                c["paths"]["trash"] = "_trash"
                c["protected_paths"] = ["AGENTS.md", "CLAUDE.md", ".claude/", "scripts/process/", ".github/workflows/",
                                        "hooks/", "migrations/"]
            set_cfg(w, change)
        return w

    def release_tree(self, tag="rel", protected=("scripts/process/",), decisions=(APPROVE,), no_gate=False,
                     verdict="PASS"):
        """A team card ready for release: zones tools/fake + scripts/process, empty baseline, H-01 DONE,
        H-02 REVIEW DONE <verdict>, gate PASS."""
        w = self.tree(tag)
        cd = new_card(w, "001-fake", (Z1, Z2), protected, decisions)
        wf(os.path.join(cd, "baseline.manifest"), "")
        wf(os.path.join(P(w, Z1), "tool.py"), "print(1)\n")
        wf(os.path.join(P(w, Z2), "a.py"), "print(2)\n")
        wf(os.path.join(P(w, Z2), "tests", "test_ok.py"), TEST_OK)
        dg = digest(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "DONE")
        add_ticket(w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg, verdict=verdict)
        if not no_gate:
            write_gate(w, dg)
        return core.Rec(w=w, digest=dg, z1=P(w, Z1), z2=P(w, Z2), card=cd)

    def check(self, ok, text=""):
        self.assertTrue(ok, text)

    def refused(self, r, pattern=None):
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("REFUSED", r.out)
        if pattern:
            self.assertRegex(r.out, pattern)


def main():
    unittest.main(verbosity=1)
