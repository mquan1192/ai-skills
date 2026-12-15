"""red_proof_go.py - shows that tests/test_go_router.py really guards the Go router.

Run from the repository root:  python -I -B plugins/q-core/go/tests/red_proof_go.py
Needs QKIT_GO (full path of go.exe) or Q_EXE (a q.exe built from the real source) to start with.
First line: "real router: OK" (the whole test file passes on the real q.exe). Then every mutant is one deliberate break:
  - a Go mutant: one line of the Go source is changed in a copy, built, and the test file must FAIL on it;
  - a Python mutant: one rule of the Python router (the reference) is changed in a copy of lib/aiskills and the real q.exe
    is compared with it (Q_AUTO); the test file must FAIL, i.e. the comparison really looks at that rule.
A mutant the tests do not catch is printed as SURVIVED and the exit code is 1. All work is in system TEMP, deleted after.
Standard library only.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
GO_DIR = os.path.dirname(HERE)
PLUGIN = os.path.dirname(GO_DIR)
TEST = os.path.join(HERE, "test_go_router.py")

# (name, file, old text (must occur exactly once), new text)
GO_MUTANTS = [
    ("hyphen is not a word edge", "rules.go", "func wordEdge(r rune) bool { return isPyWord(r) || r == '-' }",
     "func wordEdge(r rune) bool { return isPyWord(r) }"),
    ("the event lock is skipped", "main.go", "if !claim(store.folder, sid, eventKey(data)) {", "if false {"),
    ("the largest item number wins", "decide.go", "found[i].n < best.n", "found[i].n > best.n"),
    ("no NFC", "norm.go", "func nfc(s string) string {\n\tif isASCII(s) {", "func nfc(s string) string {\n\tif true {"),
    ("casefold is plain lower-case", "norm.go", "if f, ok := t.fold[r]; ok {", "if f, ok := t.fold[r]; ok && false {"),
    ("on wins over off", "config.go", "if b, ok := get(found[s]).(bool); ok && !b {", "if b, ok := get(found[s]).(bool); ok && b {"),
    ("compact is not a session-line source", "decide.go",
     'if eff.sessionLine && (source == "startup" || source == "clear" || source == "compact") && len(offs) > 0 {',
     'if eff.sessionLine && (source == "startup" || source == "clear") && len(offs) > 0 {'),
    ("a sub-agent is answered", "decide.go", "func agentSession(data M) bool { return truthy(data[\"agent_type\"]) || truthy(data[\"agent_id\"]) }",
     "func agentSession(data M) bool { return false }"),
    ("output is not ASCII-escaped", "pyutil.go", "case r >= 0x20 && r <= 0x7e:", "case r >= 0x20 && r != 0x22 && r != 0x5c:"),
    ("every non-zero exit is fine", "decide.go", "hasCode && code != 0 {", "hasCode && code > 1 {"),
    ("the chain never goes idle", "chain.go", "closing := intOf(sim[\"idle\"], 0) >= chain().idleTurns", "closing := false"),
    ("a path ends before a dot", "match.go", "(isPyWord(text[end]) || text[end] == '.')", "(isPyWord(text[end]))"),
    ("old files count as fresh", "match.go", "freshSeconds = 300", "freshSeconds = 3000"),
    ("hidden folders are read", "match.go", 'if strings.HasPrefix(seg, ".") || seg == "node_modules" || seg == "__pycache__" {',
     'if seg == "node_modules" || seg == "__pycache__" {'),
    ("compact keeps the turn state", "main.go", 'if source == "clear" || source == "compact" {', 'if source == "clear" {'),
    ("English is not detected", "config.go", "case (r >= 'A' && r <= 'Z') || (r >= 'a' && r <= 'z'):\n\t\t\tlatin = true", "case false:\n\t\t\tlatin = true"),
    ("Japanese keywords are word-matched", "rules.go", "\tif k.cjk {\n\t\tfor i := 0; i+len(k.lit) <= len(text); i++ {", "\tif false {\n\t\tfor i := 0; i+len(k.lit) <= len(text); i++ {"),
    ("the router is silent", "main.go", "\treturn event, line\n}\n\n// selftest", "\t_ = line\n\treturn event, \"\"\n}\n\n// selftest"),
    ("the line is not recorded as said", "decide.go", 'ensureMap(e, "fired")[best.key] = turn', '_ = best.key'),
    ("selftest looks for another text", "main.go", 'strings.Contains(line, "status --json")', 'strings.Contains(line, "status --jsonX")'),
]

# (name, file in lib/aiskills, old, new): the Python reference is changed, q.exe stays as it is
PY_MUTANTS = [
    ("python: the line is cut at 100", "auto.py", "MAX_LINE = 200", "MAX_LINE = 100"),
    ("python: translate comes before digest", "auto.py",
     '    ("digest", "/q-write:digest"),\n    ("translate", "/q-write:translate"),',
     '    ("translate", "/q-write:translate"),\n    ("digest", "/q-write:digest"),'),
    ("python: one more test command word", "auto.rules.json", "(pytest|unittest|", "(pytest|unittest|zzzz|"),
    ("python: files stay fresh for 3000 seconds", "auto.py", "FRESH_SECONDS = 300", "FRESH_SECONDS = 3000"),
]


def build_env(base):
    return dict(os.environ, GOCACHE=os.path.join(base, "cache"), GOPATH=os.path.join(base, "path"), GOPROXY="off",
                GOTOOLCHAIN="local", CGO_ENABLED="0", GOFLAGS="-mod=readonly")


def build(go, src, out, base):
    proc = subprocess.run([go, "build", "-trimpath", "-o", out, "."], cwd=src, env=build_env(base), stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=600)
    if proc.returncode != 0:
        raise RuntimeError("go build failed: " + proc.stdout.decode("utf-8", "replace")[-600:])


def run_tests(exe, failfast, **env):
    cmd = [sys.executable, "-I", "-B", TEST, "--jobs", os.environ.get("Q_JOBS", "6")] + (["-f"] if failfast else [])
    proc = subprocess.run(cmd, env=dict(os.environ, Q_EXE=exe, **env), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=3600)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def replaced(path, old, new):
    with open(path, encoding="utf-8", newline="") as handle:
        text = handle.read()
    if text.count(old) != 1:
        raise RuntimeError("%s: the text to change occurs %d times: %r" % (path, text.count(old), old[:60]))
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(text.replace(old, new))


def killer(output):
    names = []
    for line in output.splitlines():
        if line.startswith(("FAIL:", "ERROR:")) and line.split()[1] not in names:
            names.append(line.split()[1])
    return ", ".join(names) or "?"


def main():
    base = tempfile.mkdtemp(prefix="qcore-redproof-")
    try:
        go = os.environ.get("QKIT_GO")
        exe = os.environ.get("Q_EXE")
        if not exe:
            if not go:
                print("red_proof_go: set QKIT_GO (full path of go.exe) or Q_EXE")
                return 2
            exe = os.path.join(base, "real", "q.exe")
            src = os.path.join(base, "real-src")
            shutil.copytree(GO_DIR, src, ignore=shutil.ignore_patterns("bin", "tests"))
            build(go, src, exe, base)
        code, out = run_tests(exe, False)
        if code != 0:
            print("real router: FAIL")
            print(out[-3000:])
            return 1
        print("real router: OK")
        survived = 0
        only = {int(x) for x in os.environ.get("Q_MUTANTS", "").split(",") if x.strip()}  # e.g. Q_MUTANTS=12,13: a re-run
        for number, (name, filename, old, new) in enumerate(GO_MUTANTS, 1):
            if only and number not in only:
                continue
            if not go:
                print("mutant %02d %s: not run (no QKIT_GO)" % (number, name))
                survived += 1
                continue
            src = os.path.join(base, "m%d" % number)
            shutil.copytree(GO_DIR, src, ignore=shutil.ignore_patterns("bin", "tests"))
            replaced(os.path.join(src, filename), old, new)
            mutant = os.path.join(base, "m%d.exe" % number)
            build(go, src, mutant, base)
            code, out = run_tests(mutant, True)
            if code == 0:
                survived += 1
            print("mutant %02d %s: %s" % (number, name, "SURVIVED" if code == 0 else "red (%s)" % killer(out)))
            shutil.rmtree(src, ignore_errors=True)
        for number, (name, filename, old, new) in enumerate(PY_MUTANTS, len(GO_MUTANTS) + 1):
            if only and number not in only:
                continue
            lib = os.path.join(base, "p%d" % number, "q-core", "lib", "aiskills")
            shutil.copytree(os.path.join(PLUGIN, "lib", "aiskills"), lib, ignore=shutil.ignore_patterns("__pycache__"))
            replaced(os.path.join(lib, filename), old, new)
            code, out = run_tests(exe, True, Q_AUTO=os.path.join(lib, "auto.py"))
            if code == 0:
                survived += 1
            print("mutant %02d %s: %s" % (number, name, "SURVIVED" if code == 0 else "red (%s)" % killer(out)))
        total = len(only) if only else len(GO_MUTANTS) + len(PY_MUTANTS)
        print("mutants: %d, red: %d, survived: %d" % (total, total - survived, survived))
        return 1 if survived else 0
    finally:
        shutil.rmtree(base, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
