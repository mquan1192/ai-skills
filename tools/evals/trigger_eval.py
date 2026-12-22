#!/usr/bin/env python3
"""trigger_eval.py - trigger tests of the skills: does Claude call the right skill for a user request?

Test files: plugins/<plugin>/evals/<skill>.triggers.json (format: tools/evals/README.md).

Usage:
  python -I -B tools/evals/trigger_eval.py validate [--root <repo>]
      check every test file: keys, ids, 3 languages, minimum counts, language of each query, coverage
  python -I -B tools/evals/trigger_eval.py plan [--root <repo>] [selection] [--runs 3] [--tokens-per-run N]
      print the claude command of every case and the cost estimate; runs nothing
  python -I -B tools/evals/trigger_eval.py run --yes --out <results.jsonl> [--resume] [--root <repo>] [selection]
                                                [--runs 3]
      run every case with "claude -p" in a new empty folder (spends tokens). One line per case is added to the
      results file (JSON Lines) as soon as the case is done; --resume keeps the cases already complete and runs
      the others again (an interrupted or partly failed run is continued, not paid twice). Without --resume an
      existing results file is never overwritten.
  python -I -B tools/evals/trigger_eval.py score <results.jsonl> [--min-pass 0.8]
      summary of a results file: pass rate per skill and language, wrong skills that were called, invalid runs
Selection: --config <name from tools/evals/smoke-configs.json> (plugins loaded in each run; default "all"),
--plugin <name> ..., --skill <name> ..., --lang vi|en|ja ...
A run is valid only when the stream ends with a "result" event that is not an error (the max-turns stop counts
as valid); a timeout, a missing login, a rate limit or a crash is "invalid" and never counts as "not triggered".
A case passes when its trigger rate over the valid runs (runs that called <plugin>:<skill> / valid runs) is
>= 0.5 for should_trigger true and < 0.5 for should_trigger false; a case without a valid run fails, and score
fails while any run is invalid (rerun with --resume). Exit code: 0 = ok, 1 = check failed / pass rate under --min-pass,
2 = usage error or refused.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(HERE)
sys.path.insert(0, TOOLS)
import repo_lib  # noqa: E402

VERSION = "1.1.0"
LANGS = ("vi", "en", "ja")
MIN_POSITIVE = 5
MIN_NEGATIVE = 3
MAX_QUERY_CHARS = 600
TOP_KEYS = {"plugin", "skill", "invocation", "cases"}
OPTIONAL_TOP = {"note"}
CASE_KEYS = {"id", "lang", "should_trigger", "query"}
OPTIONAL_CASE = {"near", "on_topic", "note"}
VI_MARKS = re.compile(r"[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]",
                      re.IGNORECASE)
JA_CHARS = re.compile(r"[぀-ヿ一-鿿]")
DEFAULT_TOKENS_PER_RUN = 25000


def configs_file(root):
    return os.path.join(root, "tools", "evals", "smoke-configs.json")


def load_configs(root):
    data = repo_lib.read_json(configs_file(root))
    return {c["name"]: c["plugins"] for c in data["configs"]}


def skill_invocation(skill_folder):
    """'manual' when SKILL.md says disable-model-invocation: true, else 'model'; None when unreadable."""
    try:
        text = repo_lib.read_text(os.path.join(skill_folder, "SKILL.md"))
    except OSError:
        return None
    data, _body, error = repo_lib.split_frontmatter(text)
    if error or data is None:
        return None
    return "manual" if data.get("disable-model-invocation") is True else "model"


def is_beta(skill_folder):
    """True when the frontmatter of SKILL.md says metadata: status: beta."""
    try:
        text = repo_lib.read_text(os.path.join(skill_folder, "SKILL.md"))
    except OSError:
        return False
    head = text.split("\n---", 1)[0]
    return re.search(r"^metadata:\n(?:[ \t]+.*\n)*?[ \t]+status: beta[ \t]*$", head, re.M) is not None


def eval_files(root):
    """[(plugin, path)] of plugins/*/evals/*.triggers.json, sorted."""
    out = []
    base = os.path.join(root, "plugins")
    if not os.path.isdir(base):
        return out
    for plugin in sorted(os.listdir(base)):
        folder = os.path.join(base, plugin, "evals")
        if os.path.isdir(folder):
            for name in sorted(os.listdir(folder)):
                if name.endswith(".triggers.json"):
                    out.append((plugin, os.path.join(folder, name)))
    return out


def language_ok(lang, text):
    if lang == "vi":
        return bool(VI_MARKS.search(text)) and not JA_CHARS.search(text)
    if lang == "ja":
        return bool(JA_CHARS.search(text))
    return not VI_MARKS.search(text) and not JA_CHARS.search(text)


def norm(text):
    return re.sub(r"\s+", " ", text.strip().lower())


def validate(root):
    """List of error strings (empty = ok) and list of summary lines."""
    errors, summary = [], []
    seen_ids, seen_queries = {}, {}
    known = {}
    for plugin, folder in repo_lib.plugin_dirs(root):
        for skill, sfolder in repo_lib.skill_dirs(folder):
            known[(plugin, skill)] = skill_invocation(sfolder)
    all_skill_names = {s for (_p, s) in known} | {"none"}
    covered = set()
    for plugin, path in eval_files(root):
        rel = os.path.relpath(path, root).replace(os.sep, "/")
        try:
            data = repo_lib.read_json(path)
        except (OSError, ValueError) as exc:
            errors.append("%s: not valid JSON (%s)" % (rel, exc.__class__.__name__))
            continue
        if not isinstance(data, dict):
            errors.append("%s: top level must be an object" % rel)
            continue
        keys = set(data)
        if not TOP_KEYS <= keys or keys - TOP_KEYS - OPTIONAL_TOP:
            errors.append("%s: keys must be %s (got %s)" % (rel, sorted(TOP_KEYS), sorted(keys)))
            continue
        skill, invocation, cases = data["skill"], data["invocation"], data["cases"]
        if data["plugin"] != plugin:
            errors.append("%s: plugin %r does not match its folder %r" % (rel, data["plugin"], plugin))
        if os.path.basename(path) != "%s.triggers.json" % skill:
            errors.append("%s: file name must be %s.triggers.json" % (rel, skill))
        if (plugin, skill) not in known:
            errors.append("%s: skill %s:%s not found (plugins/%s/skills/%s/SKILL.md)" % (rel, plugin, skill, plugin, skill))
        elif known[(plugin, skill)] != invocation:
            errors.append("%s: invocation %r but SKILL.md says %r" % (rel, invocation, known[(plugin, skill)]))
        if invocation not in ("model", "manual"):
            errors.append("%s: invocation must be model or manual" % rel)
            continue
        if not isinstance(cases, list) or not cases:
            errors.append("%s: cases must be a non-empty list" % rel)
            continue
        covered.add((plugin, skill))
        count = {lang: {"t": 0, "n": 0, "o": 0} for lang in LANGS}
        id_rx = re.compile(r"^%s-(vi|en|ja)-([tno])(\d\d)$" % re.escape(skill))
        for i, case in enumerate(cases):
            where = "%s case %d" % (rel, i + 1)
            if not isinstance(case, dict):
                errors.append("%s: must be an object" % where)
                continue
            ckeys = set(case)
            if not CASE_KEYS <= ckeys or ckeys - CASE_KEYS - OPTIONAL_CASE:
                errors.append("%s: keys must be %s + optional %s" % (where, sorted(CASE_KEYS), sorted(OPTIONAL_CASE)))
                continue
            cid, lang, should, query = case["id"], case["lang"], case["should_trigger"], case["query"]
            where = "%s %s" % (rel, cid)
            if lang not in LANGS:
                errors.append("%s: lang must be vi, en or ja" % where)
                continue
            if not isinstance(should, bool):
                errors.append("%s: should_trigger must be true or false" % where)
                continue
            if not isinstance(query, str) or not query.strip():
                errors.append("%s: empty query" % where)
                continue
            m = id_rx.match(str(cid))
            if not m or m.group(1) != lang:
                errors.append("%s: id must be %s-<lang>-<t|n|o><two digits> with lang %s" % (where, skill, lang))
                continue
            kind = m.group(2)
            on_topic = case.get("on_topic", False)
            if (kind == "t") != should or (kind == "o") != (on_topic is True):
                errors.append("%s: id letter %s does not match should_trigger / on_topic" % (where, kind))
            if should and invocation == "manual":
                errors.append("%s: a manual-only skill is never called by the model (should_trigger must be false)" % where)
            if not should and kind == "n" and case.get("near") not in all_skill_names:
                errors.append("%s: near must name a skill of the repository or 'none'" % where)
            if (plugin, cid) in seen_ids:        # ids are unique per plugin (/<plugin>:<skill> keeps them apart)
                errors.append("%s: id also in %s" % (where, seen_ids[(plugin, cid)]))
            seen_ids[(plugin, cid)] = rel
            key = norm(query)
            if key in seen_queries:
                errors.append("%s: same query as %s" % (where, seen_queries[key]))
            seen_queries[key] = where
            if len(query) > MAX_QUERY_CHARS:
                errors.append("%s: query longer than %d characters" % (where, MAX_QUERY_CHARS))
            lowered = query.lower()
            if lowered.lstrip().startswith("/") or ("%s:%s" % (plugin, skill)) in lowered:
                errors.append("%s: the query must not call the skill by name (slash command or plugin:skill)" % where)
            if not language_ok(lang, query):
                errors.append("%s: query does not look like %s" % (where, {"vi": "Vietnamese (no diacritics found)",
                                                                           "en": "English", "ja": "Japanese"}[lang]))
            count[lang][kind] += 1
        for lang in LANGS:
            c = count[lang]
            if invocation == "model":
                ok = c["t"] >= MIN_POSITIVE and c["n"] >= MIN_NEGATIVE
                need = "%d should-trigger + %d should-not" % (MIN_POSITIVE, MIN_NEGATIVE)
                have = "%d + %d" % (c["t"], c["n"])
            else:
                ok = c["o"] >= MIN_POSITIVE and c["n"] >= MIN_NEGATIVE
                need = "%d on-topic + %d other (all should_trigger false)" % (MIN_POSITIVE, MIN_NEGATIVE)
                have = "%d + %d" % (c["o"], c["n"])
            if not ok:
                errors.append("%s: language %s needs at least %s, has %s" % (rel, lang, need, have))
        summary.append("%s:%s %s %s" % (plugin, skill, invocation, " ".join(
            "%s=%d/%d" % (lang, count[lang]["t"] + count[lang]["o"], count[lang]["n"]) for lang in LANGS)))
    for (plugin, skill), invocation in sorted(known.items()):
        if (plugin, skill) not in covered:
            if invocation == "manual" and is_beta(os.path.join(root, "plugins", plugin, "skills", skill)):
                summary.append("%s:%s manual, beta: no trigger cases yet" % (plugin, skill))
                continue
            errors.append("plugins/%s/skills/%s: no test file plugins/%s/evals/%s.triggers.json" % (plugin, skill, plugin, skill))
    return errors, summary


def select_cases(root, args):
    rows = []
    for plugin, path in eval_files(root):
        data = repo_lib.read_json(path)
        if args.plugin and plugin not in args.plugin:
            continue
        if args.skill and data["skill"] not in args.skill:
            continue
        for case in data["cases"]:
            if args.lang and case["lang"] not in args.lang:
                continue
            rows.append(dict(case, plugin=plugin, skill=data["skill"], invocation=data["invocation"]))
    return rows


def plugin_folders(root, config):
    configs = load_configs(root)
    if config not in configs:
        raise SystemExit("unknown --config %r (known: %s)" % (config, ", ".join(sorted(configs))))
    return [os.path.join(root, "plugins", name) for name in configs[config]]


def claude_argv(query, folders, claude="claude"):
    argv = [claude, "-p", query, "--output-format", "stream-json", "--verbose", "--max-turns", "1"]
    for folder in folders:
        argv += ["--plugin-dir", folder]
    return argv


def skills_called(stream_text):
    """Skill names called in a 'claude -p --output-format stream-json' transcript (in order)."""
    called = []
    for line in stream_text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            event = json.loads(line)
        except ValueError:
            continue
        message = event.get("message") if isinstance(event, dict) else None
        content = message.get("content") if isinstance(message, dict) else None
        if not isinstance(content, list):
            continue
        for item in content:
            if isinstance(item, dict) and item.get("type") == "tool_use" and item.get("name") == "Skill":
                data = item.get("input") or {}
                name = data.get("skill") or data.get("command") or data.get("name")
                if isinstance(name, str) and name:
                    called.append(name.lstrip("/"))
    return called


def run_valid(stream_text):
    """True when the stream has a final "result" event that is not an error (max-turns stop allowed)."""
    for line in stream_text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if isinstance(event, dict) and event.get("type") == "result":
            subtype = str(event.get("subtype") or "")
            return not event.get("is_error") or subtype == "error_max_turns"
    return False


def is_skill(name, plugin, skill):
    """Only the plugin-qualified name counts: a personal skill with the same bare name is another skill."""
    return name == "%s:%s" % (plugin, skill)


def quote(arg):
    return arg if re.match(r"^[\w@%+=:,./\\-]+$", arg) else '"' + arg.replace('"', '\\"') + '"'


def cmd_plan(root, args):
    rows = select_cases(root, args)
    folders = plugin_folders(root, args.config)
    for row in rows:
        print("%s\t%s" % (row["id"], " ".join(quote(a) for a in claude_argv(row["query"], folders))))
    runs = len(rows) * args.runs
    print("plan: %d case(s) x %d run(s) = %d claude run(s); config %s (%d plugin(s)); about %s input tokens "
          "at %d per run (estimate, measure one run first)" % (
              len(rows), args.runs, runs, args.config, len(folders), "{:,}".format(runs * args.tokens_per_run),
              args.tokens_per_run))
    return 0


def personal_skills():
    base = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    folder = os.path.join(base, "skills")
    return sorted(os.listdir(folder)) if os.path.isdir(folder) else []


def find_claude():
    return shutil.which("claude")


def run_claude(argv, cwd, timeout):
    """(exit code, stdout text) of one claude run; raises subprocess.TimeoutExpired. Replaced in tests."""
    proc = subprocess.run(argv, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def read_results(path):
    """{"header": {...}, "cases": [...]} from a JSON Lines results file (the last line of a case id wins);
    a results file of version 1.0.0 (one JSON object) is read too."""
    with open(path, encoding="utf-8") as handle:
        text = handle.read()
    try:
        whole = json.loads(text)
        if isinstance(whole, dict) and "cases" in whole:
            return {"header": {k: v for k, v in whole.items() if k != "cases"}, "cases": whole["cases"]}
    except ValueError:
        pass
    header, cases, broken = {}, {}, 0
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            broken += 1  # a line cut short (run stopped while writing, disk full): its case runs again on --resume
            continue
        if "cases" in row or "tool" in row:
            header = row
        elif "id" in row:
            cases[row["id"]] = row
    if broken:
        print("trigger_eval: warning: %d unreadable line(s) in %s skipped; --resume runs those cases again"
              % (broken, os.path.basename(path)), file=sys.stderr)
    return {"header": header, "cases": list(cases.values())}


def complete(case, runs):
    return len(case.get("runs", [])) >= runs and all(valid(r) for r in case["runs"])


def valid(run):
    return run.get("valid", "error" not in run)


def cmd_run(root, args):
    if not args.yes:
        print("trigger_eval: run spends tokens; add --yes to start (see 'plan' for the cost)", file=sys.stderr)
        return 2
    if not args.out:
        print("trigger_eval: --out <results.json> is required", file=sys.stderr)
        return 2
    out = os.path.abspath(args.out)
    top = os.path.realpath(root)
    if os.path.normcase(os.path.realpath(out)).startswith(os.path.normcase(top) + os.sep):
        print("trigger_eval: --out must be outside the repository", file=sys.stderr)
        return 2
    if os.path.exists(out) and not args.resume:
        print("trigger_eval: %s exists; add --resume to continue it (never overwritten)" % out, file=sys.stderr)
        return 2
    claude = find_claude()
    if not claude:
        print("trigger_eval: claude not found on PATH", file=sys.stderr)
        return 2
    extra = personal_skills()
    if extra:
        print("trigger_eval: note: %d personal skill(s) in the Claude config folder can compete with the plugins"
              % len(extra), file=sys.stderr)
    rows = select_cases(root, args)
    folders = plugin_folders(root, args.config)
    done = {}
    if os.path.exists(out):
        try:
            old = read_results(out)
            done = {c["id"]: c for c in old["cases"] if complete(c, args.runs)}
        except (OSError, ValueError, KeyError):
            print("trigger_eval: cannot read %s to resume" % out, file=sys.stderr)
            return 2
        if old["header"].get("config", args.config) != args.config:
            print("trigger_eval: %s was run with --config %s, not %s; use another --out"
                  % (out, old["header"].get("config"), args.config), file=sys.stderr)
            return 2
        if old["header"].get("runs", args.runs) != args.runs:
            print("trigger_eval: note: %s was started with --runs %s; cases are complete at --runs %d"
                  % (out, old["header"].get("runs"), args.runs), file=sys.stderr)
        with open(out, "rb") as handle:
            handle.seek(0, os.SEEK_END)
            size = handle.tell()
            if size:
                handle.seek(size - 1)
                last = handle.read(1)
        if size and last != b"\n":
            with open(out, "a", encoding="utf-8", newline="\n") as handle:
                handle.write("\n")  # a cut last line stays on its own line, the next case starts a new one
    else:
        header = {"tool": "trigger_eval", "version": VERSION, "config": args.config, "runs": args.runs,
                  "at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        with open(out, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(json.dumps(header, ensure_ascii=False) + "\n")
    if done:
        print("trigger_eval: resume: %d case(s) already complete, %d to run"
              % (len([r for r in rows if r["id"] in done]), len([r for r in rows if r["id"] not in done])))
    for n, row in enumerate(rows, 1):
        if row["id"] in done:
            continue
        runs = []
        for _ in range(args.runs):
            work = tempfile.mkdtemp(prefix="trig-")
            try:
                if shutil.which("git"):
                    subprocess.run(["git", "init", "-q"], cwd=work, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                try:
                    code, text = run_claude(claude_argv(row["query"], folders, claude), work, args.timeout)
                    called = skills_called(text)
                    run = {"exit": code, "skills": called, "valid": run_valid(text),
                           "triggered": any(is_skill(c, row["plugin"], row["skill"]) for c in called)}
                    if not run["valid"]:
                        run["error"] = "no result event" if '"result"' not in text else "error result"
                    runs.append(run)
                except subprocess.TimeoutExpired:
                    runs.append({"exit": None, "skills": [], "triggered": False, "valid": False, "error": "timeout"})
            finally:
                shutil.rmtree(work, ignore_errors=True)
        item = {k: row[k] for k in ("plugin", "skill", "id", "lang", "should_trigger")}
        item["runs"] = runs
        with open(out, "a", encoding="utf-8", newline="\n") as handle:  # saved per case: nothing paid is lost
            handle.write(json.dumps(item, ensure_ascii=False) + "\n")
        print("[%d/%d] %s %s" % (n, len(rows), row["id"],
                                 "".join(("x" if r["triggered"] else ".") if valid(r) else "!" for r in runs)))
    report = read_results(out)
    wanted = {r["id"] for r in rows}
    report["cases"] = [c for c in report["cases"] if c["id"] in wanted]
    return score(report, args.min_pass)


def score(report, min_pass):
    groups, wrong = {}, {}
    passed = total = invalid = 0
    for case in report["cases"]:
        runs = [r for r in case["runs"] if valid(r)]
        invalid += len(case["runs"]) - len(runs)
        rate = sum(1 for r in runs if r["triggered"]) / len(runs) if runs else 0.0
        ok = rate >= 0.5 if case["should_trigger"] else rate < 0.5
        if not runs:
            ok = False  # no valid run: no result, never a pass
        key = "%s:%s %s" % (case["plugin"], case["skill"], case["lang"])
        g = groups.setdefault(key, [0, 0])
        g[0] += 1 if ok else 0
        g[1] += 1
        passed += 1 if ok else 0
        total += 1
        for r in runs:
            for name in r["skills"]:
                if not is_skill(name, case["plugin"], case["skill"]):
                    wrong[name] = wrong.get(name, 0) + 1
        if not ok:
            print("FAIL %s should_trigger=%s rate=%.2f" % (case["id"], str(case["should_trigger"]).lower(), rate))
    for key in sorted(groups):
        print("%-32s %d/%d" % (key, groups[key][0], groups[key][1]))
    if wrong:
        print("other skills called: " + ", ".join("%s x%d" % (k, wrong[k]) for k in sorted(wrong)))
    if invalid:
        print("invalid runs: %d (timeout, login, rate limit or crash; not counted; rerun with --resume)" % invalid)
    rate = passed / total if total else 0.0
    verdict = "PASS" if total and rate >= min_pass and not invalid else "FAIL"
    print("score: %s %d/%d case(s) pass (%.0f%%, minimum %.0f%%)" % (verdict, passed, total, rate * 100, min_pass * 100))
    return 0 if verdict == "PASS" else 1


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="trigger tests of the skills")
    parser.add_argument("command", choices=["validate", "plan", "run", "score"])
    parser.add_argument("results", nargs="?", help="score: results file")
    parser.add_argument("--root", default=None)
    parser.add_argument("--config", default="all")
    parser.add_argument("--plugin", action="append")
    parser.add_argument("--skill", action="append")
    parser.add_argument("--lang", action="append", choices=LANGS)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--tokens-per-run", type=int, default=DEFAULT_TOKENS_PER_RUN)
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--min-pass", type=float, default=0.8)
    parser.add_argument("--out")
    parser.add_argument("--yes", action="store_true")
    parser.add_argument("--resume", action="store_true")
    args = parser.parse_args(argv)
    root = repo_lib.repo_root(args.root)
    if args.command == "validate":
        errors, summary = validate(root)
        for line in summary:
            print(line)
        for line in errors:
            print("ERROR " + line)
        print("validate: %s (%d file(s), %d error(s))" % ("OK" if not errors else "FAIL", len(summary), len(errors)))
        return 1 if errors else 0
    if args.command == "plan":
        return cmd_plan(root, args)
    if args.command == "run":
        return cmd_run(root, args)
    if not args.results:
        print("trigger_eval: score needs a results file", file=sys.stderr)
        return 2
    try:
        report = read_results(args.results)
    except (OSError, ValueError, KeyError):
        print("trigger_eval: cannot read %s" % args.results, file=sys.stderr)
        return 2
    return score(report, args.min_pass)


if __name__ == "__main__":
    sys.exit(main())
