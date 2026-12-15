#!/usr/bin/env python3
"""trigger_eval.py - trigger tests of the skills of one plugin: does Claude call the right skill for a request?

Test files: PLUGIN/evals/<skill>.triggers.json (format: references/trigger-format.md of this skill).

Usage:
  python trigger_eval.py validate PLUGIN [--langs vi,en,ja] [--min-pos 5] [--min-neg 3]
      check every test file: keys, ids, languages, counts, placeholders, duplicates; offline, free
  python trigger_eval.py plan PLUGIN [selection] [--runs 3] [--tokens-per-run N]
      print the claude command of every case and the cost estimate; runs nothing
  python trigger_eval.py run PLUGIN --yes --out RESULTS.jsonl [--resume] [selection] [--runs 3] [--claude PATH]
      run every case with "claude -p" in a new empty folder (spends tokens). One line per case is added to the
      results file as soon as the case is done; an existing file is never overwritten without --resume.
  python trigger_eval.py score RESULTS.jsonl [--min-pass 0.8]
      pass rate per skill and language, other skills that were called, invalid runs
Selection: --skill NAME ..., --lang vi|en|ja ..., --part train|test (60 / 40 split by case id, for description
tuning: change the description on train cases, confirm on test cases).
A run is valid only when the stream ends with a "result" event that is not an error (the max-turns stop counts);
a timeout, a missing login, a rate limit or a crash is "invalid" and never counts as "not triggered". A case
passes when its trigger rate over the valid runs is >= 0.5 (should_trigger true) or < 0.5 (false); no valid run =
fail. Exit code: 0 = ok, 1 = check failed or pass rate under --min-pass, 2 = usage error or refused.
Standard library only. Derived from the same owner's tools/evals/trigger_eval.py, made independent of the repository.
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

VERSION = "1.0.0"
ALL_LANGS = ("vi", "en", "ja")
MAX_QUERY_CHARS = 600
TOP_KEYS = {"plugin", "skill", "invocation", "cases"}
CASE_KEYS = {"id", "lang", "should_trigger", "query"}
OPTIONAL_CASE = {"near", "on_topic", "note"}
VI_MARKS = re.compile(r"[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]",
                      re.IGNORECASE)
JA_CHARS = re.compile(r"[぀-ヿ一-鿿]")
PLACEHOLDER = re.compile(r"\b(TODO|FIXME|TBD)\b|lorem ipsum", re.IGNORECASE)
DEFAULT_TOKENS_PER_RUN = 25000


def read_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def plugin_name(plugin):
    try:
        name = read_json(os.path.join(plugin, ".claude-plugin", "plugin.json")).get("name")
    except (OSError, ValueError):
        name = None
    if not name:
        raise ValueError("%s/.claude-plugin/plugin.json is missing or has no name; give a plugin folder" % plugin)
    return name


def skill_invocation(plugin, skill):
    """'manual' when SKILL.md says disable-model-invocation: true, 'model' when it does not, None when unreadable."""
    path = os.path.join(plugin, "skills", skill, "SKILL.md")
    try:
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
    except OSError:
        return None
    m = re.match(r"^---\r?\n(.*?)\r?\n---", text, re.DOTALL)
    if not m:
        return None
    return "manual" if re.search(r"(?m)^disable-model-invocation:\s*true\s*$", m.group(1)) else "model"


def skill_names(plugin):
    base = os.path.join(plugin, "skills")
    if not os.path.isdir(base):
        return []
    return sorted(d for d in os.listdir(base) if os.path.isfile(os.path.join(base, d, "SKILL.md")))


def eval_files(plugin):
    folder = os.path.join(plugin, "evals")
    if not os.path.isdir(folder):
        return []
    return [os.path.join(folder, n) for n in sorted(os.listdir(folder)) if n.endswith(".triggers.json")]


def language_ok(lang, text):
    if lang == "vi":
        return bool(VI_MARKS.search(text)) and not JA_CHARS.search(text)
    if lang == "ja":
        return bool(JA_CHARS.search(text))
    return not VI_MARKS.search(text) and not JA_CHARS.search(text)


def norm(text):
    return re.sub(r"\s+", " ", text.strip().lower())


def in_part(case_id, part):
    """train = 60 % of the cases, test = 40 %, chosen by the hash of the id (stable, no random seed)."""
    bucket = int(hashlib.sha256(case_id.encode("utf-8")).hexdigest(), 16) % 10
    return (bucket < 4) == (part == "test")


def validate(plugin, langs, min_pos, min_neg):
    """(errors, summary lines)."""
    errors, summary, seen_ids, seen_queries, covered = [], [], {}, {}, set()
    pname = plugin_name(plugin)
    skills = set(skill_names(plugin))
    names = skills | {"none"}
    for path in eval_files(plugin):
        rel = "evals/" + os.path.basename(path)
        try:
            data = read_json(path)
        except (OSError, ValueError):
            errors.append("%s: not valid JSON" % rel)
            continue
        if not isinstance(data, dict) or not TOP_KEYS <= set(data) or set(data) - TOP_KEYS - {"note"}:
            errors.append("%s: keys must be %s (and optional note)" % (rel, sorted(TOP_KEYS)))
            continue
        skill, invocation, cases = data["skill"], data["invocation"], data["cases"]
        if data["plugin"] != pname:
            errors.append("%s: plugin %r does not match plugin.json name %r" % (rel, data["plugin"], pname))
        if os.path.basename(path) != "%s.triggers.json" % skill:
            errors.append("%s: file name must be %s.triggers.json" % (rel, skill))
        if skill not in skills:
            errors.append("%s: skill %s has no skills/%s/SKILL.md" % (rel, skill, skill))
        elif skill_invocation(plugin, skill) != invocation:
            errors.append("%s: invocation %r but SKILL.md says %r" % (rel, invocation, skill_invocation(plugin, skill)))
        if invocation not in ("model", "manual"):
            errors.append("%s: invocation must be model or manual" % rel)
            continue
        if not isinstance(cases, list) or not cases:
            errors.append("%s: cases must be a non-empty list" % rel)
            continue
        covered.add(skill)
        count = {lang: {"t": 0, "n": 0, "o": 0} for lang in ALL_LANGS}
        rx = re.compile(r"^%s-(vi|en|ja)-([tno])(\d\d)$" % re.escape(skill))
        for i, case in enumerate(cases):
            where = "%s case %d" % (rel, i + 1)
            if not isinstance(case, dict) or not CASE_KEYS <= set(case) or set(case) - CASE_KEYS - OPTIONAL_CASE:
                errors.append("%s: keys must be %s + optional %s" % (where, sorted(CASE_KEYS), sorted(OPTIONAL_CASE)))
                continue
            cid, lang, should, query = case["id"], case["lang"], case["should_trigger"], case["query"]
            where = "%s %s" % (rel, cid)
            if lang not in ALL_LANGS:
                errors.append("%s: lang must be vi, en or ja" % where)
                continue
            if not isinstance(should, bool) or not isinstance(query, str) or not query.strip():
                errors.append("%s: should_trigger must be true or false and query must not be empty" % where)
                continue
            m = rx.match(str(cid))
            if not m or m.group(1) != lang:
                errors.append("%s: id must be %s-<lang>-<t|n|o><two digits> with lang %s" % (where, skill, lang))
                continue
            kind = m.group(2)
            if (kind == "t") != should or (kind == "o") != (case.get("on_topic", False) is True):
                errors.append("%s: id letter %s does not match should_trigger / on_topic" % (where, kind))
            if should and invocation == "manual":
                errors.append("%s: a manual-only skill is never called by the model (should_trigger must be false)" % where)
            if kind == "n" and case.get("near") not in names:
                errors.append("%s: near must name a skill of the plugin or 'none'" % where)
            if cid in seen_ids:
                errors.append("%s: id also in %s" % (where, seen_ids[cid]))
            seen_ids[cid] = rel
            if norm(query) in seen_queries:
                errors.append("%s: same query as %s" % (where, seen_queries[norm(query)]))
            seen_queries[norm(query)] = where
            if len(query) > MAX_QUERY_CHARS:
                errors.append("%s: query longer than %d characters" % (where, MAX_QUERY_CHARS))
            if PLACEHOLDER.search(query):
                errors.append("%s: the query is still a placeholder; write a realistic request" % where)
            if query.lstrip().startswith("/") or ("%s:%s" % (pname, skill)) in query.lower():
                errors.append("%s: the query must not call the skill by name (slash command or plugin:skill)" % where)
            if not language_ok(lang, query):
                errors.append("%s: query does not look like %s" % (where, lang))
            count[lang][kind] += 1
        for lang in langs:
            c = count[lang]
            positive = c["t"] if invocation == "model" else c["o"]
            if positive < min_pos or c["n"] < min_neg:
                errors.append("%s: language %s needs at least %d %s + %d should-not cases, has %d + %d" % (
                    rel, lang, min_pos, "should-trigger" if invocation == "model" else "on-topic", min_neg,
                    positive, c["n"]))
        summary.append("%s:%s %s %s" % (pname, skill, invocation, " ".join(
            "%s=%d/%d" % (lang, count[lang]["t"] + count[lang]["o"], count[lang]["n"]) for lang in ALL_LANGS)))
    for skill in sorted(skills - covered):
        errors.append("skills/%s: no test file evals/%s.triggers.json" % (skill, skill))
    return errors, summary


def select_cases(plugin, args):
    rows, pname = [], plugin_name(plugin)
    for path in eval_files(plugin):
        data = read_json(path)
        if args.skill and data["skill"] not in args.skill:
            continue
        for case in data["cases"]:
            if args.lang and case["lang"] not in args.lang:
                continue
            if args.part and not in_part(case["id"], args.part):
                continue
            rows.append(dict(case, plugin=pname, skill=data["skill"], invocation=data["invocation"]))
    return rows


def claude_argv(query, plugin, claude="claude"):
    return [claude, "-p", query, "--output-format", "stream-json", "--verbose", "--max-turns", "1",
            "--plugin-dir", plugin]


def events(stream_text):
    for line in stream_text.splitlines():
        line = line.strip()
        if line.startswith("{"):
            try:
                event = json.loads(line)
            except ValueError:
                continue
            if isinstance(event, dict):
                yield event


def skills_called(stream_text):
    called = []
    for event in events(stream_text):
        message = event.get("message")
        content = message.get("content") if isinstance(message, dict) else None
        for item in content if isinstance(content, list) else []:
            if isinstance(item, dict) and item.get("type") == "tool_use" and item.get("name") == "Skill":
                data = item.get("input") or {}
                name = data.get("skill") or data.get("command") or data.get("name")
                if isinstance(name, str) and name:
                    called.append(name.lstrip("/"))
    return called


def run_valid(stream_text):
    for event in events(stream_text):
        if event.get("type") == "result":
            return not event.get("is_error") or str(event.get("subtype") or "") == "error_max_turns"
    return False


def quote(arg):
    return arg if re.match(r"^[\w@%+=:,./\\-]+$", arg) else '"' + arg.replace('"', '\\"') + '"'


def cmd_plan(plugin, args):
    rows = select_cases(plugin, args)
    for row in rows:
        print("%s\t%s" % (row["id"], " ".join(quote(a) for a in claude_argv(row["query"], plugin))))
    runs = len(rows) * args.runs
    print("plan: %d case(s) x %d run(s) = %d claude run(s); about %s input tokens at %d per run (estimate; "
          "measure one run first)" % (len(rows), args.runs, runs, "{:,}".format(runs * args.tokens_per_run),
                                      args.tokens_per_run))
    return 0


def run_claude(argv, cwd, timeout):
    """(exit code, stdout text) of one claude run; raises subprocess.TimeoutExpired. Replaced in tests."""
    proc = subprocess.run(argv, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def valid(run):
    return run.get("valid", "error" not in run)


def complete(case, runs):
    return len(case.get("runs", [])) >= runs and all(valid(r) for r in case["runs"])


def read_results(path):
    header, cases, broken = {}, {}, 0
    with open(path, encoding="utf-8") as handle:
        for line in handle.read().splitlines():
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except ValueError:
                broken += 1       # a line cut short: its case runs again on --resume
                continue
            if "tool" in row:
                header = row
            elif "id" in row:
                cases[row["id"]] = row
    if broken:
        print("trigger_eval: warning: %d unreadable line(s) skipped; --resume runs those cases again" % broken,
              file=sys.stderr)
    return {"header": header, "cases": list(cases.values())}


def cmd_run(plugin, args):
    if not args.yes:
        print("trigger_eval: run spends tokens; run 'plan' first, then add --yes", file=sys.stderr)
        return 2
    if not args.out:
        print("trigger_eval: --out RESULTS.jsonl is required", file=sys.stderr)
        return 2
    out, top = os.path.abspath(args.out), os.path.realpath(plugin)
    if os.path.normcase(os.path.realpath(out)).startswith(os.path.normcase(top) + os.sep):
        print("trigger_eval: --out must be outside the plugin folder", file=sys.stderr)
        return 2
    if os.path.exists(out) and not args.resume:
        print("trigger_eval: %s exists; add --resume to continue it (never overwritten)" % out, file=sys.stderr)
        return 2
    claude = args.claude or shutil.which("claude")
    if not claude:
        print("trigger_eval: claude not found on PATH; give --claude PATH", file=sys.stderr)
        return 2
    rows, done = select_cases(plugin, args), {}
    if os.path.exists(out):
        try:
            done = {c["id"]: c for c in read_results(out)["cases"] if complete(c, args.runs)}
        except (OSError, ValueError, KeyError):
            print("trigger_eval: cannot read %s to resume" % out, file=sys.stderr)
            return 2
        with open(out, "rb") as handle:
            data = handle.read()
        if data and not data.endswith(b"\n"):
            with open(out, "ab") as handle:
                handle.write(b"\n")
    else:
        header = {"tool": "trigger_eval", "version": VERSION, "runs": args.runs,
                  "at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        with open(out, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(json.dumps(header) + "\n")
    if done:
        print("trigger_eval: resume: %d case(s) already complete, %d to run" % (
            len([r for r in rows if r["id"] in done]), len([r for r in rows if r["id"] not in done])))
    for n, row in enumerate(rows, 1):
        if row["id"] in done:
            continue
        runs = []
        for _ in range(args.runs):
            work = tempfile.mkdtemp(prefix="trig-")
            try:
                try:
                    code, text = run_claude(claude_argv(row["query"], plugin, claude), work, args.timeout)
                    called = skills_called(text)
                    run = {"exit": code, "skills": called, "valid": run_valid(text),
                           "triggered": any(c == "%s:%s" % (row["plugin"], row["skill"]) for c in called)}
                    if not run["valid"]:
                        run["error"] = "no result event" if '"result"' not in text else "error result"
                    runs.append(run)
                except subprocess.TimeoutExpired:
                    runs.append({"exit": None, "skills": [], "triggered": False, "valid": False, "error": "timeout"})
            finally:
                shutil.rmtree(work, ignore_errors=True)
        item = {k: row[k] for k in ("plugin", "skill", "id", "lang", "should_trigger")}
        item["runs"] = runs
        with open(out, "a", encoding="utf-8", newline="\n") as handle:
            handle.write(json.dumps(item, ensure_ascii=False) + "\n")
        print("[%d/%d] %s %s" % (n, len(rows), row["id"],
                                 "".join(("x" if r["triggered"] else ".") if valid(r) else "!" for r in runs)))
    report = read_results(out)
    wanted = {r["id"] for r in rows}
    report["cases"] = [c for c in report["cases"] if c["id"] in wanted]
    return score(report, args.min_pass)


def score(report, min_pass):
    groups, wrong, passed, total, invalid = {}, {}, 0, 0, 0
    for case in report["cases"]:
        runs = [r for r in case["runs"] if valid(r)]
        invalid += len(case["runs"]) - len(runs)
        rate = sum(1 for r in runs if r["triggered"]) / len(runs) if runs else 0.0
        ok = bool(runs) and (rate >= 0.5 if case["should_trigger"] else rate < 0.5)
        g = groups.setdefault("%s:%s %s" % (case["plugin"], case["skill"], case["lang"]), [0, 0])
        g[0] += 1 if ok else 0
        g[1] += 1
        passed += 1 if ok else 0
        total += 1
        for r in runs:
            for name in r["skills"]:
                if name != "%s:%s" % (case["plugin"], case["skill"]):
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
    parser = argparse.ArgumentParser(description="trigger tests of the skills of one plugin")
    parser.add_argument("command", choices=["validate", "plan", "run", "score"])
    parser.add_argument("target", help="validate, plan, run: the plugin folder; score: the results file")
    parser.add_argument("--langs", default="vi,en,ja")
    parser.add_argument("--min-pos", type=int, default=5)
    parser.add_argument("--min-neg", type=int, default=3)
    parser.add_argument("--skill", action="append")
    parser.add_argument("--lang", action="append", choices=ALL_LANGS)
    parser.add_argument("--part", choices=["train", "test"])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--tokens-per-run", type=int, default=DEFAULT_TOKENS_PER_RUN)
    parser.add_argument("--timeout", type=int, default=180)
    parser.add_argument("--min-pass", type=float, default=0.8)
    parser.add_argument("--out")
    parser.add_argument("--claude")
    parser.add_argument("--yes", action="store_true")
    parser.add_argument("--resume", action="store_true")
    args = parser.parse_args(argv)
    if args.command == "score":
        try:
            return score(read_results(args.target), args.min_pass)
        except (OSError, ValueError, KeyError):
            print("trigger_eval: cannot read %s" % args.target, file=sys.stderr)
            return 2
    plugin = os.path.abspath(args.target)
    try:
        if args.command == "validate":
            langs = [x for x in args.langs.split(",") if x]
            if not langs or any(x not in ALL_LANGS for x in langs):
                print("trigger_eval: --langs takes vi, en, ja separated by commas", file=sys.stderr)
                return 2
            errors, summary = validate(plugin, langs, args.min_pos, args.min_neg)
            for line in summary:
                print(line)
            for line in errors:
                print("ERROR " + line)
            print("validate: %s (%d file(s), %d error(s))" % ("OK" if not errors else "FAIL", len(summary), len(errors)))
            return 1 if errors else 0
        if args.command == "plan":
            return cmd_plan(plugin, args)
        return cmd_run(plugin, args)
    except ValueError as exc:
        print("trigger_eval: %s" % exc, file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
