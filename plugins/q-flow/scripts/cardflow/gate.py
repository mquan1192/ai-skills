"""gate.py - secret scan + the card's tests on the zone files -> <cards>/<card>/receipts/gate.json.

Tests:
  test_*.py files in the zones     run as <this python> -I -B <file> from the project root, host "python";
                                   exit code 0 = PASS. A file without a __main__ block runs nothing and FAILs.
  *.Tests.ps1 files in the zones   (optional) run on PowerShell when it is installed: hosts ps7 (pwsh) / ps5 (Windows
                                   PowerShell) from config gate.hosts, default ps7; a needed host that is missing
                                   FAILs the gate (the file cannot prove anything).
  config gate.tests commands       [{name, run, cwd, timeout_s}]: each runs once through the platform shell (cmd.exe
                                   on Windows, /bin/sh elsewhere) in <root>/<cwd>; receipt entry {file "cmd:<name>",
                                   host "cmd"}; tests_sha256 = SHA-256 of the list the gate ran with.
No test at all -> FAIL. policy_sha256 = SHA-256 of the release rules of the config (see policy()).
"""
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile

from . import board, cards, core
from .core import CFG_REL, out, refuse, s

HOSTS = ("python", "ps5", "ps7")
PS_HOSTS = ("ps5", "ps7")
FILE_TIMEOUT_S = 900                 # one test file; a declared command has its own timeout_s


# ---------------------------------------------------------------- test files and hosts

def test_kind(path):
    """'python' for test_*.py, 'ps' for *.Tests.ps1 (by file name, any case), else ''."""
    leaf = path.replace("\\", "/").split("/")[-1].lower()
    if leaf.startswith("test_") and leaf.endswith(".py"):
        return "python"
    if leaf.endswith(".tests.ps1"):
        return "ps"
    return ""


def test_files(zone):
    return [e for e in zone if test_kind(e.path)]


def gate_hosts(p):
    """config gate.hosts (python, ps5, ps7), else python. Old values ps5 / ps7 still name the PowerShell hosts of
    *.Tests.ps1 files."""
    raw = core.prop(p.get("gate"), "hosts")
    values = raw if isinstance(raw, list) else ([] if raw is None else [raw])
    hosts = [s(h).lower() for h in values if s(h)]
    if not hosts:
        hosts = ["python"]
    bad = [h for h in hosts if h not in HOSTS]
    if bad:
        refuse("%s: gate.hosts may hold only %s (got %s)." % (CFG_REL, ", ".join(HOSTS), ", ".join(bad)))
    return hosts


def hosts_needed(p, entry):
    """Hosts a test file (a zone entry: path = live target path, full = zone file) must pass on. test_*.py: python.
    *.Tests.ps1: the PowerShell hosts of gate.hosts (default ps7), except ps7 only when its live target lies under
    config paths.scripts AND one of its first 20 lines is '#Requires -Version 7' (or higher)."""
    if test_kind(entry.path) == "python":
        return ["python"]
    need = sorted(set(h for h in gate_hosts(p) if h in PS_HOSTS)) or ["ps7"]
    pre = p.rel("scripts") + "/"
    if not entry.path.replace("\\", "/").lower().startswith(pre.lower()):
        return need
    try:
        with open(entry.full, encoding="utf-8-sig", errors="replace") as handle:
            for _ in range(20):
                line = handle.readline()
                if not line:
                    break
                m = re.match(r"^\s*#Requires\s+-Version\s+([0-9]+)", line, re.I)
                if m and int(m.group(1)) >= 7:
                    return ["ps7"]
    except OSError:
        pass
    return need


def default_run_hosts(p):
    """Hosts a gate run uses without --hosts: python, plus the PowerShell hosts of gate.hosts (default ps7)."""
    ps = [h for h in gate_hosts(p) if h in PS_HOSTS] or ["ps7"]
    return ["python"] + [h for h in PS_HOSTS if h in ps]


def resolve_host(name):
    """Program of a host, or None when it is not installed."""
    if name == "python":
        return sys.executable
    if name == "ps7":
        found = shutil.which("pwsh")
        if found:
            return found
        alt = os.path.join(os.environ.get("ProgramFiles", ""), "PowerShell", "7", "pwsh.exe")
        return alt if os.environ.get("ProgramFiles") and os.path.isfile(alt) else None
    if name == "ps5":
        alt = os.path.join(os.environ.get("SystemRoot", ""), "System32", "WindowsPowerShell", "v1.0", "powershell.exe")
        return alt if os.environ.get("SystemRoot") and os.path.isfile(alt) else None
    refuse("unknown host '%s' (%s)." % (name, ", ".join(HOSTS)))


def host_version(name, exe):
    if name == "python":
        return platform.python_version()
    res = run_process([exe, "-NoProfile", "-NonInteractive", "-Command", "$PSVersionTable.PSVersion.ToString()"],
                      os.getcwd(), 60)
    return res.tail[0] if res.result == "PASS" and res.tail else ""


# ---------------------------------------------------------------- declared tests (config gate.tests)

def gate_tests(p):
    """config gate.tests -> validated, normalised list [{name, run, cwd, timeout_s}]."""
    found, seen = [], set()
    raw = core.prop(p.get("gate"), "tests")
    for t in (raw if isinstance(raw, list) else ([] if raw is None else [raw])):
        if t is None:
            continue
        name, run = s(core.prop(t, "name")), s(core.prop(t, "run"))
        if not re.match(r"^[A-Za-z0-9][A-Za-z0-9_.\-]{0,39}$", name):
            refuse("%s: gate.tests name '%s' must be 1-40 letters, digits, _ . -" % (CFG_REL, name))
        if name.lower() in seen:
            refuse("%s: gate.tests holds the name '%s' twice." % (CFG_REL, name))
        seen.add(name.lower())
        if not run.strip():
            refuse("%s: gate.tests '%s' has no run command." % (CFG_REL, name))
        cwd = s(core.prop(t, "cwd")).replace("\\", "/").strip()
        while cwd.startswith("./"):
            cwd = cwd[2:]
        cwd = cwd.rstrip("/") or "."
        if cwd != "." and (cwd.startswith("/") or ":" in cwd or
                           any(x in ("..", ".", "") for x in cwd.split("/"))):
            refuse("%s: gate.tests '%s' cwd '%s' must be a plain relative path inside the project." % (CFG_REL, name,
                                                                                                         cwd))
        timeout = 600
        tv = core.prop(t, "timeout_s")
        if tv is not None and s(tv) != "":
            try:
                if isinstance(tv, bool):
                    raise ValueError("bool")
                d = float(s(tv))
            except ValueError:
                d = 0.0
            if not 1 <= d <= 86400:
                refuse("%s: gate.tests '%s' timeout_s must be 1..86400." % (CFG_REL, name))
            timeout = int(d)
        found.append({"name": name, "run": run, "cwd": cwd, "timeout_s": timeout})
    return found


def tests_hash(tests):
    """SHA-256 of the normalised gate.tests list: a receipt made with another list does not count at release."""
    return core.sha256_text(core.to_json(list(tests)))


def policy(p):
    """The config keys that decide the release rules. gate stores their SHA-256 in the receipt (policy_sha256);
    release refuses when the config differs from the one the gate ran with."""
    try:
        appr = p.approver()
    except core.CfError:
        appr = "invalid:" + s(core.prop(p.cfg, "approver"))
    hosts = core.prop(p.get("gate"), "hosts")
    # 2.0 compatibility of the hash: a missing gate.hosts was hashed as [""] (one empty value), an empty list as []
    return {
        # the hash keeps the 3.1.0 value team for mode multi: a gate receipt made before the upgrade stays valid
        "mode": "team" if p.mode() == "multi" else p.mode(), "approver": appr,
        "solo": core.plain(core.prop(p.cfg, "solo")), "zones": core.plain(core.prop(p.cfg, "zones")),
        "gate_hosts": [s(h) for h in (hosts if isinstance(hosts, list) else [hosts])],
        "protected_paths": p.cfg_list("protected_paths"), "release": core.plain(core.prop(p.cfg, "release")),
        "shared_paths": p.cfg_list("shared_paths"), "shared_paths_except": p.cfg_list("shared_paths_except"),
    }


def policy_hash(p):
    return core.sha256_text(core.to_json(policy(p)))


# ---------------------------------------------------------------- running a process

def _kill_tree(proc):
    try:
        if os.name == "nt":
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=30)
        else:
            os.killpg(proc.pid, 9)
    except Exception:
        pass
    try:
        proc.kill()
    except Exception:
        pass


def run_process(cmd, cwd, timeout, shell=False):
    """Runs one command with a timeout; output goes to a temporary file (a child that keeps the pipes open cannot
    block the gate). Returns Rec(exit, result PASS | FAIL | TIMEOUT, tail = last 8 non-empty lines)."""
    if not os.path.isdir(cwd):
        return core.Rec(exit=-1, result="FAIL", tail=["cwd not found in the project"])
    env = dict(os.environ)
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"
    code, result, text = -1, "FAIL", ""
    handle = tempfile.TemporaryFile()
    try:
        kw = {}
        if os.name != "nt":
            kw["start_new_session"] = True
        try:
            proc = subprocess.Popen(cmd, cwd=cwd, shell=shell, stdin=subprocess.DEVNULL, stdout=handle,
                                    stderr=subprocess.STDOUT, env=env, **kw)
        except (OSError, ValueError) as exc:
            return core.Rec(exit=-1, result="FAIL", tail=["could not start: %s" % exc])
        try:
            code = proc.wait(timeout=timeout)
            result = "PASS" if code == 0 else "FAIL"
        except subprocess.TimeoutExpired:
            _kill_tree(proc)
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
            result, code = "TIMEOUT", -1
        handle.seek(0)
        text = core.decode_text(handle.read())
        if result == "TIMEOUT":
            text += "\n(killed after %s s)" % timeout
    finally:
        handle.close()
    tail = [l for l in text.replace("\r\n", "\n").split("\n") if l.strip()][-8:]
    return core.Rec(exit=code, result=result, tail=tail)


def run_declared(p, t):
    cwd = p.root if t["cwd"] == "." else core.join(p.root, t["cwd"])
    if not os.path.isdir(cwd):
        return core.Rec(exit=-1, result="FAIL", tail=["cwd '%s' not found in the project" % t["cwd"]])
    return run_process(t["run"], cwd, t["timeout_s"], shell=True)


def run_test_file(p, host, exe, entry):
    if host == "python":
        if "__main__" not in core.read_text(entry.full):
            return core.Rec(exit=-1, result="FAIL", tail=[
                'no `if __name__ == "__main__":` block - the file runs no test when started; call unittest.main() '
                'there, or declare the test runner in gate.tests'])
        return run_process([exe, "-I", "-B", entry.full], p.root, FILE_TIMEOUT_S)
    return run_process([exe, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", entry.full],
                       p.root, FILE_TIMEOUT_S)


# ---------------------------------------------------------------- secret scan

def find_secrets(zone):
    hits, skipped = [], []
    for z in zone:
        data = core.read_bytes(z.full)
        if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
            text = core.decode_text(data)
        else:
            if b"\x00" in data[:8000]:
                skipped.append(z.zone_rel)
                continue
            text = data.decode("utf-8", "replace")
        for line, rule in core.find_secrets_in_text(text):
            hits.append({"file": z.zone_rel, "line": line, "rule": rule})
    return hits, skipped


# ---------------------------------------------------------------- the gate command

def gate(p, card_name, as_role, hosts=None):
    c = cards.get_card(p, card_name)
    if cards.is_closed(c.state):
        refuse("card '%s' is %s." % (card_name, c.state))
    by = p.assert_role(as_role) if as_role else ""
    run_hosts = [h.lower() for h in hosts] if hosts else default_run_hosts(p)
    for h in run_hosts:
        if h not in HOSTS:
            refuse("unknown host '%s' (%s)." % (h, ", ".join(HOSTS)))
    m = cards.get_manifest(p, c)
    reasons = []
    hits, skipped = find_secrets(m.zone)
    if hits:
        reasons.append("secret scan: %d finding(s)" % len(hits))
    files = test_files(m.zone)
    decl = gate_tests(p)
    if not files and not decl:
        reasons.append("no tests: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command in the config "
                       "(a card without tests cannot pass)")
    needed = [(f, hosts_needed(p, f)) for f in files]
    results, used = [], []
    for h in run_hosts:
        todo = [f for f, need in needed if h in need]
        if not todo:
            continue
        exe = resolve_host(h)
        if not exe:
            reasons.append("host %s not installed: %d test file(s) cannot run" % (h, len(todo)))
            results.append({"file": "-", "host": h, "version": "", "exit": -1, "result": "MISSING"})
            continue
        used.append(h)
        version = host_version(h, exe)
        for f in todo:
            r = run_test_file(p, h, exe, f)
            results.append({"file": f.zone_rel, "host": h, "version": version, "exit": int(r.exit),
                            "result": r.result})
            if r.result != "PASS":
                reasons.append("test %s: %s on %s (exit %d)" % (r.result, f.zone_rel, h, r.exit))
                out("  -- last lines of %s on %s:" % (f.zone_rel, h))
                for line in r.tail:
                    out("     " + line)
    if decl:
        shell = os.path.basename(os.environ.get("COMSPEC", "cmd.exe")) if os.name == "nt" else "/bin/sh"
        for t in decl:
            r = run_declared(p, t)
            results.append({"file": "cmd:" + t["name"], "host": "cmd", "version": shell, "exit": int(r.exit),
                            "result": r.result})
            if r.result != "PASS":
                reasons.append("test %s: cmd:%s (exit %d)" % (r.result, t["name"], r.exit))
                out("  -- last lines of cmd:%s:" % t["name"])
                for line in r.tail:
                    out("     " + line)
    m2 = cards.get_manifest(p, c)
    if m2.digest != m.digest:
        reasons.append("zone changed during the gate run%s" % (
            " (a test wrote into a zone: move its output, or name the folder in zones.ignore)"
            if p.zones_mode() == "in-place" else ""))
    # PASS only when every test file ran on every host it needs. Fewer -> PARTIAL.
    miss = ["%s on %s" % (f.zone_rel, h) for f, need in needed for h in need if h not in run_hosts]
    result = "FAIL" if reasons else ("PARTIAL" if miss else "PASS")
    if result == "PARTIAL":
        reasons.append("PARTIAL: not run: %s - PASS needs every host a test file needs (python for test_*.py; the "
                       "PowerShell hosts of gate.hosts for *.Tests.ps1)" % ", ".join(miss[:3]))
    rec = {"manifest_digest": m.digest, "tests": results, "tests_sha256": tests_hash(decl),
           "policy_sha256": policy_hash(p), "secrets": hits, "skipped": skipped, "result": result, "by": by,
           "at": core.now_text(core.now())}
    rd = os.path.join(c.dir, "receipts")
    core.ensure_dir(rd)
    core.write_text(os.path.join(rd, "gate.json"), core.to_json(rec) + "\n")
    passed = len([x for x in results if x["result"] == "PASS"])
    shown = used + (["cmd"] if decl else [])
    out("gate: %s %s manifest %s %s tests %d/%d PASS (%s) %s secrets %d %s receipt %s/%s/receipts/gate.json" % (
        result, core.DOT, core.short(m.digest), core.DOT, passed, len(results), ", ".join(shown) or "-", core.DOT,
        len(hits), core.DOT, p.rel("cards"), card_name))
    for hit in hits:
        out("  SECRET %s:%d (%s) - value not shown" % (hit["file"], hit["line"], hit["rule"]))
    for name in skipped:
        out("  skipped (binary, not scanned): %s" % name)
    for r in reasons:
        out("  - " + r)
    return 0 if result == "PASS" else 1


def read_gate(card):
    return board.read_gate(card)
