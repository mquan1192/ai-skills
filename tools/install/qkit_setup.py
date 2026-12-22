#!/usr/bin/env python3
"""qkit_setup.py - install or upgrade Q Kit in one project folder, on Windows and Linux. Standard library only, Python 3.8+.

  python3 tools/install/qkit_setup.py plan     --target <project> [--from auto|fresh|2.1.0|...|3.1.0] [--way plugin|folder]
                                                [--env local|cloud] [--enable q-flow,q-video,...] [--router auto|go|python]
  python3 tools/install/qkit_setup.py apply    --target <project> (same options) [--expect <plan digest>]
  python3 tools/install/qkit_setup.py rollback --target <project> [--backup <stamp>] [--apply]
  python3 tools/install/qkit_setup.py backups  --target <project>
  python3 tools/install/qkit_setup.py config   --target <project> [--apply]
On Windows use "python" or "py -3" instead of "python3"; the commands are the same.

What it does (dry run first; nothing is written without "apply" or "--apply"):

* Finds what the project has (--from auto): nothing (fresh); ai-skills 2.1.0-2.4.0 (marketplace "ai-skills" pointing to a
  folder); Q Kit 3.0.1 (.claude/ai-skills/v3.0.1) or 3.1.0 (.claude/qkit/v3.1.0) installed by script; folder installs
  (<state>/install-record.json of q-kb, q-flow, q-design, q-write). Version 1, 2.0.x, 3.0.0, an unknown version, or
  packages installed with "claude plugin" only: exit 1, nothing written (the last case: install-cli.ps1, then "config").
* Plugin way (default for --env local): copies the packages into <project>/.claude/qkit/v<version>/<package>-v<version>/,
  writes its marketplace.json and qkit-install.json, points marketplace "qkit" of .claude/settings.json there and sets
  q-<package>@qkit keys. 2.x keys <package>@ai-skills become q-<package>@qkit (off stays off); marketplace "ai-skills"
  is dropped; state files .claude/ai-skills.auto.json and .ai-skills.json get their qkit names. The old version folder
  stays where it is. K-2: --enable adds any package of the repo, also one that had no key (q-flow from 2.x).
  K-3: a child project whose marketplace points into the .claude folder of a parent project is accepted; the plan shows
  the parent folder. When the parent already has the new version, the child shares it; otherwise the child gets its own.
* Folder way (default for --env cloud, or when only folder installs are found): runs plugins/<package>/setup/install.py
  of the repo for q-kb, q-flow (--folder) and q-design; in cloud the marketplace path is relative to the project.
* Both ways at once (folder skills / hooks next to the q-core plugin: every reminder twice, doctor D6): plan shows it
  and apply refuses until --way plugin (recorded folder hooks removed from settings.json, folder skill folders moved
  into the backup) or --way folder (the plugin keys of the folder packages set to false) is given.
* Config: .workflow/workflow.config.json goes to schema 3 through plugins/q-flow/setup/install.py --migrate-only.
* Plugin way over folder records of q-kb / q-flow (.qkb/, .workflow/ made by their install.py): that install.py of the
  repo runs again with the recorded options (q-kb without folder skills: --init-data), so the copied scripts and
  .workflow/models.json come from the new version (L-2). Not for a record whose skills / hooks --way plugin removes.
* Backup first: every path that changes is copied to <project>/.qkit-backup/<yyyyMMdd-HHmmss>/before/ with
  manifest-before.txt; the table of changes is written to setup.log there. rollback puts every path back byte for byte
  (folder installs through their own install.py --rollback) and moves what the run created into the backup, the
  folder installers' own <state>/backup/<stamp> included: nothing is deleted; anything of the run still left is exit 5.
  A failure in the middle of apply rolls back by itself.

Exit codes: 0 done / dry run OK / nothing to do · 1 refused (unsupported version, unknown files, both ways without
--way), nothing written · 2 bad arguments (the argument is named) · 3 the disk changed after plan (--expect) or
during apply · 5 rollback does not match SHA-256 or left something of the run.
Output: one summary line ("qkit_setup: PLAN OK - 42 thay doi - 3 khoa bo - log <path>"); the details are in the log.
Messages are Vietnamese without diacritics (any console).
"""
import argparse
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(REPO, "shared"))
from aiskills import installer_core as core  # noqa: E402

TOOL = "qkit_setup"
MARKET = "qkit"
OLD_MARKET = "ai-skills"
CORE = "q-core"
MARKET_REL = ".claude/qkit"
PREV_REL = ".claude/ai-skills"
STATE_NAME = "qkit-install.json"
BACKUP_REL = ".qkit-backup"
SETTINGS = ".claude/settings.json"
CONFIG = ".workflow/workflow.config.json"
OLD2 = ("2.1.0", "2.2.0", "2.2.1", "2.3.0", "2.3.1", "2.4.0")
# 3.x installs by script: version -> folder of that version (relative to the project) and the SHA-256 list of its files
PREV3 = {"3.0.1": (PREV_REL + "/v3.0.1", "sha-3.0.1.txt"), "3.1.0": (MARKET_REL + "/v3.1.0", "sha-3.1.0.txt")}
RENAME_SINCE = "3.0.0"
RENAMES = ((".claude/ai-skills.auto.json", ".claude/qkit.auto.json"), (".ai-skills.json", ".qkit.json"))
L4_SKILLS = ("q-design:extract", "q-design:liquid-glass")
ROUTER_EVENTS = ("SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure")
PY_HOOK = 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin q-core'
GO_EXE = "go/bin/q.exe"
SKIP_DIRS = ("__pycache__", ".pytest_cache")
# folder installs: state folder -> plugin; FOLDER_ARGS: extra arguments of install.py for a new folder install
FOLDER_STATES = ((".qkb", "q-kb"), (".workflow", "q-flow"), (".design", "q-design"), (".writing-style", "q-write"))
FOLDER_INSTALLERS = ("q-kb", "q-flow", "q-design")
FOLDER_ARGS = {"q-flow": ["--folder"]}
STATE_OF = dict((p, st) for st, p in FOLDER_STATES)
# L-2 (P5-2a): plugin way over a folder record of these: their install.py runs again (copied scripts, models.json)
REFRESH_INSTALLERS = ("q-kb", "q-flow")
OLD_TRACES = (".qkb/install/installed.json", ".webdesign/install-record.json")   # version 1 records
EXIT_OK, EXIT_REFUSED, EXIT_ARGS, EXIT_CHANGED, EXIT_ROLLBACK = 0, 1, 2, 3, 5


class Stop(Exception):
    """Refusal or failure: exit code + one message line (no diacritics)."""

    def __init__(self, code, message):
        Exception.__init__(self, message)
        self.code = code
        self.message = message


# ---------------------------------------------------------------- small helpers

def rel_join(root, rel):
    return os.path.join(root, *rel.split("/"))


def norm(path):
    return os.path.normcase(os.path.normpath(os.path.abspath(path)))


def same_path(a, b):
    return bool(a) and bool(b) and norm(a) == norm(b)


def is_under(path, root):
    p, r = norm(path), norm(root)
    return p != r and p.startswith(r.rstrip(os.sep) + os.sep)


def read_json(path):
    with open(path, "rb") as handle:
        data = handle.read()
    return json.loads(data.decode("utf-8-sig"))


def dump_json(obj):
    return json.dumps(obj, ensure_ascii=False, indent=2) + "\n"


def write_text(path, text):
    folder = os.path.dirname(path)
    if folder and not os.path.isdir(folder):
        os.makedirs(folder)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def sha_bytes(data):
    return hashlib.sha256(data).hexdigest()


def version_tuple(v):
    m = re.match(r"^(\d+)\.(\d+)\.(\d+)$", str(v or ""))
    return tuple(int(x) for x in m.groups()) if m else None


def short(value, limit=60):
    text = json.dumps(value, ensure_ascii=True)
    return text if len(text) <= limit else text[:limit - 3] + "..."


def walk_files(root):
    """Relative paths ('/') of every file under root, without __pycache__ / .pytest_cache; and empty folders."""
    files, empty = [], []
    for d, dirs, names in os.walk(root):
        dirs[:] = sorted(x for x in dirs if x not in SKIP_DIRS)
        rel = os.path.relpath(d, root).replace(os.sep, "/")
        rel = "" if rel == "." else rel
        if not dirs and not names and rel:
            empty.append(rel)
        for n in sorted(names):
            files.append((rel + "/" + n) if rel else n)
    return files, empty


def manifest(root, rels):
    """Manifest of a group of paths: '<sha256>  <rel>' per file, 'D  <rel>' empty folder, '-  <rel>' missing.
    Sorted; digest = SHA-256 of the text (LF)."""
    lines = []
    for rel in rels:
        full = rel_join(root, rel)
        if os.path.isfile(full):
            lines.append("%s  %s" % (core.sha256_file(full), rel))
        elif os.path.isdir(full):
            files, empty = walk_files(full)
            if not files and not empty:
                lines.append("D  %s" % rel)
            for e in empty:
                lines.append("D  %s/%s" % (rel, e))
            for f in files:
                lines.append("%s  %s/%s" % (core.sha256_file(os.path.join(full, *f.split("/"))), rel, f))
        else:
            lines.append("-  %s" % rel)
    lines.sort()
    text = "".join(line + "\n" for line in lines)
    return sha_bytes(text.encode("utf-8")), text


def copy_tree(src, dst, exclude=()):
    """Copy a folder (without __pycache__ and the relative sub-folders in exclude); every file is checked by SHA-256."""
    files, empty = walk_files(src)
    n = 0
    for e in empty:
        os.makedirs(rel_join(dst, e), exist_ok=True)
    for f in files:
        if any(f == x or f.startswith(x + "/") for x in exclude):
            continue
        s, d = rel_join(src, f), rel_join(dst, f)
        os.makedirs(os.path.dirname(d), exist_ok=True)
        shutil.copy2(s, d)
        if core.sha256_file(s) != core.sha256_file(d):
            raise Stop(EXIT_CHANGED, "chep %s: file khac nguon" % f)
        n += 1
    os.makedirs(dst, exist_ok=True)
    return n


def copy_any(src, dst):
    if os.path.isdir(src):
        shutil.copytree(src, dst)
    else:
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(src, dst)


def move_into(src, dst):
    """Move src to dst; when dst exists, add -1, -2 ... Returns the destination used."""
    base, i = dst, 0
    while os.path.exists(dst):
        i += 1
        dst = "%s-%d" % (base, i)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.move(src, dst)
    return dst


def python_cmd():
    return [sys.executable, "-B"]


def run(cmd, cwd=None, timeout=600):
    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env, timeout=timeout)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def last_line(text):
    lines = [x for x in text.splitlines() if x.strip()]
    return lines[-1].strip() if lines else ""


def selftest(exe, timeout_ms):
    """Run '<q.exe> --selftest' with a time limit. Returns dict(ok, reason, line, ms)."""
    if not os.path.isfile(exe):
        return {"ok": False, "reason": "missing", "line": "", "ms": 0}
    if os.name != "nt":
        return {"ok": False, "reason": "not-windows", "line": "", "ms": 0}
    start = datetime.datetime.now()
    try:
        proc = subprocess.run([exe, "--selftest"], stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              timeout=max(1, timeout_ms) / 1000.0)
    except subprocess.TimeoutExpired:
        return {"ok": False, "reason": "timeout", "line": "", "ms": timeout_ms}
    except OSError as exc:
        return {"ok": False, "reason": "blocked", "line": str(exc)[:120], "ms": 0}
    ms = int((datetime.datetime.now() - start).total_seconds() * 1000)
    line = (proc.stdout.decode("utf-8", "replace").splitlines() or [""])[0].strip()
    ok = proc.returncode == 0 and line.startswith("selftest: OK")
    return {"ok": ok, "reason": "ok" if ok else "fail", "line": line, "ms": ms}


def router_ok(hooks_json):
    """True when every router event of q-core's hooks.json runs the Python router through run-hook.sh."""
    data = read_json(hooks_json)
    for ev in ROUTER_EVENTS:
        found = False
        for group in (data.get("hooks") or {}).get(ev) or []:
            for h in group.get("hooks") or []:
                if h.get("command") == PY_HOOK:
                    found = True
        if not found:
            return False
    return True


# ---------------------------------------------------------------- reading the project

def load_settings(target):
    path = rel_join(target, SETTINGS)
    if not os.path.isfile(path):
        return None, b""
    with open(path, "rb") as handle:
        raw = handle.read()
    if raw.startswith(b"\xef\xbb\xbf"):
        raise Stop(EXIT_REFUSED, "settings.json co BOM; khong xu ly")
    try:
        data = json.loads(raw.decode("utf-8"))
    except ValueError as exc:
        raise Stop(EXIT_REFUSED, "settings.json khong phai JSON hop le (%s); sua roi chay lai" % exc)
    if not isinstance(data, dict):
        raise Stop(EXIT_REFUSED, "settings.json khong phai mot doi tuong JSON")
    return data, raw


def market_path(settings, name):
    """Folder of a marketplace in settings.json: None when absent, '' when it is not a folder."""
    m = (settings or {}).get("extraKnownMarketplaces")
    if not isinstance(m, dict) or name not in m:
        return None
    try:
        return str(m[name]["source"]["path"])
    except (KeyError, TypeError):
        return ""


def on_plugins(settings, market):
    keys = (settings or {}).get("enabledPlugins")
    if not isinstance(keys, dict):
        return [], []
    on, off = [], []
    for k, v in keys.items():
        if k.endswith("@" + market):
            (on if v is True else off).append(k[:-len(market) - 1])
    return on, off


def folder_records(target):
    """Folder installs of the project: list of dict(state, plugin, version, skills, hooks, record)."""
    out = []
    for state, plugin in FOLDER_STATES:
        path = rel_join(target, state + "/" + core.RECORD)
        if not os.path.isfile(path):
            continue
        try:
            rec = read_json(path)
        except ValueError:
            raise Stop(EXIT_REFUSED, "%s/%s khong doc duoc" % (state, core.RECORD))
        if not isinstance(rec, dict) or "schema" not in rec:
            raise Stop(EXIT_REFUSED, "ban ghi cai dat version 1 (%s/%s): len 3.0.1 truoc" % (state, core.RECORD))
        skills = sorted(set("/".join(e["dest"].split("/")[:3]) for e in rec.get("files") or []
                            if str(e.get("dest", "")).startswith(".claude/skills/") and e["dest"].count("/") >= 3))
        hooks = sorted(((rec.get("settings") or {}).get("entries") or {}).keys())
        out.append({"state": state, "plugin": plugin, "version": str(rec.get("version", "")), "skills": skills,
                    "hooks": hooks, "record": rec})
    return out


def old_traces(target):
    for rel in OLD_TRACES:
        if os.path.exists(rel_join(target, rel)):
            return "ban ghi cai dat version 1 (%s)" % rel
    d = rel_join(target, PREV_REL)
    if os.path.isdir(d):
        for name in sorted(os.listdir(d)):
            m = re.match(r"^v(\d+\.\d+\.\d+)$", name)
            if m and m.group(1) not in PREV3:
                return "thu muc %s/%s" % (PREV_REL, name)
    return ""


def split_install_dir(path):
    """'<root>/.claude/(ai-skills|qkit)/v<ver>' -> (root, ver) or (None, None)."""
    m = re.match(r"^(?P<root>.+)[\\/]\.claude[\\/](ai-skills|qkit)[\\/]v(?P<ver>\d+\.\d+\.\d+)$",
                 os.path.normpath(path))
    return (m.group("root"), m.group("ver")) if m else (None, None)


def plugin_version(folder):
    try:
        return str(read_json(os.path.join(folder, ".claude-plugin", "plugin.json")).get("version", ""))
    except (OSError, ValueError):
        return ""


# ---------------------------------------------------------------- the plan

class Plan(object):
    def __init__(self, args):
        self.args = args
        self.target = os.path.abspath(args.target)
        self.source = os.path.abspath(args.source or REPO)
        self.log = []            # detail lines (setup.log)
        self.changes = []        # one line per change
        self.warnings = []
        self.dropped_keys = 0
        self.touched = []        # relative paths this run may change (backup + rollback)
        self.created_dirs = []   # relative folders this run creates when missing
        self.moves = []          # relative paths moved into the backup (skill folders of --way plugin)
        self.folder_steps = []   # plugins whose setup/install.py runs (folder way)
        self.created_states = []  # state folders of those plugins that do not exist yet
        self.refresh_steps = []  # plugin way: plugins whose recorded folder install is run again (L-2)
        self.refresh_args = {}   # extra arguments of those runs
        self.refresh_dirs = False  # a refreshed record has skills / hooks (.claude/skills, hooks may change)
        self.settings_new = None
        self.new_dir = None      # absolute folder of the new version (plugin way), None when shared / not used
        self.market_value = None
        self.config = None
        self.gitignore_add = False

    def note(self, line):
        self.log.append(line)

    def change(self, line):
        self.changes.append(line)
        self.log.append("  + " + line)

    def warn(self, line):
        self.warnings.append(line)
        self.log.append("  CANH BAO " + line)


def read_source(plan):
    src = plan.source
    mp_path = os.path.join(src, ".claude-plugin", "marketplace.json")
    if not os.path.isfile(mp_path):
        raise Stop(EXIT_REFUSED, "nguon %s khong co .claude-plugin/marketplace.json" % src)
    mp = read_json(mp_path)
    if mp.get("name") != MARKET:
        raise Stop(EXIT_REFUSED, "nguon khong phai Q Kit: marketplace.json ten '%s'" % mp.get("name"))
    plan.mp_names = [p["name"] for p in mp.get("plugins") or []]
    plan.optional = [p["name"] for p in mp.get("plugins") or [] if "optional" in (p.get("tags") or [])]
    if CORE not in plan.mp_names or CORE in plan.optional:
        raise Stop(EXIT_REFUSED, "marketplace.json cua nguon thieu %s (hoac %s co tag optional)" % (CORE, CORE))
    plan.version = plugin_version(os.path.join(src, "plugins", CORE))
    if not version_tuple(plan.version):
        raise Stop(EXIT_REFUSED, "khong doc duoc ban cua plugins/%s/.claude-plugin/plugin.json" % CORE)
    for name in plan.mp_names:
        v = plugin_version(os.path.join(src, "plugins", name))
        if v != plan.version:
            raise Stop(EXIT_REFUSED, "plugins/%s ban '%s', can %s" % (name, v, plan.version))
    if not router_ok(os.path.join(src, "plugins", CORE, "hooks", "hooks.json")):
        raise Stop(EXIT_REFUSED, "hooks.json cua q-core thieu lenh router Python o mot trong %s" % ", ".join(ROUTER_EVENTS))
    plan.rename_plugins, plan.rename_skills = {}, []
    rm = os.path.join(src, "shared", "rename-map.json")
    if os.path.isfile(rm):
        for e in read_json(rm).get("entries") or []:
            if e.get("since") == RENAME_SINCE and e.get("kind") == "plugin":
                plan.rename_plugins[e["old"]] = e["new"]
            elif e.get("since") == RENAME_SINCE and e.get("kind") == "skill":
                plan.rename_skills.append(e)


def prev_names(sums):
    names = set()
    with open(os.path.join(HERE, sums), encoding="utf-8") as handle:
        for line in handle:
            m = re.match(r"^[0-9a-f]{64}  ([^/]+)/", line)
            if m:
                names.add(m.group(1))
    return names


def prev_changed(prev_dir, plugins, version, sums):
    """Files in the package folders of an installed 3.x that differ from the released version (user edits)."""
    want = {}
    with open(os.path.join(HERE, sums), encoding="utf-8") as handle:
        for line in handle:
            m = re.match(r"^([0-9a-f]{64})  (.+)$", line.rstrip("\n"))
            if m:
                want[m.group(2)] = m.group(1)
    out = []
    for p in plugins:
        root = os.path.join(prev_dir, "%s-v%s" % (p, version))
        if not os.path.isdir(root):
            continue
        for f in walk_files(root)[0]:
            if re.search(r"(^|/)q\.exe\.(ok|bad|off)$", f):
                continue
            rel = p + "/" + f
            if rel not in want:
                out.append("them: " + rel)
            elif want[rel] != core.sha256_file(rel_join(root, f)):
                out.append("sua: " + rel)
    return out


def detect(plan):
    """Fill plan.kind and what the kind needs. Refusals raise Stop(1)."""
    t = plan.target
    s, raw = load_settings(t)
    plan.settings, plan.settings_raw = s, raw
    plan.records = folder_records(t)
    plan.prev = None
    plan.shared_parent = None
    plan.old2 = None
    qk = market_path(s, MARKET)
    old = market_path(s, OLD_MARKET)
    old_on, old_off = on_plugins(s, OLD_MARKET)
    qk_on, qk_off = on_plugins(s, MARKET)
    plan.qk_on = qk_on
    if qk is not None:
        qk_full = os.path.normpath(os.path.join(t, qk)) if qk else ""
        root, ver = split_install_dir(qk_full) if qk_full else (None, None)
        st = os.path.join(qk_full, STATE_NAME) if qk_full else ""
        if qk_full and ver == plan.version and os.path.isfile(st):
            plan.kind = "current"
            plan.current_dir = qk_full
            return
        if not (root and os.path.isfile(st)):
            if plan.args.way == "folder" or plan.args.env == "cloud":
                plan.kind = "folder" if plan.records else "fresh"
                plan.market_kept = qk
                return
            raise Stop(EXIT_REFUSED, "marketplace '%s' (%s) khong phai ban do bo cai script cai; cai bang claude plugin: "
                                     "chay install-cli.ps1, roi '%s config'" % (MARKET, qk, TOOL))
        try:
            psv = str(read_json(st).get("version", ""))
        except ValueError:
            raise Stop(EXIT_REFUSED, "%s khong phai JSON hop le" % st)
        if psv not in PREV3 or psv != ver:
            raise Stop(EXIT_REFUSED, "marketplace '%s' ban '%s' tai %s; nhan %s. Ban 1, 2.0.x, 3.0.0: len 3.0.1 truoc"
                       % (MARKET, psv, qk, ", ".join(sorted(PREV3))))
        rel_dir, sums = PREV3[psv]
        if same_path(root, t):
            pass
        elif is_under(t, root):
            plan.shared_parent = root                                    # K-3
        else:
            raise Stop(EXIT_REFUSED, "thu muc goi %s khong thuoc du an nay hay du an cha" % qk_full)
        if not same_path(qk_full, rel_join(root, rel_dir)):
            raise Stop(EXIT_REFUSED, "ban %s phai nam o %s, khong phai %s" % (psv, rel_dir, qk_full))
        mpj = os.path.join(qk_full, ".claude-plugin", "marketplace.json")
        try:
            pj0 = read_json(mpj)
        except (OSError, ValueError):
            raise Stop(EXIT_REFUSED, "khong doc duoc %s" % mpj)
        if pj0.get("name") != MARKET or str((pj0.get("metadata") or {}).get("version")) != psv:
            raise Stop(EXIT_REFUSED, "%s ten/ban khong khop %s %s" % (mpj, MARKET, psv))
        plugins = [p["name"] for p in pj0.get("plugins") or []]
        for p in plugins:
            if plugin_version(os.path.join(qk_full, "%s-v%s" % (p, psv))) != psv:
                raise Stop(EXIT_REFUSED, "goi %s-v%s khong phai ban %s" % (p, psv, psv))
        alias = qk_full + "-alias"
        if old is not None and not same_path(os.path.join(t, old), alias):
            raise Stop(EXIT_REFUSED, "marketplace '%s' tro '%s', khong phai bi danh cua %s" % (OLD_MARKET, old, psv))
        plan.kind = psv
        plan.prev = {"dir": qk_full, "version": psv, "plugins": plugins, "enabled": qk_on, "sums": sums,
                     "router_off": os.path.exists(os.path.join(qk_full, "%s-v%s" % (CORE, psv), *GO_EXE.split("/")))
                     and os.path.exists(os.path.join(qk_full, "%s-v%s" % (CORE, psv), *(GO_EXE + ".off").split("/"))),
                     "changed": prev_changed(qk_full, plugins, psv, sums),
                     "alias": alias if (os.path.isdir(alias) and is_under(alias, t)) else None,
                     "old_keys": old_on + old_off}
        return
    if old is not None:
        old_full = os.path.normpath(os.path.join(t, old)) if old else ""
        omp = os.path.join(old_full, ".claude-plugin", "marketplace.json") if old_full else ""
        if not omp or not os.path.isfile(omp):
            raise Stop(EXIT_REFUSED, "marketplace '%s' khong tro thu muc co .claude-plugin/marketplace.json ('%s'); "
                                     "cai bang claude plugin: install-cli.ps1" % (OLD_MARKET, old))
        oj = read_json(omp)
        if not (old_on or old_off):
            raise Stop(EXIT_REFUSED, "settings.json co marketplace '%s' nhung khong co khoa <goi>@%s" % (OLD_MARKET, OLD_MARKET))
        if not plan.rename_plugins:
            raise Stop(EXIT_REFUSED, "nguon thieu shared/rename-map.json (dong plugin since %s)" % RENAME_SINCE)
        kind = str((oj.get("metadata") or {}).get("version") or "")
        on2, off2 = [], []
        for p in old_on + old_off:
            if p not in plan.rename_plugins:
                raise Stop(EXIT_REFUSED, "goi '%s@%s' khong co trong rename-map; gop bang tay" % (p, OLD_MARKET))
            e = [x for x in oj.get("plugins") or [] if x.get("name") == p]
            if len(e) != 1 or not isinstance(e[0].get("source"), str):
                raise Stop(EXIT_REFUSED, "%s khong co goi '%s' (source thu muc)" % (omp, p))
            pv = plugin_version(os.path.normpath(os.path.join(old_full, e[0]["source"])))
            kind = kind or pv
            if pv != kind:
                raise Stop(EXIT_REFUSED, "goi %s ban '%s', khac ban '%s' cua marketplace" % (p, pv, kind))
            (on2 if p in old_on else off2).append(plan.rename_plugins[p])
        if kind not in OLD2:
            raise Stop(EXIT_REFUSED, "marketplace '%s' ban '%s'; chi nang thang tu %s, %s. Ban 1, 2.0.x, 3.0.0: len "
                                     "3.0.1 truoc" % (OLD_MARKET, kind, ", ".join(OLD2), ", ".join(sorted(PREV3))))
        plan.kind = kind
        plan.old2 = {"dir": old_full, "on": on2, "off": off2, "keys": old_on + old_off}
        return
    if old_on or old_off or qk_on or qk_off:
        k = (old_on + old_off + qk_on + qk_off)[0]
        raise Stop(EXIT_REFUSED, "settings.json co khoa goi (%s) nhung khong co marketplace tro thu muc: cai bang claude "
                                 "plugin -> chay install-cli.ps1, roi '%s config'" % (k, TOOL))
    trace = old_traces(t)
    if trace:
        raise Stop(EXIT_REFUSED, "co ban cu hon hoac cai do: %s. Ban 1, 2.0.x, 3.0.0: len 3.0.1 truoc" % trace)
    plan.kind = "folder" if plan.records else "fresh"


def choose(plan):
    """Way, packages to install, keys to set."""
    a = plan.args
    folder_only = plan.kind == "folder"
    plan.way = a.way or ("folder" if (a.env == "cloud" or folder_only) else "plugin")
    if a.env == "cloud" and plan.way == "plugin":
        raise Stop(EXIT_REFUSED, "--env cloud dung --way folder (skill cua plugin trong phien cloud chua kiem: A-11)")
    if a.from_ != "auto":
        want = a.from_
        if want != plan.kind and not (want == "fresh" and plan.kind == "folder" and not plan.records):
            raise Stop(EXIT_REFUSED, "--from %s nhung du an dang o '%s'" % (want, plan.kind))
    enable = []
    for chunk in a.enable or []:
        enable += [x.strip() for x in chunk.split(",") if x.strip()]
    valid = list(plan.mp_names) + list(L4_SKILLS)
    for e in enable:
        if e not in valid:
            raise Stop(EXIT_REFUSED, "--enable '%s' khong phai goi hay skill cua nguon (%s)" % (e, ", ".join(valid)))
    plan.enable = enable
    new_names = [n for n in plan.mp_names]
    if plan.kind in ("fresh", "folder"):
        install = list(new_names)
        enabled = [n for n in install if n not in plan.optional or n in enable]
    elif plan.old2 is not None:
        renamed = set(plan.rename_plugins.values())
        install = [n for n in new_names if n not in renamed or n in plan.old2["on"] or n in plan.old2["off"]
                   or n in enable]                                                     # K-2: --enable q-flow
        enabled = [n for n in install if n in plan.old2["on"] or n in enable
                   or (n not in renamed and n not in plan.optional)]
    else:
        known = prev_names(plan.prev["sums"])
        install = [n for n in new_names if n in plan.prev["plugins"] or n not in known or n in enable]
        enabled = [n for n in install if n in plan.prev["enabled"] or n in enable
                   or (n not in plan.prev["plugins"] and n not in plan.optional)]
    # folder way: the packages with a folder installer go through it; their plugin keys are off
    folder_pk = []
    if plan.way == "folder":
        have = [r["plugin"] for r in plan.records if r["plugin"] in FOLDER_INSTALLERS]
        folder_pk = have if plan.records else [p for p in FOLDER_INSTALLERS if p in new_names]
        enabled = [n for n in enabled if n not in folder_pk]
    plan.folder_steps = folder_pk
    plan.install = install
    plan.enabled = enabled
    plan.plug_off = [n for n in install if n not in enabled]
    plan.skill_off = []
    for s in L4_SKILLS:
        p, k = s.split(":", 1)
        if s in enable or p not in enabled or not os.path.isdir(os.path.join(plan.source, "plugins", p, "skills", k)):
            continue
        if plan.prev and os.path.isdir(os.path.join(plan.prev["dir"], "%s-v%s" % (p, plan.prev["version"]), "skills", k)):
            continue
        plan.skill_off.append(s)
    # both ways at once (doctor D6): folder skills / hooks next to the q-core plugin
    busy = [r for r in plan.records if r["skills"] or r["hooks"]]
    plan.dup = [r["plugin"] for r in busy] if (busy and CORE in enabled) else []
    if plan.dup and plan.way == "folder":
        plan.dup = [p for p in plan.dup if p not in folder_pk]


def plan_market(plan):
    """Plugin part: new version folder, settings keys, renames."""
    t, v = plan.target, plan.version
    plan.uses_market = bool(plan.enabled) or plan.kind not in ("fresh", "folder") or plan.way == "plugin"
    if plan.way == "folder" and plan.args.env == "cloud":
        # cloud: the repo of Q Kit sits inside the project; the marketplace path is relative (no machine path)
        if not is_under(plan.source, t):
            raise Stop(EXIT_REFUSED, "--env cloud: repo Q Kit (%s) phai nam trong du an" % plan.source)
        plan.market_value = "./" + os.path.relpath(plan.source, t).replace(os.sep, "/")
        plan.new_dir = None
        plan.market_from_source = True
    else:
        plan.market_from_source = False
        if plan.shared_parent:
            shared = rel_join(plan.shared_parent, MARKET_REL + "/v" + v)
            if os.path.isfile(os.path.join(shared, STATE_NAME)):
                plan.new_dir = None
                plan.market_value = shared
                plan.note("du an cha da co ban %s: dung chung %s" % (v, shared))
            else:
                plan.new_dir = rel_join(t, MARKET_REL + "/v" + v)
                plan.market_value = plan.new_dir
                plan.note("du an cha chua co ban %s: chep rieng vao %s/v%s" % (v, MARKET_REL, v))
        else:
            plan.new_dir = rel_join(t, MARKET_REL + "/v" + v)
            plan.market_value = plan.new_dir
        if plan.new_dir and os.path.exists(plan.new_dir):
            raise Stop(EXIT_REFUSED, "%s da co nhung settings chua tro toi (lan cai truoc dung giua chung? chay rollback)"
                       % plan.new_dir)
    if not os.path.isdir(rel_join(t, ".claude")):
        plan.created_dirs.append(".claude")
    if plan.new_dir:
        plan.touched.append(MARKET_REL + "/v" + v)
        if not os.path.isdir(rel_join(t, MARKET_REL)):
            plan.created_dirs.append(MARKET_REL)
        for p in plan.install:
            plan.change("chep %s-v%s vao %s/v%s" % (p, v, MARKET_REL, v))
    plan.touched.append(SETTINGS)
    if plan.prev and plan.prev["alias"]:
        plan.touched.append(os.path.relpath(plan.prev["alias"], t).replace(os.sep, "/"))
        plan.change("chuyen %s vao sao luu (bi danh 2.x het han)" % os.path.basename(plan.prev["alias"]))
    plan.renames = []
    if plan.kind not in ("fresh", "folder", "current"):
        for old, new in RENAMES:
            if os.path.isfile(rel_join(t, old)):
                if os.path.exists(rel_join(t, new)):
                    plan.warn("co ca %s va %s: giu file moi, file cu khong con duoc doc" % (old, new))
                else:
                    plan.renames.append((old, new))
                    plan.touched += [old, new]
                    plan.change("doi ten file trang thai %s -> %s" % (old, new))
    # settings.json
    s = json.loads(json.dumps(plan.settings or {}))
    for k in ("extraKnownMarketplaces", "enabledPlugins"):
        if not isinstance(s.get(k), dict):
            s[k] = {}
    if plan.kind not in ("fresh", "folder"):
        if OLD_MARKET in s["extraKnownMarketplaces"]:
            del s["extraKnownMarketplaces"][OLD_MARKET]
            plan.change("bo marketplace '%s'" % OLD_MARKET)
        for k in list(s["enabledPlugins"].keys()):
            if k.endswith("@" + OLD_MARKET):
                del s["enabledPlugins"][k]
                plan.change("bo khoa %s" % k)
    if plan.enabled or plan.uses_market:
        cur = market_path(plan.settings, MARKET)
        if cur != plan.market_value:
            s["extraKnownMarketplaces"][MARKET] = {"source": {"source": "directory", "path": plan.market_value}}
            plan.change("marketplace '%s' -> %s" % (MARKET, plan.market_value))
    for p in plan.enabled:
        key = "%s@%s" % (p, MARKET)
        if s["enabledPlugins"].get(key) is not True:
            s["enabledPlugins"][key] = True
            plan.change("bat %s" % key)
    off_keep = list((plan.old2 or {}).get("off") or [])
    for p in plan.install:
        key = "%s@%s" % (p, MARKET)
        if p in plan.enabled:
            continue
        if p in off_keep or p in plan.folder_steps and key in s["enabledPlugins"]:
            if s["enabledPlugins"].get(key) is not False:
                s["enabledPlugins"][key] = False
                plan.change("tat %s" % key)
    plan.settings_new = s


def plan_dup(plan):
    """--way plugin with folder skills / hooks: recorded hooks out of settings.json, skill folders into the backup."""
    if not plan.dup:
        return
    plan.warn("hai cach cai cung luc (%s chep thu muc + plugin q-core): moi cau nhac ra 2 lan (doctor D6)"
              % ", ".join(plan.dup))
    if not plan.args.way:
        return
    if plan.args.way == "plugin":
        for r in plan.records:
            if r["plugin"] not in plan.dup:
                continue
            new, removed = core.drop_recorded_entries(plan.settings_new, r["record"])
            plan.settings_new = new
            for key in removed:
                plan.change("bo hook chep thu muc %s (%s)" % (key, r["state"]))
            for sk in r["skills"]:
                if os.path.isdir(rel_join(plan.target, sk)):
                    plan.moves.append(sk)
                    plan.touched.append(sk)
                    plan.change("chuyen skill chep thu muc %s vao sao luu" % sk)


def env_args(plan):
    """--env for q-flow setup/install.py: only when the user gave it (environment.kind, design 1.7)."""
    given = getattr(plan.args, "env_given", None)
    return ["--env", given] if given else []


def plan_config(plan):
    path = rel_join(plan.target, CONFIG)
    if not os.path.isfile(path):
        if env_args(plan) and "q-flow" not in plan.folder_steps:
            plan.warn("chua co %s: environment.kind ghi khi cai q-flow (setup/install.py --env %s)"
                      % (CONFIG, plan.args.env_given))
        return
    inst = os.path.join(plan.source, "plugins", "q-flow", "setup", "install.py")
    code, out = run(python_cmd() + [inst, "--target", plan.target, "--migrate-only", "--json"] + env_args(plan))
    try:
        info = json.loads(last_line(out))
    except ValueError:
        info = None
    if code == 2 or info is None:
        plan.warn("q-flow chua co --migrate-only: bo qua buoc chuyen cau hinh (%s)" % last_line(out)[:80])
        return
    if code != 0:
        raise Stop(EXIT_REFUSED, "cau hinh %s: %s" % (CONFIG, info.get("reason", last_line(out))))
    plan.config = info
    if info.get("env_question"):
        plan.warn(info["env_question"])
    plan.dropped_keys = len(info.get("dropped") or [])
    for old, new, value in info.get("moved") or []:
        plan.note("  cau hinh: chuyen %s -> %s = %s" % (old, new, value))
    for old, value in info.get("dropped") or []:
        plan.note("  cau hinh: bo %s = %s" % (old, value))
    for key in info.get("unknown") or []:
        plan.note("  WARN unknown key %s (giu)" % key)
    if info.get("changed"):
        plan.touched.append(CONFIG)
        plan.change("cau hinh %s: lop do %s -> %s" % (CONFIG, info.get("from_schema"), info.get("to_schema")))


def plan_folder(plan):
    plan.created_states = [st for st, p in FOLDER_STATES if p in plan.folder_steps
                           and not os.path.exists(rel_join(plan.target, st))]
    for p in plan.folder_steps:
        inst = os.path.join(plan.source, "plugins", p, "setup", "install.py")
        extra = [] if any(r["plugin"] == p for r in plan.records) else FOLDER_ARGS.get(p, [])
        extra = extra + (env_args(plan) if p == "q-flow" else [])
        code, out = run(python_cmd() + [inst, "--target", plan.target] + extra)
        if code != 0:
            raise Stop(EXIT_REFUSED, "%s/setup/install.py chay thu khong dat (exit %d): %s" % (p, code, last_line(out)[:120]))
        plan.change("cai chep thu muc %s: %s" % (p, last_line(out)[:100]))
        plan.log.extend("    " + x for x in out.splitlines()[-15:])


def plan_refresh(plan):
    """L-2 (P5-2a): plugin way over a folder record of q-kb / q-flow (.qkb/, .workflow/ made by their install.py): the
    install.py of the new version runs again, so the copied scripts (.qkb/engine/, .workflow/scripts/) and the model
    table (.workflow/models.json) come from the new version; no step by hand. The recorded options are kept: q-kb
    without folder skills gets --init-data (plugin kind), q-flow keeps its own recorded --folder. A record whose
    skills / hooks this run removes (both ways at once, --way plugin) is not run again."""
    if plan.way != "plugin":
        return
    for r in plan.records:
        p = r["plugin"]
        if p not in REFRESH_INSTALLERS:
            continue
        if p in plan.dup:
            plan.warn("%s: ban chep thu muc trong %s/ khong chay lai (hai cach cai cung luc); sau khi cai chay "
                      "plugins/%s/setup/install.py --target <du an> --apply" % (p, r["state"], p))
            continue
        extra = ["--init-data"] if (p == "q-kb" and not r["skills"]) else []
        extra = extra + (env_args(plan) if p == "q-flow" else [])
        inst = os.path.join(plan.source, "plugins", p, "setup", "install.py")
        code, out = run(python_cmd() + [inst, "--target", plan.target] + extra)
        if code != 0:
            raise Stop(EXIT_REFUSED, "%s/setup/install.py chay thu khong dat (exit %d): %s" % (p, code, last_line(out)[:120]))
        plan.refresh_steps.append(p)
        plan.refresh_args[p] = extra
        plan.refresh_dirs = plan.refresh_dirs or bool(r["skills"] or r["hooks"])
        plan.change("lam moi ban chep thu muc %s (%s/, ban %s -> %s): %s" % (p, r["state"], r["version"] or "?",
                                                                            plan.version, last_line(out)[:100]))
        plan.log.extend("    " + x for x in out.splitlines()[-15:])


def plan_gitignore(plan):
    t = plan.target
    if not os.path.isdir(os.path.join(t, ".git")):
        return
    gi = os.path.join(t, ".gitignore")
    lines = []
    if os.path.isfile(gi):
        with open(gi, encoding="utf-8", errors="replace") as handle:
            lines = [x.strip() for x in handle]
    if not any(x in (BACKUP_REL, BACKUP_REL + "/", "/" + BACKUP_REL + "/", "/" + BACKUP_REL) for x in lines):
        plan.gitignore_add = True
        plan.touched.append(".gitignore")
        plan.change("them dong %s/ vao .gitignore" % BACKUP_REL)


def untouched_paths(plan):
    """Paths that must stay as they are: every child of .claude, .claude/qkit, .claude/ai-skills (and .claude/skills
    when skill folders move) except the touched ones, plus CLAUDE.md and AGENTS.md. Folder installs change .claude/skills,
    CLAUDE.md and their state folders through their own installer: those are left out then."""
    t = plan.target
    skip = set(plan.touched) | {MARKET_REL, PREV_REL, PREV_REL + "/state", BACKUP_REL}
    tops = [".claude", PREV_REL, MARKET_REL]
    if plan.moves:
        skip.add(".claude/skills")
        tops.append(".claude/skills")
    if plan.folder_steps or plan.refresh_dirs:
        skip |= {".claude/skills", ".claude/hooks", ".claude/settings.local.json"}
    out = []
    for top in tops:
        d = rel_join(t, top)
        if not os.path.isdir(d):
            continue
        for name in sorted(os.listdir(d)):
            rel = top + "/" + name
            if rel not in skip and not any(rel.startswith(m + "/") for m in plan.moves):
                out.append(rel)
    if not plan.folder_steps and "q-flow" not in plan.refresh_steps:      # q-flow install.py keeps its CLAUDE.md block
        out += [f for f in ("CLAUDE.md", "AGENTS.md") if os.path.exists(rel_join(t, f))]
    return out


def source_digest(plan):
    rels = ["plugins/%s" % p for p in plan.install] + [".claude-plugin/marketplace.json"]
    return manifest(plan.source, rels)[0]


def build_plan(args):
    plan = Plan(args)
    if not os.path.isdir(plan.target):
        raise Stop(EXIT_REFUSED, "khong thay thu muc %s" % plan.target)
    read_source(plan)
    detect(plan)
    if plan.kind == "current":
        return plan
    choose(plan)
    plan_market(plan)
    plan_dup(plan)
    plan_config(plan)
    plan_folder(plan)
    plan_refresh(plan)
    plan_gitignore(plan)
    for rel in plan.touched + [".claude", MARKET_REL]:
        p = rel_join(plan.target, rel)
        if os.path.islink(p):
            raise Stop(EXIT_REFUSED, "%s la link; khong xu ly" % rel)
    plan.untouched = untouched_paths(plan)
    plan.keep_digest = manifest(plan.target, plan.untouched)[0]
    plan.before_digest, plan.before_text = manifest(plan.target, plan.touched)
    plan.src_digest = source_digest(plan)
    opts = {"kind": plan.kind, "way": plan.way, "env": args.env, "enable": plan.enable, "router": args.router,
            "install": plan.install, "enabled": plan.enabled, "touched": sorted(plan.touched),
            "refresh": [[p, plan.refresh_args[p]] for p in plan.refresh_steps]}
    plan.digest = sha_bytes(json.dumps([plan.before_digest, plan.keep_digest, plan.src_digest,
                                        sha_bytes(plan.settings_raw), opts], sort_keys=True).encode("utf-8"))
    describe(plan)
    return plan


def describe(plan):
    a = plan.args
    p = plan
    lines = ["%s %s - %s" % (TOOL, "APPLY" if a.cmd == "apply" else "PLAN", datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")),
             "du an: %s" % p.target, "nguon: %s (ban %s, digest %s)" % (p.source, p.version, p.src_digest[:12]),
             "ban cu: %s; cach cai: %s; moi truong: %s" % (p.kind, p.way, a.env)]
    if p.shared_parent:
        lines.append("du an cha da nhan (K-3): %s" % p.shared_parent)
    if p.prev:
        lines.append("ban %s tai %s: goi %s; dang bat %s; router %s" % (
            p.prev["version"], p.prev["dir"], ", ".join(p.prev["plugins"]), ", ".join(p.prev["enabled"]) or "-",
            "python (co q.exe.off, giu)" if p.prev["router_off"] else "go / tu chon"))
        for c in p.prev["changed"]:
            p.warn("file da sua trong v%s (khong mang sang %s): %s" % (p.prev["version"], p.version, c))
    if p.old2:
        lines.append("ban 2.x %s: bat %s; tat (giu tat) %s" % (p.old2["dir"], ", ".join(p.old2["on"]) or "-",
                                                             ", ".join(p.old2["off"]) or "-"))
        for r in p.rename_skills:
            if p.rename_plugins.get(r["old"].split(":", 1)[0]) in p.install:
                lines.append("  ten skill: /%s -> /%s" % (r["old"], r["new"]))
    lines.append("se chep: %s" % (", ".join("%s-v%s" % (x, p.version) for x in p.install) if p.new_dir else "-"))
    lines.append("bat (@%s): %s" % (MARKET, ", ".join(p.enabled) or "-"))
    lines.append("tat: goi %s; skill khong chep %s" % (", ".join(p.plug_off) or "-", ", ".join(p.skill_off) or "-"))
    if p.folder_steps:
        lines.append("cai chep thu muc (setup/install.py): %s" % ", ".join(p.folder_steps))
    if p.refresh_steps:
        lines.append("lam moi ban chep thu muc (setup/install.py %s): %s" % (
            "; ".join("%s %s" % (x, " ".join(p.refresh_args[x]) or "-") for x in p.refresh_steps),
            ", ".join(p.refresh_steps)))
    if p.dup and not a.way:
        lines.append("HAI CACH CAI TRUNG NHAU: chon --way plugin (bo hook va skill chep thu muc) hoac --way folder "
                     "(tat khoa plugin trung). Goi y: %s" % ("folder" if a.env == "cloud" else "plugin"))
    lines.append("giu nguyen: %d duong dan (van tay %s)" % (len(p.untouched), p.keep_digest[:12]))
    lines.append("digest plan: %s" % p.digest)
    p.log = lines + p.log


# ---------------------------------------------------------------- apply

def new_stamp(target):
    base = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    stamp, i = base, 0
    while os.path.exists(rel_join(target, BACKUP_REL + "/" + stamp)):
        i += 1
        stamp = "%s-%d" % (base, i)
    return stamp


def folder_stamps(plan, p):
    inst = os.path.join(plan.source, "plugins", p, "setup", "install.py")
    code, out = run(python_cmd() + [inst, "--target", plan.target, "--list-backups"])
    return set(x.strip() for x in out.splitlines() if re.match(r"^\d{8}-\d{6}", x.strip()))


def apply_plan(plan, backup, state):
    t, v = plan.target, plan.version
    st_path = os.path.join(backup, "state.json")

    def step(name):
        state["step"] = name
        write_text(st_path, dump_json(state))

    # 1. backup of every touched path, checked
    for rel in plan.touched:
        full = rel_join(t, rel)
        if os.path.exists(full):
            copy_any(full, rel_join(backup, "before/" + rel))
            state["existed"].append(rel)
    write_text(os.path.join(backup, "manifest-before.txt"), plan.before_text)
    if manifest(os.path.join(backup, "before"), plan.touched)[0] != manifest(t, plan.touched)[0]:
        raise Stop(EXIT_CHANGED, "ban sao before/ khac ban goc")
    if manifest(t, plan.touched)[0] != plan.before_digest:
        raise Stop(EXIT_CHANGED, "dia da doi tu luc lap plan (duong dan se doi)")
    step("snapshot")
    for d in plan.created_dirs:
        if not os.path.isdir(rel_join(t, d)):
            state["created_dirs"].append(d)
    # 2. packages into the new version folder
    if plan.new_dir:
        os.makedirs(plan.new_dir)
        for p in plan.install:
            ex = ["skills/" + s.split(":", 1)[1] for s in plan.skill_off if s.split(":", 1)[0] == p]
            n = copy_tree(os.path.join(plan.source, "plugins", p), os.path.join(plan.new_dir, "%s-v%s" % (p, v)), ex)
            plan.note("  chep %s-v%s: %d file" % (p, v, n))
        step("plugins")
        # router
        core_dir = os.path.join(plan.new_dir, "%s-v%s" % (CORE, v))
        exe = os.path.join(core_dir, *GO_EXE.split("/"))
        exe_sha = core.sha256_file(exe) if os.path.isfile(exe) else ""
        a = plan.args
        if a.router == "python":
            sel = {"ok": False, "reason": "forced-python", "line": "", "ms": 0}
        elif a.router == "auto" and plan.prev and plan.prev["router_off"]:
            sel = {"ok": False, "reason": "kept-off", "line": "q.exe.off cua %s" % plan.prev["version"], "ms": 0}
        else:
            sel = selftest(exe, a.selftest_timeout_ms)
            if a.router == "go" and not sel["ok"]:
                raise Stop(EXIT_REFUSED, "--router go nhung selftest khong dat (%s %s)" % (sel["reason"], sel["line"]))
        choice = "go" if sel["ok"] else "python"
        if choice == "python" and exe_sha:
            write_text(exe + ".off", "%s: router python (%s); xoa file nay de bat lai router Go\n" % (TOOL, sel["reason"]))
        if not router_ok(os.path.join(core_dir, "hooks", "hooks.json")):
            raise Stop(EXIT_CHANGED, "hooks.json q-core da chep thieu lenh router Python")
        state["router"] = dict(sel, choice=choice, exe_sha=exe_sha)
        plan.note("  router: %s (selftest %s %s)" % (choice, sel["reason"], sel["line"]))
        mp = {"name": MARKET, "owner": {"name": "qkit-owner", "url": "https://github.com/qkit-owner"},
              "metadata": {"description": "Q Kit %s. Sinh boi %s tu plugin.json cua tung goi; goi tat mac dinh co "
                                          "trong danh sach nhung khong co khoa enabledPlugins." % (v, TOOL), "version": v},
              "plugins": []}
        for p in plan.install:
            pj = read_json(os.path.join(plan.new_dir, "%s-v%s" % (p, v), ".claude-plugin", "plugin.json"))
            mp["plugins"].append({"name": p, "source": "./%s-v%s" % (p, v), "description": pj.get("description", ""),
                                  "version": v})
        write_text(os.path.join(plan.new_dir, ".claude-plugin", "marketplace.json"), dump_json(mp))
        small = {"schema": 1, "version": v, "from": plan.kind, "marketplace": MARKET, "tool": TOOL,
                 "at": datetime.datetime.now().strftime("%Y-%m-%dT%H:%M:%S"), "router": state["router"],
                 "plugins_enabled": plan.enabled, "plugins_off": plan.plug_off, "skills_off": plan.skill_off,
                 "prev_changed": (plan.prev or {}).get("changed", []),
                 "renamed": [{"old": o, "new": n} for o, n in plan.renames], "source_digest": plan.src_digest}
        write_text(os.path.join(plan.new_dir, STATE_NAME), dump_json(small))
        step("router")
    # 3. alias, renames, skill folders
    if plan.prev and plan.prev["alias"]:
        state["moved"].append(move_into(plan.prev["alias"], os.path.join(backup, "old", os.path.basename(plan.prev["alias"]))))
    for old, new in plan.renames:
        os.replace(rel_join(t, old), rel_join(t, new))
    for rel in plan.moves:
        state["moved"].append(move_into(rel_join(t, rel), rel_join(backup, "moved/" + rel)))
    step("state")
    # 4. settings.json: only extraKnownMarketplaces, enabledPlugins (and the recorded folder hooks of --way plugin)
    if plan.settings_new != (plan.settings or {}) or plan.settings is None:
        allowed = ("extraKnownMarketplaces", "enabledPlugins") + (("hooks",) if plan.moves or plan.dup else ())
        a0 = dict((k, x) for k, x in (plan.settings or {}).items() if k not in allowed)
        a1 = dict((k, x) for k, x in plan.settings_new.items() if k not in allowed)
        if core.canonical(a0) != core.canonical(a1):
            raise Stop(EXIT_CHANGED, "settings moi khac settings cu ngoai cac khoa duoc doi")
        path = rel_join(t, SETTINGS)
        tmp = path + ".qkit-new"
        write_text(tmp, dump_json(plan.settings_new))
        os.replace(tmp, path)
    step("settings")
    # 5. config to schema 3
    if plan.config and plan.config.get("changed"):
        inst = os.path.join(plan.source, "plugins", "q-flow", "setup", "install.py")
        code, out = run(python_cmd() + [inst, "--target", t, "--migrate-only", "--apply", "--json",
                                        "--backup-dir", os.path.join(backup, "config")] + env_args(plan))
        plan.note("  migrate-only: exit %d %s" % (code, last_line(out)[:200]))
        if code != 0:
            raise Stop(EXIT_CHANGED, "chuyen cau hinh khong dat (exit %d)" % code)
        step("config")
    # 6. .gitignore
    if plan.gitignore_add:
        gi = os.path.join(t, ".gitignore")
        text = ""
        if os.path.isfile(gi):
            with open(gi, "rb") as handle:
                text = handle.read().decode("utf-8", "replace")
        if text and not text.endswith("\n"):
            text += "\n"
        with open(gi, "wb") as handle:
            handle.write((text + BACKUP_REL + "/\n").encode("utf-8"))
        step("gitignore")
    # 7. folder installs and, plugin way, the refresh of recorded ones (L-2): their own backup in <state>/backup/;
    #    rollback calls their --rollback and moves what the run added to <state>/backup/ into this backup (L-1)
    runs = []
    for p in plan.folder_steps:
        extra = [] if any(r["plugin"] == p for r in plan.records) else FOLDER_ARGS.get(p, [])
        runs.append((p, extra + (env_args(plan) if p == "q-flow" else [])))
    runs += [(p, plan.refresh_args[p]) for p in plan.refresh_steps]
    for p, extra in runs:
        broot = rel_join(t, STATE_OF[p] + "/" + core.BACKUP)
        entry = {"plugin": p, "state": STATE_OF[p], "stamp": None, "backup_root": os.path.isdir(broot),
                 "backup_before": sorted(os.listdir(broot)) if os.path.isdir(broot) else []}
        state["folder"].append(entry)
        write_text(st_path, dump_json(state))
        before = folder_stamps(plan, p)
        inst = os.path.join(plan.source, "plugins", p, "setup", "install.py")
        code, out = run(python_cmd() + [inst, "--target", t, "--apply"] + extra)
        after = folder_stamps(plan, p)
        new = sorted(after - before)
        if new:
            entry["stamp"] = new[-1]
            write_text(st_path, dump_json(state))
        plan.note("  %s/setup/install.py --apply %s: exit %d %s" % (p, " ".join(extra), code, last_line(out)[:160]))
        if code != 0:
            raise Stop(EXIT_CHANGED, "%s/setup/install.py --apply khong dat (exit %d)" % (p, code))
    step("folder")
    # 8. checks
    after_digest, after_text = manifest(t, plan.touched)
    write_text(os.path.join(backup, "manifest-after.txt"), after_text)
    state["after_digest"] = after_digest
    if manifest(t, plan.untouched)[0] != plan.keep_digest:
        raise Stop(EXIT_CHANGED, "duong dan giu nguyen (.claude/..., CLAUDE.md) da doi trong luc cai")
    if plan.prev and manifest(os.path.dirname(plan.prev["dir"]), [os.path.basename(plan.prev["dir"])])[0] != plan.prev_keep:
        raise Stop(EXIT_CHANGED, "thu muc ban %s da doi trong luc cai" % plan.prev["version"])
    step("done")


# ---------------------------------------------------------------- rollback

def list_backups(target):
    root = rel_join(target, BACKUP_REL)
    out = []
    if os.path.isdir(root):
        for name in sorted(os.listdir(root)):
            st = os.path.join(root, name, "state.json")
            if os.path.isfile(st):
                try:
                    out.append((name, read_json(st)))
                except ValueError:
                    out.append((name, None))
    return out


def rollback_left(target, state):
    """What the run created outside the touched paths and is still there after rollback (L-1): new state folders,
    entries of <state>/backup/ that were not there before the folder install, a <state>/backup/ folder it created."""
    left = []
    created = state.get("created_states") or []
    for st in created:
        if os.path.exists(rel_join(target, st)):
            left.append(st)
    for f in state.get("folder") or []:
        st = f.get("state") or STATE_OF.get(f["plugin"], "")
        if not st or st in created or "backup_before" not in f:
            continue
        broot = rel_join(target, st + "/" + core.BACKUP)
        if not os.path.isdir(broot):
            continue
        if not f.get("backup_root", True):
            left.append(st + "/" + core.BACKUP)
            continue
        keep = set(f["backup_before"])
        left += ["%s/%s/%s" % (st, core.BACKUP, n) for n in sorted(os.listdir(broot)) if n not in keep]
    return left


def do_rollback(target, stamp, apply, log):
    backup = rel_join(target, BACKUP_REL + "/" + stamp)
    st_path = os.path.join(backup, "state.json")
    if not os.path.isfile(st_path):
        raise Stop(EXIT_REFUSED, "khong co sao luu %s" % stamp)
    state = read_json(st_path)
    if state.get("rolled_back"):
        raise Stop(EXIT_REFUSED, "sao luu %s da tra lai roi" % stamp)
    if not same_path(state.get("target", ""), target):
        raise Stop(EXIT_REFUSED, "sao luu %s la cua du an khac: %s" % (stamp, state.get("target")))
    touched = state["touched"]
    log.append("rollback %s (%s): %d duong dan, %d cai chep thu muc" % (stamp, state.get("kind"), len(touched),
                                                                     len(state.get("folder") or [])))
    for f in reversed(state.get("folder") or []):
        log.append("  %s/setup/install.py --rollback %s" % (f["plugin"], f["stamp"]))
    for rel in touched:
        log.append("  %s %s" % ("tra lai" if rel in state["existed"] else "chuyen vao sao luu", rel))
    if not apply:
        return state
    src = state.get("source") or REPO
    created = state.get("created_states") or []
    for f in reversed(state.get("folder") or []):
        if f.get("stamp"):
            inst = os.path.join(src, "plugins", f["plugin"], "setup", "install.py")
            code, out = run(python_cmd() + [inst, "--target", target, "--rollback", f["stamp"]])
            log.append("  %s --rollback: exit %d %s" % (f["plugin"], code, last_line(out)[:160]))
            if code != 0:
                raise Stop(EXIT_ROLLBACK, "%s/setup/install.py --rollback %s khong dat" % (f["plugin"], f["stamp"]))
        st = f.get("state") or STATE_OF.get(f["plugin"], "")
        if not st or st in created:                           # a new state folder goes into the backup as a whole
            continue
        broot = rel_join(target, st + "/" + core.BACKUP)
        if not os.path.isdir(broot):
            continue
        keep = set(f["backup_before"]) if "backup_before" in f else set(os.listdir(broot)) - {f.get("stamp")}
        for name in sorted(os.listdir(broot)):                # L-1: the installer's own backup of this run
            if name not in keep:
                move_into(os.path.join(broot, name), rel_join(backup, "rolled-back/%s/%s/%s" % (st, core.BACKUP, name)))
                log.append("  chuyen vao sao luu %s/%s/%s" % (st, core.BACKUP, name))
        if not f.get("backup_root", True) and not os.listdir(broot):
            os.rmdir(broot)
    for st in created:                                        # state folders of a new folder install: only backups left
        full = rel_join(target, st)
        if os.path.isdir(full):
            move_into(full, rel_join(backup, "rolled-back/" + st))
    for rel in sorted(touched, key=lambda r: -r.count("/")):
        cur = rel_join(target, rel)
        if os.path.exists(cur):
            move_into(cur, rel_join(backup, "rolled-back/" + rel))
        if rel in state["existed"]:
            copy_any(rel_join(backup, "before/" + rel), cur)
    for d in sorted(state.get("created_dirs") or [], key=lambda r: -r.count("/")):
        full = rel_join(target, d)
        if os.path.isdir(full) and not os.listdir(full):
            os.rmdir(full)
    got = manifest(target, touched)[0]
    left = rollback_left(target, state)
    state["rolled_back"] = datetime.datetime.now().strftime("%Y-%m-%dT%H:%M:%S")
    state["rollback_digest"] = got
    state["rollback_left"] = left
    write_text(st_path, dump_json(state))
    if got != state["before_digest"]:
        raise Stop(EXIT_ROLLBACK, "sau khi tra lai, SHA-256 khac ban truoc (%s != %s)" % (got[:12], state["before_digest"][:12]))
    if left:
        raise Stop(EXIT_ROLLBACK, "sau khi tra lai con du %d duong dan cua lan cai: %s" % (len(left), ", ".join(left[:5])))
    log.append("  khop SHA-256 ban truoc: %s" % got[:12])
    return state


# ---------------------------------------------------------------- commands

def log_file_for_plan(args=None):
    if args is not None and getattr(args, "log", None):
        return os.path.abspath(args.log)
    fd, path = tempfile.mkstemp(prefix="qkit_setup-plan-", suffix=".log")
    os.close(fd)
    return path


def write_log(path, lines):
    write_text(path, "\n".join(lines) + "\n")


def say(line):
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def cmd_plan_apply(args):
    plan = build_plan(args)
    if plan.kind == "current":
        say("%s: DA CAI %s (%s); khong lam gi. Doi lua chon: rollback roi cai lai." % (TOOL, plan.version, plan.current_dir))
        return EXIT_OK
    if plan.prev:
        plan.prev_keep = manifest(os.path.dirname(plan.prev["dir"]), [os.path.basename(plan.prev["dir"])])[0]
    summary = "%d thay doi - %d khoa bo" % (len(plan.changes), plan.dropped_keys)
    if args.cmd == "plan":
        path = log_file_for_plan(args)
        write_log(path, plan.log + ["", "thay doi (%d):" % len(plan.changes)] + ["  " + c for c in plan.changes])
        for w in plan.warnings:
            say("CANH BAO " + w)
        if plan.dup and not args.way:
            say("HAI CACH CAI TRUNG NHAU: apply se tu choi; chon --way plugin hoac --way folder (goi y %s)"
                % ("folder" if args.env == "cloud" else "plugin"))
        say("%s: PLAN OK - %s - digest %s - log %s" % (TOOL, summary, plan.digest[:12], path))
        return EXIT_OK
    # apply
    if plan.dup and not args.way:
        raise Stop(EXIT_REFUSED, "hai cach cai trung nhau (%s): chon --way plugin hoac --way folder" % ", ".join(plan.dup))
    if args.expect and not plan.digest.startswith(args.expect.lower()):
        raise Stop(EXIT_CHANGED, "dia hoac tham so da doi tu luc plan (digest %s, --expect %s)" % (plan.digest[:12], args.expect))
    stamp = new_stamp(plan.target)
    backup = rel_join(plan.target, BACKUP_REL + "/" + stamp)
    os.makedirs(backup)
    state = {"tool": TOOL, "version": plan.version, "kind": plan.kind, "way": plan.way, "env": args.env,
             "target": plan.target, "source": plan.source, "stamp": stamp,
             "at": datetime.datetime.now().strftime("%Y-%m-%dT%H:%M:%S"), "touched": plan.touched, "existed": [],
             "created_dirs": [], "created_states": list(plan.created_states), "moved": [], "folder": [],
             "before_digest": plan.before_digest, "keep_digest": plan.keep_digest, "source_digest": plan.src_digest, "plan_digest": plan.digest,
             "step": "start", "router": None}
    log_path = os.path.join(backup, "setup.log")
    try:
        apply_plan(plan, backup, state)
    except (Stop, OSError, subprocess.SubprocessError, ValueError) as exc:
        msg = exc.message if isinstance(exc, Stop) else "%s: %s" % (type(exc).__name__, exc)
        plan.note("LOI o buoc '%s': %s; tra lai" % (state.get("step"), msg))
        rb = []
        try:
            do_rollback(plan.target, stamp, True, rb)
            plan.log.extend(rb)
            write_log(log_path, plan.log)
            raise Stop(exc.code if isinstance(exc, Stop) else EXIT_CHANGED,
                       "loi giua chung (%s); da tra lai dung byte. log %s" % (msg, log_path))
        except Stop as stop2:
            if stop2.code == EXIT_ROLLBACK:
                plan.log.extend(rb)
                write_log(log_path, plan.log)
                raise Stop(EXIT_ROLLBACK, "loi giua chung (%s) va tra lai khong khop: %s. log %s" % (msg, stop2.message, log_path))
            raise
    write_log(log_path, plan.log + ["", "thay doi (%d):" % len(plan.changes)] + ["  " + c for c in plan.changes])
    for w in plan.warnings:
        say("CANH BAO " + w)
    router = (state.get("router") or {}).get("choice", "-")
    say("%s: APPLY OK - %s - router %s - sao luu %s - log %s" % (TOOL, summary, router, stamp, log_path))
    return EXIT_OK


def latest_open(target):
    for name, st in reversed(list_backups(target)):
        if st and not st.get("rolled_back") and st.get("step") == "done":
            return name
    return None


def cmd_rollback(args):
    target = os.path.abspath(args.target)
    stamp = args.backup or latest_open(target)
    if not stamp:
        raise Stop(EXIT_REFUSED, "khong co sao luu nao de tra lai trong %s" % rel_join(target, BACKUP_REL))
    log = []
    do_rollback(target, stamp, args.apply, log)
    path = rel_join(target, BACKUP_REL + "/" + stamp + "/rollback.log") if args.apply else log_file_for_plan(args)
    write_log(path, log)
    say("%s: ROLLBACK %s - %s - log %s" % (TOOL, "OK" if args.apply else "DRYRUN OK (them --apply)", stamp, path))
    return EXIT_OK


def cmd_backups(args):
    target = os.path.abspath(args.target)
    rows = list_backups(target)
    for name, st in rows:
        if not st:
            say("%s  (state.json hong)" % name)
            continue
        say("%s  %s -> %s  buoc %s%s" % (name, st.get("kind"), st.get("version"), st.get("step"),
                                         "  da tra lai " + st["rolled_back"] if st.get("rolled_back") else ""))
    say("%s: %d sao luu trong %s" % (TOOL, len(rows), rel_join(target, BACKUP_REL)))
    return EXIT_OK


def cmd_config(args):
    """Only the q-flow config (for an install made with 'claude plugin'): backup, --migrate-only, rollback-able."""
    args.way, args.enable = None, []
    plan = Plan(args)
    read_source(plan)
    plan.settings, plan.settings_raw = load_settings(plan.target)
    plan_config(plan)
    for w in plan.warnings:
        say("CANH BAO " + w)
    if not plan.config or not plan.config.get("changed"):
        say("%s: CONFIG OK - khong co gi de chuyen (%s)" % (TOOL, CONFIG))
        return EXIT_OK
    plan.before_digest, plan.before_text = manifest(plan.target, plan.touched)
    summary = "%d khoa bo - %d khoa chuyen" % (plan.dropped_keys, len(plan.config.get("moved") or []))
    if not args.apply:
        path = log_file_for_plan(args)
        write_log(path, plan.log)
        say("%s: CONFIG PLAN OK - %s - log %s" % (TOOL, summary, path))
        return EXIT_OK
    stamp = new_stamp(plan.target)
    backup = rel_join(plan.target, BACKUP_REL + "/" + stamp)
    os.makedirs(backup)
    state = {"tool": TOOL, "version": plan.version, "kind": "config", "target": plan.target, "source": plan.source,
             "stamp": stamp, "touched": plan.touched, "existed": [], "created_dirs": [], "moved": [], "folder": [],
             "before_digest": plan.before_digest, "step": "start"}
    copy_any(rel_join(plan.target, CONFIG), rel_join(backup, "before/" + CONFIG))
    state["existed"].append(CONFIG)
    write_text(os.path.join(backup, "manifest-before.txt"), plan.before_text)
    inst = os.path.join(plan.source, "plugins", "q-flow", "setup", "install.py")
    code, out = run(python_cmd() + [inst, "--target", plan.target, "--migrate-only", "--apply", "--json",
                                    "--backup-dir", os.path.join(backup, "config")] + env_args(plan))
    plan.note("migrate-only: exit %d %s" % (code, last_line(out)[:200]))
    state["step"] = "done" if code == 0 else "config-failed"
    write_text(os.path.join(backup, "state.json"), dump_json(state))
    write_log(os.path.join(backup, "setup.log"), plan.log)
    if code != 0:
        raise Stop(EXIT_REFUSED, "chuyen cau hinh khong dat (exit %d); file chua doi" % code)
    say("%s: CONFIG APPLY OK - %s - sao luu %s" % (TOOL, summary, stamp))
    return EXIT_OK


class Parser(argparse.ArgumentParser):
    def error(self, message):
        self.print_usage(sys.stderr)
        sys.stderr.write("%s: tham so sai: %s\n" % (TOOL, message))
        sys.exit(EXIT_ARGS)


def parse(argv):
    p = Parser(prog="qkit_setup.py", description="Cai / nang / tra lai Q Kit trong mot du an (chay thu truoc).")
    sub = p.add_subparsers(dest="cmd", parser_class=Parser)
    sub.required = True
    for name in ("plan", "apply"):
        s = sub.add_parser(name)
        s.add_argument("--target", required=True)
        s.add_argument("--source", help="repo Q Kit ban moi (mac dinh: repo chua script nay)")
        s.add_argument("--from", dest="from_", default="auto",
                       choices=("auto", "fresh") + OLD2 + tuple(sorted(PREV3)))
        s.add_argument("--way", choices=("plugin", "folder"))
        s.add_argument("--env", choices=("local", "cloud"), help="moi truong (environment.kind); thieu thi giu gia tri "
                       "trong cau hinh, chua co thi hoi mot lan va ghi local")
        s.add_argument("--enable", action="append", default=[], help="goi hoac skill tat mac dinh, cach nhau dau phay")
        s.add_argument("--router", choices=("auto", "go", "python"), default="auto")
        s.add_argument("--selftest-timeout-ms", dest="selftest_timeout_ms", type=int, default=10000)
        s.add_argument("--log", help="file log cua plan (mac dinh: file tam)")
        if name == "apply":
            s.add_argument("--expect", help="digest in boi plan (12 ky tu dau tro len): tu choi neu dia da doi")
    r = sub.add_parser("rollback")
    r.add_argument("--target", required=True)
    r.add_argument("--backup", help="moc sao luu (mac dinh: lan cai moi nhat chua tra lai)")
    r.add_argument("--apply", action="store_true")
    r.add_argument("--log", help="file log cua lan chay thu")
    b = sub.add_parser("backups")
    b.add_argument("--target", required=True)
    c = sub.add_parser("config")
    c.add_argument("--target", required=True)
    c.add_argument("--source")
    c.add_argument("--apply", action="store_true")
    c.add_argument("--env", choices=("local", "cloud"), help="moi truong (environment.kind)")
    c.add_argument("--log", help="file log cua lan chay thu")
    args = p.parse_args(argv)
    if args.cmd in ("plan", "apply", "config"):
        args.env_given = args.env            # None: no --env (the question is asked when the config has no kind)
        args.env = args.env or "local"       # the way and the plan still default to local, as in 3.1.0
    return args


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = parse(sys.argv[1:] if argv is None else argv)
    try:
        if args.cmd in ("plan", "apply"):
            return cmd_plan_apply(args)
        if args.cmd == "rollback":
            return cmd_rollback(args)
        if args.cmd == "backups":
            return cmd_backups(args)
        return cmd_config(args)
    except Stop as stop:
        say("DUNG: %s" % stop.message)
        say("%s: exit %d" % (TOOL, stop.code))
        return stop.code


if __name__ == "__main__":
    sys.exit(main())
