#!/usr/bin/env python3
"""preload_measure.py - what a set of plugins puts into every session, measured offline (no Claude, no network).

Usage:
  python -I -B tools/evals/preload_measure.py [--root <repo>] --config <name> [--project <folder>] [--json <file>]
  python -I -B tools/evals/preload_measure.py --plugin-dir <plugin folder> [--plugin-dir ...] [--project <folder>]
Static part (characters = Unicode code points):
  skill descriptions   model-invoked skills count as always loaded; manual-only skills (disable-model-invocation)
                       are listed apart and not added (whether Claude Code loads them is still to be measured
                       with /context, see tools/evals/README.md)
  rules                files of budget.json "rules.files" in each plugin (CLAUDE.md fragment, rules/*.md)
Hook part: every command of hooks/hooks.json for SessionStart and UserPromptSubmit runs through bash with a
made-up event JSON in --project (default: a new empty folder), in these cases:
  neutral      SessionStart source=startup; UserPromptSubmit prompt "ok"   (UserPromptSubmit must print nothing)
  probe        each "hook_probes" entry of plugins/<p>/tests/smoke/smoke.json (prompt likely to match)
  repeat       the same probe again in the same session                    (must print nothing)
Limits: tools/budget.json "always_on_all" for the sum of descriptions and rules; a SessionStart text at most
200 characters on one line; a UserPromptSubmit text at most 160 characters.
The text a hook adds is its stdout, or hookSpecificOutput.additionalContext when stdout is JSON.
Exit code: 0 = within every limit, 1 = a limit exceeded or a hook failed a rule, 2 = usage error.
Bash: Git Bash on Windows ($AI_SKILLS_BASH to override); without bash the hook part is skipped with a reason,
or fails when AI_SKILLS_REQUIRE_BASH=1.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(HERE)
sys.path.insert(0, TOOLS)
import repo_lib  # noqa: E402

EVENTS = ("SessionStart", "UserPromptSubmit")
LIMITS = {"SessionStart": 200, "UserPromptSubmit": 160}


def find_bash():
    """Git Bash on Windows (never the WSL launcher in System32), bash elsewhere; None when missing."""
    override = os.environ.get("AI_SKILLS_BASH")
    if override:
        return override
    if os.name != "nt":
        return shutil.which("bash")
    found = []
    git = shutil.which("git")
    if git:
        base = os.path.dirname(os.path.dirname(os.path.realpath(git)))
        found += [os.path.join(base, "bin", "bash.exe"), os.path.join(base, "usr", "bin", "bash.exe")]
    for folder in (os.environ.get("ProgramFiles", ""), os.environ.get("ProgramW6432", "")):
        if folder:
            found.append(os.path.join(folder, "Git", "bin", "bash.exe"))
    for path in found:
        if os.path.isfile(path):
            return path
    return None


def rule_files(folder, patterns):
    import fnmatch
    return [rel for rel in repo_lib.walk_files(folder) if any(fnmatch.fnmatch(rel, p) for p in patterns)]


def static_part(plugins, budget):
    rows = []
    for name, folder in plugins:
        model = manual = 0
        skills = []
        for skill, sfolder in repo_lib.skill_dirs(folder):
            data, _body, error = repo_lib.split_frontmatter(repo_lib.read_text(os.path.join(sfolder, "SKILL.md")))
            desc = "" if error or not data else str(data.get("description") or "")
            is_manual = bool(data and data.get("disable-model-invocation") is True)
            skills.append({"skill": skill, "chars": len(desc), "manual": is_manual})
            if is_manual:
                manual += len(desc)
            else:
                model += len(desc)
        rules = sum(len(repo_lib.read_text(os.path.join(folder, rel)))
                    for rel in rule_files(folder, budget["rules"]["files"]))
        rows.append({"plugin": name, "description_chars": model, "manual_description_chars": manual,
                     "rule_chars": rules, "skills": skills})
    return rows


def hook_commands(folder):
    path = os.path.join(folder, "hooks", "hooks.json")
    if not os.path.isfile(path):
        return []
    data = repo_lib.read_json(path)
    out = []
    for event in EVENTS:
        for group in data.get("hooks", {}).get(event, []):
            for hook in group.get("hooks", []):
                if hook.get("type") == "command" and hook.get("command"):
                    out.append((event, group.get("matcher"), hook["command"]))
    return out


def probes(folder):
    path = os.path.join(folder, "tests", "smoke", "smoke.json")
    if not os.path.isfile(path):
        return []
    return repo_lib.read_json(path).get("hook_probes", [])


def context_text(stdout):
    text = stdout.strip()
    if text.startswith("{"):
        try:
            data = json.loads(text)
        except ValueError:
            return text
        if isinstance(data, dict):
            extra = (data.get("hookSpecificOutput") or {}).get("additionalContext") or ""
            return str(extra).strip()
    return text


def fake_transcript(project, tokens):
    path = os.path.join(project, ".measure-transcript-%s.jsonl" % uuid.uuid4().hex[:8])
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        if tokens:
            handle.write(json.dumps({"type": "assistant", "isSidechain": False, "message": {
                "role": "assistant", "usage": {"input_tokens": int(tokens), "cache_read_input_tokens": 0,
                                               "cache_creation_input_tokens": 0, "output_tokens": 1}}}) + "\n")
    return path


def run_hook(bash, folder, project, command, payload):
    env = dict(os.environ)
    root = os.path.abspath(folder)
    if os.name == "nt":
        root = root.replace("\\", "/")
    env.update({"CLAUDE_PLUGIN_ROOT": root, "CLAUDE_PROJECT_DIR": project, "AI_SKILLS_PYTHON": sys.executable})
    proc = subprocess.run([bash, "-c", command], cwd=project, env=env, input=json.dumps(payload).encode("utf-8"),
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def hook_part(plugins, project, bash):
    rows, problems = [], []
    for name, folder in plugins:
        commands = hook_commands(folder)
        for event, matcher, command in commands:
            cases = []
            session = "measure-" + uuid.uuid4().hex[:12]
            if event == "SessionStart":
                cases.append(("neutral", session, {"source": "startup"}, None, "any"))
            else:
                cases.append(("neutral", session, {"prompt": "ok"}, None, "silent"))
            for i, probe in enumerate(p for p in probes(folder) if p.get("event") == event):
                psession = "measure-" + uuid.uuid4().hex[:12]
                fields = {"prompt": probe["prompt"]} if event == "UserPromptSubmit" else {"source": probe.get("source", "startup")}
                cases.append(("probe%d" % (i + 1), psession, fields, probe.get("transcript_tokens"), probe.get("expect", "any")))
                if event == "UserPromptSubmit":
                    cases.append(("repeat%d" % (i + 1), psession, fields, probe.get("transcript_tokens"), "silent"))
            for label, sess, fields, tokens, expect in cases:
                transcript = fake_transcript(project, tokens)
                payload = dict(fields, hook_event_name=event, session_id=sess, cwd=project, transcript_path=transcript)
                try:
                    code, out = run_hook(bash, folder, project, command, payload)
                except subprocess.TimeoutExpired:
                    code, out = None, ""
                finally:
                    try:
                        os.remove(transcript)
                    except OSError:
                        pass
                text = context_text(out)
                limit = LIMITS[event]
                ok = code == 0 and len(text) <= limit
                why = []
                if code != 0:
                    why.append("exit %s (a hook must always exit 0)" % code)
                if len(text) > limit:
                    why.append("%d characters > %d" % (len(text), limit))
                if event == "SessionStart" and "\n" in text:
                    ok = False
                    why.append("more than one line")
                if expect == "silent" and text:
                    ok = False
                    why.append("must print nothing in this case")
                if expect == "line" and not text:
                    ok = False
                    why.append("expected one line, got nothing")
                script = command.split()[-1].strip('"')
                rows.append({"plugin": name, "event": event, "hook": script, "case": label, "chars": len(text),
                             "limit": limit, "ok": ok, "why": "; ".join(why)})
                if not ok:
                    problems.append("%s %s %s %s: %s" % (name, event, script, label, "; ".join(why)))
    return rows, problems


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="always-loaded context of a plugin set, offline")
    parser.add_argument("--root", default=None)
    parser.add_argument("--config")
    parser.add_argument("--plugin-dir", action="append", default=[])
    parser.add_argument("--project")
    parser.add_argument("--budget")
    parser.add_argument("--json")
    args = parser.parse_args(argv)
    root = repo_lib.repo_root(args.root)
    plugins = []
    if args.config:
        configs = {c["name"]: c["plugins"] for c in repo_lib.read_json(
            os.path.join(root, "tools", "evals", "smoke-configs.json"))["configs"]}
        if args.config not in configs:
            print("preload_measure: unknown --config %r" % args.config, file=sys.stderr)
            return 2
        plugins = [(n, os.path.join(root, "plugins", n)) for n in configs[args.config]]
    plugins += [(repo_lib.plugin_name(os.path.abspath(d)), os.path.abspath(d)) for d in args.plugin_dir]
    if not plugins:
        print("preload_measure: give --config or --plugin-dir", file=sys.stderr)
        return 2
    for name, folder in plugins:
        if not os.path.isdir(folder):
            print("preload_measure: no plugin folder %s" % folder, file=sys.stderr)
            return 2
    budget = repo_lib.read_json(args.budget or os.path.join(root, "tools", "budget.json"))
    problems = []
    rows = static_part(plugins, budget)
    desc = sum(r["description_chars"] for r in rows)
    manual = sum(r["manual_description_chars"] for r in rows)
    rules = sum(r["rule_chars"] for r in rows)
    cap = budget.get("always_on_all", {})
    for r in rows:
        print("static %-14s descriptions %5d  manual-only %5d (not added)  rules %4d" % (
            r["plugin"], r["description_chars"], r["manual_description_chars"], r["rule_chars"]))
    if desc > cap.get("max_description_chars", desc):
        problems.append("descriptions %d > %d characters" % (desc, cap["max_description_chars"]))
    if rules > cap.get("max_rule_chars", rules):
        problems.append("rules %d > %d characters" % (rules, cap["max_rule_chars"]))
    print("static total: descriptions %d / %s, rules %d / %s, manual-only %d" % (
        desc, cap.get("max_description_chars", "-"), rules, cap.get("max_rule_chars", "-"), manual))
    hooks, skipped = [], None
    made = None
    if any(hook_commands(f) for _n, f in plugins):
        bash = find_bash()
        if not bash:
            skipped = "bash not found (Git Bash on Windows; set AI_SKILLS_BASH)"
            if os.environ.get("AI_SKILLS_REQUIRE_BASH") == "1":
                problems.append("hooks: " + skipped + " and AI_SKILLS_REQUIRE_BASH=1")
        else:
            project = os.path.abspath(args.project) if args.project else None
            if not project:
                made = project = tempfile.mkdtemp(prefix="preload-")
            try:
                hooks, hook_problems = hook_part(plugins, project, bash)
                problems += hook_problems
            finally:
                if made:
                    shutil.rmtree(made, ignore_errors=True)
    for h in hooks:
        print("hook   %-14s %-16s %-18s %-8s %4d / %d %s" % (
            h["plugin"], h["event"], h["hook"], h["case"], h["chars"], h["limit"], "ok" if h["ok"] else "FAIL " + h["why"]))
    if skipped:
        print("[SKIP] hooks: %s" % skipped)
    session_start = sum(max([h["chars"] for h in hooks if h["plugin"] == r["plugin"] and h["event"] == "SessionStart"] or [0])
                        for r in rows)
    print("always loaded: %d characters (descriptions %d + rules %d + largest SessionStart text %d)" % (
        desc + rules + session_start, desc, rules, session_start))
    for line in problems:
        print("ERROR " + line)
    verdict = "FAIL" if problems else "OK"
    print("preload_measure: %s (%d plugin(s), %d hook run(s))" % (verdict, len(plugins), len(hooks)))
    if args.json:
        with open(args.json, "w", encoding="utf-8", newline="\n") as handle:
            json.dump({"plugins": rows, "hooks": hooks, "skipped": skipped, "descriptions": desc, "rules": rules,
                       "manual_only": manual, "session_start": session_start, "result": verdict,
                       "problems": problems}, handle, ensure_ascii=False, indent=1)
            handle.write("\n")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
