"""measure_go.py - wall time of the Go router (q.exe) against the Python router for one event.

Usage: python -I -B plugins/q-core/go/tests/measure_go.py [--runs 20] [--exe PATH] [--json FILE]

Same method as the hook timing of the Python router: the home and the project are throw-away folders, the
q-write plugin registers at SessionStart (q.exe --register, not timed), every timed run has its own tool_use_id and prompt suffix so the
event lock is new each time, one process per event, median / min / max of --runs runs. The three ways are run
one after the other inside each round, so a noisy machine hits all three alike.
  py-sh      bash hooks/run-hook.sh auto.py hook --plugin q-core     (what hooks.json of 3.0.0 runs for the Python router)
  py-direct  python -I -S -B -X utf8 hooks/auto.py hook --plugin q-core   (the same without bash)
  go         q.exe hook --plugin q-core                              (what hooks.json would run for the Go router)
and "--selftest": q.exe --selftest against python lib/aiskills/auto.py selftest.
The state folder is the throw-away home of each way (AI_SKILLS_STATE_DIR is removed from the environment).
Verdict rule of the Lead: Go is worth enabling when its selftest passes and it is at least 50 ms faster per event than
the Python router (the py-sh line is the real one; py-direct is the lower bound for Python). Standard library only.
"""
import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
GO_DIR = os.path.dirname(HERE)
PLUGIN = os.path.dirname(GO_DIR)


def find_bash():
    """bash of Git for Windows (what Claude Code runs for "bash ..." hooks): MEASURE_BASH, else the first bash on PATH that is
    not the WSL launcher (System32 / WindowsApps), which fails."""
    if os.environ.get("MEASURE_BASH"):
        return os.environ["MEASURE_BASH"]
    for folder in os.environ.get("PATH", "").split(os.pathsep):
        low = folder.lower()
        candidate = os.path.join(folder, "bash.exe")
        if folder and "system32" not in low and "windowsapps" not in low and os.path.isfile(candidate):
            return candidate
    return shutil.which("bash")


BASH = find_bash()
PLUGINS = ("q-write",)  # the one plugin both timed events need; the router decides for it
EVENTS = [
    ("UserPromptSubmit", {"prompt": "please summarise the meeting notes"}),
    ("PostToolUse", {"tool_name": "Write", "tool_input": {"file_path": "notes.md"}}),
]


def commands(exe, plugin, register=False):
    tail = ["hook", "--plugin", plugin] + (["--register"] if register else [])
    return {
        "py-sh": [BASH, os.path.join(PLUGIN, "hooks", "run-hook.sh"), "auto.py"] + tail,
        "py-direct": [sys.executable, "-I", "-S", "-B", "-X", "utf8", os.path.join(PLUGIN, "hooks", "auto.py")] + tail,
        "go": [exe] + tail,
    }


def fire(argv, payload, env, cwd):
    start = time.perf_counter()
    proc = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=cwd)
    out, _err = proc.communicate(payload)
    return (time.perf_counter() - start) * 1000.0, proc.returncode, bool(out.strip())


def summary(times, codes, spoke):
    return {"median_ms": round(statistics.median(times), 1), "min_ms": round(min(times), 1), "max_ms": round(max(times), 1),
            "exit_codes": sorted(codes), "printed_a_line": sorted(spoke)}


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--runs", type=int, default=20)
    ap.add_argument("--exe", default=os.path.join(GO_DIR, "bin", "q.exe"))
    ap.add_argument("--json")
    args = ap.parse_args(argv)
    work = tempfile.mkdtemp(prefix="qk-measure-go-")
    result = {"runs": args.runs, "events": {}, "selftest": {}}
    try:
        for event, extra in EVENTS:
            times = dict((k, []) for k in ("py-sh", "py-direct", "go"))
            codes = dict((k, set()) for k in times)
            spoke = dict((k, set()) for k in times)
            for kind in times:
                home = os.path.join(work, "home-" + kind)
                project = os.path.join(work, "project-" + kind)
                os.makedirs(home, exist_ok=True)
                os.makedirs(os.path.join(project, ".claude"), exist_ok=True)
            for i in range(-2, args.runs):  # two untimed warm-up rounds
                order = ["py-sh", "py-direct", "go"]
                order = order[i % 3:] + order[:i % 3]
                for kind in order:
                    home, project = os.path.join(work, "home-" + kind), os.path.join(work, "project-" + kind)
                    env = dict(os.environ, CLAUDE_CONFIG_DIR=home, CLAUDE_PROJECT_DIR=project, CLAUDE_PLUGIN_ROOT=PLUGIN, PYTHONUTF8="1")
                    for name in ("AI_SKILLS_STATE_DIR", "AI_SKILLS_AUTO_TIMEOUT"):  # the real state folder must stay untouched
                        env.pop(name, None)
                    sid = "m-%s-%s-%d" % (kind, event, i)
                    base = {"session_id": sid, "cwd": project, "transcript_path": os.path.join(project, "t.jsonl")}
                    start = dict(base, hook_event_name="SessionStart", source="startup")
                    for plugin in PLUGINS:  # registered by q.exe for every way: both routers read the same state file
                        fire(commands(args.exe, plugin, True)["go"], json.dumps(start).encode("utf-8"), env, project)
                    payload = dict(base, hook_event_name=event, tool_use_id="m%d" % i, **extra)
                    if "prompt" in payload:
                        payload["prompt"] = "%s %d" % (payload["prompt"], i)
                    if event == "PostToolUse":
                        payload["tool_input"] = {"file_path": os.path.join(project, "notes.md")}
                    ms, rc, said = fire(commands(args.exe, "q-core")[kind], json.dumps(payload).encode("utf-8"), env, project)
                    if i >= 0:
                        times[kind].append(ms)
                        codes[kind].add(rc)
                        spoke[kind].add(said)
            result["events"][event] = dict((k, summary(times[k], codes[k], spoke[k])) for k in times)
        st = {"python": [], "go": []}
        scodes = {"python": set(), "go": set()}
        for i in range(-2, args.runs):
            for kind, argv_ in (("python", [sys.executable, "-I", "-S", "-B", "-X", "utf8", os.path.join(PLUGIN, "lib", "aiskills", "auto.py"), "selftest"]),
                                ("go", [args.exe, "--selftest"])):
                ms, rc, _said = fire(argv_, b"", dict(os.environ, PYTHONUTF8="1"), work)
                if i >= 0:
                    st[kind].append(ms)
                    scodes[kind].add(rc)
        result["selftest"] = dict((k, summary(st[k], scodes[k], [True])) for k in st)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    for event, rows in result["events"].items():
        gain = rows["py-sh"]["median_ms"] - rows["go"]["median_ms"]
        result["events"][event]["go_faster_than_py_sh_ms"] = round(gain, 1)
        result["events"][event]["go_faster_than_py_direct_ms"] = round(rows["py-direct"]["median_ms"] - rows["go"]["median_ms"], 1)
    if args.json:
        with open(args.json, "w", encoding="utf-8", newline="\n") as handle:
            json.dump(result, handle, indent=2)
    for event, rows in result["events"].items():
        print(event)
        for kind in ("py-sh", "py-direct", "go"):
            r = rows[kind]
            print("  %-10s median %7.1f ms  min %7.1f  max %7.1f  exit %s  line printed %s" % (
                kind, r["median_ms"], r["min_ms"], r["max_ms"], r["exit_codes"], r["printed_a_line"]))
        print("  Go faster than py-sh by %.1f ms, than py-direct by %.1f ms" % (rows["go_faster_than_py_sh_ms"], rows["go_faster_than_py_direct_ms"]))
    for kind, r in result["selftest"].items():
        print("selftest %-7s median %7.1f ms  min %7.1f  max %7.1f  exit %s" % (kind, r["median_ms"], r["min_ms"], r["max_ms"], r["exit_codes"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
