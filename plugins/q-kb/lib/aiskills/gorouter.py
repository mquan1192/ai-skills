"""gorouter.py - checks the Go router go/bin/q.exe of q-core before hooks/run-hook.sh lets it answer (3.0.1).

Experimental (red proof of the Go router: go/tests/red_proof_go.py, 24/24 mutants red). Python (lib/aiskills/auto.py) stays the fallback and gives the same lines.
hooks/run-hook.sh (Windows only) runs "q.exe hook ..." for "auto.py hook" when all of these hold:
  - QKIT_ROUTER is not "python" and go/bin/q.exe.off does not exist (the switches that keep Python);
  - go/bin/q.exe exists and go/bin/q.exe.ok is newer than it. verify() writes q.exe.ok only when the SHA-256 of
    q.exe is one of QEXE_SHA256 and "q.exe --selftest" passes; otherwise it writes q.exe.bad (one line: why).
    A q.exe.bad newer than q.exe keeps Python until q.exe changes, so the check runs once per q.exe.
  - q.exe exits 0. Any other exit: Python answers the same input and verify(failed=<exit>) writes q.exe.bad.
Commands (through auto.py, never print anything, always exit 0, a hook must not fail):
  auto.py go-verify [--failed <exit code>]
status() is the read-only view for doctor. Standard library only; no network.
"""
import hashlib
import os
import subprocess
import time

# SHA-256 of the q.exe builds this release knows, with the toolchain and source that give exactly these bytes
# (go/BUILD.md: -trimpath -ldflags "-s -w -buildid=" makes the build repeatable).
QEXE_SHA256 = {
    "4b9d22b81f2a59ed1e40dd981370eba671485d346b5c181807d13c1ae1ee50c3":
        "go1.27.5 windows/amd64, plugins/q-core/go of 3.1.0, 3608576 bytes",
}
EXE = "q.exe"
OK = "q.exe.ok"
BAD = "q.exe.bad"
OFF = "q.exe.off"
ENV = "QKIT_ROUTER"
SELFTEST_TIMEOUT = 5.0


def plugin_root():
    """The plugin folder of this copy: <plugin>/lib/aiskills/gorouter.py -> <plugin>."""
    return os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def bin_folder(root=None):
    return os.path.join(root or plugin_root(), "go", "bin")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def _write(path, text):
    tmp = "%s.%d.tmp" % (path, os.getpid())
    with open(tmp, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text + "\n")
    os.replace(tmp, path)


def _remove(path):
    try:
        os.remove(path)
    except OSError:
        pass


def _newer(a, b):
    """True when file a exists and is newer than file b (the test of run-hook.sh: [ a -nt b ])."""
    try:
        return os.stat(a).st_mtime_ns > os.stat(b).st_mtime_ns
    except OSError:
        return False


def selftest(exe, timeout=SELFTEST_TIMEOUT):
    """(ok, line) of "q.exe --selftest": exit 0 and a line "selftest: OK ..." within timeout seconds."""
    try:
        proc = subprocess.run([exe, "--selftest"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, timeout=timeout)
    except subprocess.TimeoutExpired:
        return False, "selftest timeout after %.0f s" % timeout
    except OSError as exc:
        return False, "selftest could not start (%s)" % type(exc).__name__
    line = (proc.stdout or b"").decode("utf-8", "replace").strip().splitlines()
    line = line[-1] if line else ""
    if proc.returncode == 0 and line.startswith("selftest: OK"):
        return True, line
    return False, "selftest exit %d: %s" % (proc.returncode, line[:120] or "no output")


def verify(root=None, failed=None, timeout=SELFTEST_TIMEOUT):
    """Write q.exe.ok or q.exe.bad next to q.exe; return (state, reason). state: ok, bad, missing, error."""
    folder = bin_folder(root)
    exe = os.path.join(folder, EXE)
    try:
        if not os.path.isfile(exe):
            return "missing", "no go/bin/q.exe"
        if failed is not None:
            reason = "q.exe hook exited %s; Python answered" % failed
        else:
            digest = sha256(exe)
            if digest not in QEXE_SHA256:
                reason = "SHA-256 %s... is not a known q.exe build" % digest[:12]
            else:
                ok, line = selftest(exe, timeout)
                if ok:
                    _write(os.path.join(folder, OK), "%s %s %s" % (digest, time.strftime("%Y-%m-%dT%H:%M:%S"), line))
                    _remove(os.path.join(folder, BAD))
                    return "ok", line
                reason = line
        _remove(os.path.join(folder, OK))
        _write(os.path.join(folder, BAD), reason)
        return "bad", reason
    except OSError as exc:
        return "error", "cannot write next to q.exe (%s); Python answers" % type(exc).__name__


def status(root=None, env=None):
    """(level, text) for doctor, read-only: which router answers the hooks and why. level: OK or WARN."""
    env = os.environ if env is None else env
    folder = bin_folder(root)
    exe = os.path.join(folder, EXE)
    if os.name != "nt":
        return "OK", "Go router: Windows only; Python answers"
    if not os.path.isfile(exe):
        return "OK", "Go router: no go/bin/q.exe; Python answers"
    if (env.get(ENV) or "").strip().lower() == "python":
        return "OK", "Go router: off (%s=python); Python answers" % ENV
    if os.path.exists(os.path.join(folder, OFF)):
        return "OK", "Go router: off (go/bin/%s); Python answers" % OFF
    try:
        digest = sha256(exe)
    except OSError as exc:
        return "WARN", "Go router: cannot read q.exe (%s); Python answers" % type(exc).__name__
    known = digest in QEXE_SHA256
    if _newer(os.path.join(folder, BAD), exe):
        try:
            with open(os.path.join(folder, BAD), encoding="utf-8") as handle:
                why = handle.read().strip()
        except OSError:
            why = "?"
        return "WARN", "Go router: not used (%s); Python answers. A new q.exe is checked again" % why
    if _newer(os.path.join(folder, OK), exe):
        if not known:
            return "WARN", ("Go router: q.exe changed after its check (SHA-256 %s... unknown); delete go/bin/%s"
                            % (digest[:12], OK))
        return "OK", "Go router answers first (experimental, %s); Python is the fallback" % QEXE_SHA256[digest]
    return "OK", ("Go router: q.exe %s, checked at the next hook (SHA-256 + selftest); Python answers until then"
                  % ("known" if known else "UNKNOWN SHA-256, will stay off"))
