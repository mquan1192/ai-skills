#!/usr/bin/env python3
"""blind_eval.py - blind comparison of two versions of a skill (base and candidate) on a fixed set of tasks.

Test definition: one JSON file (format: tools/evals/BLIND.md). Paths in it are relative to that file.

Usage:
  python -I -B tools/evals/blind_eval.py validate <blind.json>
      check the definition, then the leak check of the tasks (layer 1, by script); runs nothing
  python -I -B tools/evals/blind_eval.py plan <blind.json> [--level minimal|standard|full]
      print the token warning of each level (or of one): sub-agents, model, rounds, tokens; runs nothing
  python -I -B tools/evals/blind_eval.py run <blind.json> --level <level> --out <folder> [--yes]
      spend tokens: leak check layer 2 (one sub-agent), writers, answer check, judges, tally. Without --level
      the run stops; at a terminal the tool asks for a level and starts only on a typed level name.
      Existing answers and verdicts in --out are kept (a stopped run is continued, not paid twice).
  python -I -B tools/evals/blind_eval.py tally <blind.json> --level <level> --out <folder>
      the result again from the verdict files of --out
Every sub-agent is a "claude -p" run in a new empty folder (clean context). Writers and judges write their
result to a file in that folder; the tool reads only those files, never a transcript. Judges see "A" and "B"
only; the key (which side is which version) stays in <out>/key.json.
Exit code: 0 = ok / PASS, 1 = check failed (leak, blinding, threshold), 2 = usage error or refused.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

VERSION = "1.0.0"
SIDES = ("base", "candidate")
DEFAULT_LEVEL = "minimal"
LEVELS = {
    # runs: writer runs per version and task; aa: control pairs candidate vs candidate; model of every sub-agent
    "minimal": {"runs": 1, "aa": 1, "model": "sonnet",
                "note": "indicative only: one run per version, no majority; not a release threshold"},
    "standard": {"runs": 3, "aa": 2, "model": "sonnet",
                 "note": "majority of 3 runs; cheaper model than the full level"},
    "full": {"runs": 3, "aa": 3, "model": "opus",
             "note": "majority of 3 runs with the strongest model; use for a release decision"},
}
DEFAULT_TOKENS = {"writer": 30000, "judge": 58000, "leak_check": 80000}
DEFAULT_LEAK = {"ngram_words": 5, "ja_chars": 8, "min_shared_terms": 4}
DEFAULT_THRESHOLDS = {"min_wins": None, "allow_trap_loss": False, "allow_correctness_fail": False,
                      "max_aa_decisive": None}
TOP_KEYS = {"versions", "tasks", "writer_prompt", "judge_prompt"}
OPTIONAL_TOP = {"name", "blind_terms", "aa_tasks", "tokens", "leak", "thresholds", "levels", "note"}
TEXT_EXT = (".md", ".txt", ".json", ".yml", ".yaml", ".toml", ".py", ".sh", ".ps1")
WORD = re.compile(r"\w+", re.UNICODE)
JA_RUN = re.compile(r"[぀-ヿ一-鿿]+")
TERM = re.compile(r"^(?=\w*\d)\w{2,}$|^\w*[a-z]\w*[A-Z]\w*$|^[A-Z]{2,}\w*$")
WRITER_FOOTER = ("\n\n---\nWrite your final answer, and nothing else, to the file answer.md in the current "
                 "folder. Do not read or write any other folder than the ones named above.\n")
JUDGE_FOOTER = ("\n\n---\nWrite only this JSON to the file verdict.json in the current folder:\n"
                '{"winner": "A" | "B" | "tie", "correct": {"A": true | false, "B": true | false}, '
                '"reason": "<one sentence>"}\n')
LEAK_PROMPT = """You check a blind test for leaks. A leak is an example, case or scenario in the skill files that
is the same situation as one of the tasks, even when it is written with other words.

Tasks (read each file):
{tasks}

Skill files (read every file under each folder):
{folders}

Write only this JSON to the file leak.json in the current folder:
{{"leak": true | false, "items": [{{"task": "<task id>", "file": "<skill file>", "why": "<one sentence>"}}]}}
"""


class Refused(Exception):
    """A check that stops the tool: printed, exit code 1 (or 2 when .usage)."""

    def __init__(self, message, usage=False):
        Exception.__init__(self, message)
        self.usage = usage


# ---------------------------------------------------------------- definition

def read_text(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def load(path):
    """The test definition with absolute paths and defaults; raises Refused (usage) on a bad file."""
    path = os.path.abspath(path)
    base = os.path.dirname(path)
    try:
        data = json.loads(read_text(path))
    except (OSError, ValueError) as exc:
        raise Refused("%s: not a readable JSON file (%s)" % (os.path.basename(path), exc.__class__.__name__), True)
    errors = []
    if not isinstance(data, dict):
        raise Refused("top level must be an object", True)
    keys = set(data)
    if not TOP_KEYS <= keys or keys - TOP_KEYS - OPTIONAL_TOP:
        raise Refused("keys must be %s + optional %s (got %s)" % (sorted(TOP_KEYS), sorted(OPTIONAL_TOP),
                                                                  sorted(keys)), True)
    versions = data["versions"]
    if not isinstance(versions, dict) or set(versions) != set(SIDES):
        errors.append("versions must have exactly the keys base and candidate")
        versions = {}
    cfg = {"file": path, "name": data.get("name", os.path.splitext(os.path.basename(path))[0]), "versions": {}}
    for side in SIDES:
        if side in versions:
            folder = os.path.normpath(os.path.join(base, versions[side]))
            if not os.path.isdir(folder):
                errors.append("versions.%s: folder not found" % side)
            cfg["versions"][side] = folder
    if cfg["versions"].get("base") and cfg["versions"].get("base") == cfg["versions"].get("candidate"):
        errors.append("versions: base and candidate are the same folder")
    tasks, seen = [], set()
    if not isinstance(data["tasks"], list) or not data["tasks"]:
        errors.append("tasks must be a non-empty list")
    else:
        for i, task in enumerate(data["tasks"], 1):
            if not isinstance(task, dict) or not {"id", "file"} <= set(task) or set(task) - {"id", "file", "trap"}:
                errors.append("task %d: keys must be id, file + optional trap" % i)
                continue
            if not re.match(r"^[A-Za-z0-9_-]+$", str(task["id"])) or task["id"] in seen:
                errors.append("task %d: id must be unique letters, digits, _ or -" % i)
                continue
            seen.add(task["id"])
            tfile = os.path.normpath(os.path.join(base, task["file"]))
            if not os.path.isfile(tfile):
                errors.append("task %s: file not found" % task["id"])
                continue
            tasks.append({"id": task["id"], "file": tfile, "trap": task.get("trap") is True,
                          "text": read_text(tfile)})
    cfg["tasks"] = tasks
    for key in ("writer_prompt", "judge_prompt"):
        tfile = os.path.normpath(os.path.join(base, data[key]))
        if not os.path.isfile(tfile):
            errors.append("%s: file not found" % key)
            cfg[key] = ""
        else:
            cfg[key] = read_text(tfile)
    if cfg["writer_prompt"] and "{task}" not in cfg["writer_prompt"] or cfg["writer_prompt"] and \
            "{skill_dir}" not in cfg["writer_prompt"]:
        errors.append("writer_prompt must contain {task} and {skill_dir}")
    for mark in ("{task}", "{answer_a}", "{answer_b}"):
        if cfg["judge_prompt"] and mark not in cfg["judge_prompt"]:
            errors.append("judge_prompt must contain %s" % mark)
    terms = data.get("blind_terms", [])
    if not isinstance(terms, list) or not all(isinstance(t, str) and t.strip() for t in terms):
        errors.append("blind_terms must be a list of non-empty strings")
        terms = []
    cfg["blind_terms"] = sorted(set(t.strip() for t in terms) | auto_terms(cfg["versions"]), key=str.lower)
    cfg["tokens"] = dict(DEFAULT_TOKENS, **data.get("tokens", {}))
    cfg["leak"] = dict(DEFAULT_LEAK, **data.get("leak", {}))
    cfg["thresholds"] = dict(DEFAULT_THRESHOLDS, **data.get("thresholds", {}))
    if set(cfg["thresholds"]) - set(DEFAULT_THRESHOLDS):
        errors.append("thresholds: unknown key(s) %s" % sorted(set(cfg["thresholds"]) - set(DEFAULT_THRESHOLDS)))
    cfg["levels"] = {}
    overrides = data.get("levels", {})
    for name, level in LEVELS.items():
        extra = overrides.get(name, {})
        if set(extra) - {"runs", "aa", "model"}:
            errors.append("levels.%s: only runs, aa and model can be changed" % name)
        cfg["levels"][name] = dict(level, **extra)
        if cfg["levels"][name]["runs"] < 1 or cfg["levels"][name]["aa"] < 0:
            errors.append("levels.%s: runs must be >= 1 and aa >= 0" % name)
    if set(overrides) - set(LEVELS):
        errors.append("levels: unknown level(s) %s" % sorted(set(overrides) - set(LEVELS)))
    aa_tasks = data.get("aa_tasks")
    ids = [t["id"] for t in tasks]
    if aa_tasks is not None and (not isinstance(aa_tasks, list) or set(aa_tasks) - set(ids)):
        errors.append("aa_tasks must list task ids")
        aa_tasks = None
    cfg["aa_tasks"] = aa_tasks if aa_tasks is not None else ids
    if errors:
        raise Refused("\n".join("ERROR " + e for e in errors), True)
    return cfg


def auto_terms(versions):
    """Words that name a version: its folder name and the folder name above it (often the version number),
    when they differ between the two versions (a name both share tells nothing)."""
    parts = [{os.path.basename(f), os.path.basename(os.path.dirname(f))} for f in versions.values()]
    if len(parts) != 2:
        return set()
    return {p for p in parts[0] ^ parts[1] if len(p) >= 3}


# ---------------------------------------------------------------- leak checks

def norm_words(text):
    return [w.lower() for w in WORD.findall(text)]


def ngrams(words, n):
    return {" ".join(words[i:i + n]) for i in range(len(words) - n + 1)}


def ja_grams(text, n):
    out = set()
    for run in JA_RUN.findall(text):
        out |= {run[i:i + n] for i in range(len(run) - n + 1)}
    return out


def terms_of(text):
    return {w for w in WORD.findall(text) if TERM.match(w)}


def skill_files(folder):
    """[(relative path, text)] of the text files of a skill folder."""
    out = []
    for top, dirs, files in os.walk(folder):
        dirs.sort()
        for name in sorted(files):
            if name.lower().endswith(TEXT_EXT):
                path = os.path.join(top, name)
                try:
                    out.append((os.path.relpath(path, folder).replace(os.sep, "/"), read_text(path)))
                except (OSError, UnicodeDecodeError):
                    out.append((os.path.relpath(path, folder).replace(os.sep, "/"), ""))
    return out


def leak_scan(task_text, files, leak):
    """[(file, kind, count)] of verbatim overlaps between one task and the skill files (layer 1)."""
    words = norm_words(task_text)
    t_ngrams = ngrams(words, leak["ngram_words"])
    t_ja = ja_grams(task_text, leak["ja_chars"])
    t_terms = terms_of(task_text)
    hits = []
    for rel, text in files:
        n = len(t_ngrams & ngrams(norm_words(text), leak["ngram_words"]))
        if n:
            hits.append((rel, "%d-word phrases" % leak["ngram_words"], n))
        j = len(t_ja & ja_grams(text, leak["ja_chars"]))
        if j:
            hits.append((rel, "%d-character Japanese runs" % leak["ja_chars"], j))
        s = len(t_terms & terms_of(text))
        if s >= leak["min_shared_terms"]:
            hits.append((rel, "shared numbers / codes / names", s))
    return hits


def task_leaks(cfg):
    """{task id: [(side, file, kind, count)]} of layer 1 over both versions."""
    out = {}
    files = {side: skill_files(cfg["versions"][side]) for side in SIDES}
    for task in cfg["tasks"]:
        for side in SIDES:
            for rel, kind, n in leak_scan(task["text"], files[side], cfg["leak"]):
                out.setdefault(task["id"], []).append((side, rel, kind, n))
    return out


def term_hits(text, terms):
    """Indexes (1-based) of the blind terms found in text, as whole words, case ignored."""
    found = []
    for i, term in enumerate(terms, 1):
        if re.search(r"(?<!\w)%s(?!\w)" % re.escape(term), text, re.IGNORECASE):
            found.append(i)
    return found


def blinding_errors(cfg):
    """The tasks and the judge prompt must not name a version (the writer prompt names its skill folder)."""
    errors = []
    for task in cfg["tasks"]:
        hits = term_hits(task["text"], cfg["blind_terms"])
        if hits:
            errors.append("task %s names a version (blind term #%s)" % (task["id"], ",".join(map(str, hits))))
    hits = term_hits(cfg["judge_prompt"], cfg["blind_terms"])
    if hits:
        errors.append("judge_prompt names a version (blind term #%s)" % ",".join(map(str, hits)))
    return errors


# ---------------------------------------------------------------- plan and level

def plan(cfg, level):
    """Counts of one level: writers, judges, leak check, sub-agents, tokens."""
    lv = cfg["levels"][level]
    tasks, runs = len(cfg["tasks"]), lv["runs"]
    aa = min(lv["aa"], len(cfg["aa_tasks"]))
    extra = aa if runs < 2 else 0          # with one run an A-A pair needs one more candidate answer
    writers = tasks * runs * 2 + extra
    judges = tasks * runs + aa
    agents = writers + judges + 1
    tokens = (writers * cfg["tokens"]["writer"] + judges * cfg["tokens"]["judge"] + cfg["tokens"]["leak_check"])
    return {"level": level, "model": lv["model"], "runs": runs, "aa": aa, "tasks": tasks, "writers": writers,
            "judges": judges, "leak_check": 1, "agents": agents, "tokens": tokens, "note": lv["note"]}


def warning(cfg, level):
    p = plan(cfg, level)
    return ("WARNING tokens: level %s%s - %d sub-agent(s) of model %s (%d writer, %d judge, 1 leak check); "
            "%d task(s) x %d round(s) per version + %d A-A control pair(s); about %s tokens "
            "(estimate: %s per writer, %s per judge). %s." % (
                level, " (suggested)" if level == DEFAULT_LEVEL else "", p["agents"], p["model"], p["writers"],
                p["judges"], p["tasks"], p["runs"], p["aa"], "{:,}".format(p["tokens"]),
                "{:,}".format(cfg["tokens"]["writer"]), "{:,}".format(cfg["tokens"]["judge"]), p["note"]))


def choose_level(cfg, level, yes, ask=None):
    """The level to run, or Refused. A level comes from --level (then --yes or a typed 'yes') or from a typed
    answer at a terminal; nothing is ever chosen for the user, an empty or unknown answer stops."""
    if level is not None and level not in LEVELS:
        raise Refused("unknown --level %r (choose %s)" % (level, ", ".join(LEVELS)), True)
    if level is None:
        for name in LEVELS:
            print(warning(cfg, name))
        if ask is None:
            raise Refused("no level chosen: add --level %s (suggested %s); nothing was run"
                          % ("|".join(LEVELS), DEFAULT_LEVEL), True)
        answer = (ask("Type a level to start (%s; suggested %s), Enter stops: "
                      % (" / ".join(LEVELS), DEFAULT_LEVEL)) or "").strip().lower()
        if answer not in LEVELS:
            raise Refused("no level chosen; nothing was run", True)
        return answer
    print(warning(cfg, level))
    if yes:
        return level
    if ask is None:
        raise Refused("this run spends tokens: add --yes after reading the warning; nothing was run", True)
    if (ask("Type yes to start level %s, Enter stops: " % level) or "").strip().lower() != "yes":
        raise Refused("not confirmed; nothing was run", True)
    return level


def terminal_ask():
    """input() at a terminal (an end of input counts as Enter), else None: no one can answer."""
    if sys.stdin is None or not sys.stdin.isatty():
        return None

    def ask(question):
        try:
            return input(question)
        except EOFError:
            return ""
    return ask


# ---------------------------------------------------------------- pairing and tally

def pairs(cfg, level):
    """[{pair, task, round, kind, A, B}] where A / B are answer keys (side, task, round).
    Candidate is A when (task number + round) is even: fixed, alternating, half of the pairs each way.
    A-A pairs: candidate round 1 against candidate round 2 (or an extra candidate answer when runs is 1)."""
    lv = cfg["levels"][level]
    out = []
    for n, task in enumerate(cfg["tasks"], 1):
        for k in range(1, lv["runs"] + 1):
            cand, base = ("candidate", task["id"], str(k)), ("base", task["id"], str(k))
            a, b = (cand, base) if (n + k) % 2 == 0 else (base, cand)
            out.append({"pair": "P%02d-%d" % (n, k), "task": task["id"], "round": k, "kind": "ab", "A": a, "B": b})
    aa = min(lv["aa"], len(cfg["aa_tasks"]))
    for n, tid in enumerate(cfg["aa_tasks"][:aa], 1):
        second = "2" if lv["runs"] >= 2 else "aa"
        first, other = ("candidate", tid, "1"), ("candidate", tid, second)
        a, b = (first, other) if n % 2 else (other, first)
        out.append({"pair": "AA%02d" % n, "task": tid, "round": 0, "kind": "aa", "A": a, "B": b})
    return out


def answers_needed(pair_list):
    seen, out = set(), []
    for p in pair_list:
        for key in (p["A"], p["B"]):
            if key not in seen:
                seen.add(key)
                out.append(key)
    return out


def answer_path(out, key):
    side, tid, rnd = key
    return os.path.join(out, "answers", side, "%s-%s.md" % (tid, rnd))


def answer_leaks(out, keys, terms):
    """Answers that name a version or show their source: [(answer file, term indexes)] (layer 2 of blinding)."""
    found = []
    for key in keys:
        path = answer_path(out, key)
        hits = term_hits(read_text(path), terms) if os.path.isfile(path) else []
        if hits:
            found.append((os.path.relpath(path, out).replace(os.sep, "/"), hits))
    return found


def read_verdict(path):
    """{"winner": A|B|tie, "correct": {...}} or None when missing or not valid."""
    try:
        data = json.loads(read_text(path))
    except (OSError, ValueError):
        return None
    if not isinstance(data, dict) or data.get("winner") not in ("A", "B", "tie"):
        return None
    correct = data.get("correct") if isinstance(data.get("correct"), dict) else {}
    return {"winner": data["winner"], "correct": correct}


def tally(cfg, level, verdicts, pair_list):
    """Majority per task, A-A noise and the thresholds. verdicts: {pair id: verdict or None}.
    Returns (verdict PASS|FAIL, lines)."""
    lv = cfg["levels"][level]
    th = cfg["thresholds"]
    lines, failures = [], []
    per_task = {t["id"]: {"candidate": 0, "base": 0, "tie": 0} for t in cfg["tasks"]}
    wrong = []
    missing = [p["pair"] for p in pair_list if verdicts.get(p["pair"]) is None]
    aa_decisive = 0
    for p in pair_list:
        v = verdicts.get(p["pair"])
        if v is None:
            continue
        if p["kind"] == "aa":
            aa_decisive += 1 if v["winner"] != "tie" else 0
            continue
        winner = "tie" if v["winner"] == "tie" else p[v["winner"]][0]
        per_task[p["task"]][winner] += 1
        for slot in ("A", "B"):
            if v["correct"].get(slot) is False:
                wrong.append((p["pair"], p[slot][0]))
    wins = losses = 0
    for task in cfg["tasks"]:
        c = per_task[task["id"]]
        if c["candidate"] * 2 > lv["runs"]:
            result = "candidate"
            wins += 1
        elif c["base"] * 2 > lv["runs"]:
            result = "base"
            losses += 1
            if task["trap"] and not th["allow_trap_loss"]:
                failures.append("trap task %s lost" % task["id"])
        else:
            result = "tie"
        lines.append("%-12s %s %d-%d-%d (candidate-base-tie) -> %s" % (
            task["id"], "trap" if task["trap"] else "    ", c["candidate"], c["base"], c["tie"], result))
    min_wins = th["min_wins"] if th["min_wins"] is not None else len(cfg["tasks"]) // 2 + 1
    if wins < min_wins:
        failures.append("candidate wins %d task(s), minimum %d" % (wins, min_wins))
    cand_wrong = [w for w in wrong if w[1] == "candidate"]
    if cand_wrong and not th["allow_correctness_fail"]:
        failures.append("candidate answer judged not correct in %s" % ", ".join(sorted(w[0] for w in cand_wrong)))
    aa_total = len([p for p in pair_list if p["kind"] == "aa"])
    lines.append("A-A control: %d of %d pair(s) decisive (same version on both sides: a winner there is noise)"
                 % (aa_decisive, aa_total))
    if th["max_aa_decisive"] is not None and aa_decisive > th["max_aa_decisive"]:
        failures.append("A-A control: %d decisive, maximum %d (the judge is not stable)"
                        % (aa_decisive, th["max_aa_decisive"]))
    if missing:
        failures.append("%d pair(s) without a valid verdict: %s (run again: existing files are kept)"
                        % (len(missing), ", ".join(missing)))
    for f in failures:
        lines.append("FAIL " + f)
    verdict = "FAIL" if failures else "PASS"
    lines.append("blind: %s level %s, candidate %d win(s) / %d loss(es) / %d task(s)%s" % (
        verdict, level, wins, losses, len(cfg["tasks"]),
        "; %s" % lv["note"] if level == "minimal" else ""))
    return verdict, lines


# ---------------------------------------------------------------- sub-agents

def find_claude():
    return shutil.which("claude")


def claude_argv(prompt, model, read_dirs, claude="claude"):
    argv = [claude, "-p", prompt, "--model", model, "--permission-mode", "acceptEdits",
            "--allowedTools", "Read,Write,Glob,Grep", "--output-format", "text"]
    for folder in read_dirs:
        argv += ["--add-dir", folder]
    return argv


def run_claude(argv, cwd, timeout):
    """Exit code of one clean-context claude run (output is not kept: results come from files). Replaced in tests."""
    proc = subprocess.run(argv, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=timeout)
    return proc.returncode


def agent(prompt_text, result_name, model, read_dirs, claude, timeout, target):
    """One sub-agent in a new empty folder: prompt.md in, result_name out, copied to target. True when written."""
    work = tempfile.mkdtemp(prefix="blind-")
    try:
        with open(os.path.join(work, "prompt.md"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write(prompt_text)
        try:
            run_claude(claude_argv("Read prompt.md in the current folder and follow it.", model, read_dirs, claude),
                       work, timeout)
        except subprocess.TimeoutExpired:
            pass
        result = os.path.join(work, result_name)
        if not os.path.isfile(result):
            return False
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(result, target)
        return True
    finally:
        shutil.rmtree(work, ignore_errors=True)


def fill(template, values):
    for key, value in values.items():
        template = template.replace("{%s}" % key, value)
    return template


def inside(path, folder):
    path, folder = os.path.normcase(os.path.realpath(path)), os.path.normcase(os.path.realpath(folder))
    return path == folder or path.startswith(folder + os.sep)


def cmd_run(cfg, args, ask):
    level = choose_level(cfg, args.level, args.yes, ask)
    if not args.out:
        raise Refused("--out <folder> is required", True)
    out = os.path.abspath(args.out)
    for side in SIDES:
        if inside(out, cfg["versions"][side]) or inside(cfg["versions"][side], out):
            raise Refused("--out must be outside both version folders", True)
    errors = blinding_errors(cfg)
    leaks = task_leaks(cfg)
    if errors or leaks:
        report_checks(errors, leaks)
        raise Refused("leak or blinding check failed; nothing was run")
    claude = find_claude()
    if not claude:
        raise Refused("claude not found on PATH", True)
    lv = cfg["levels"][level]
    os.makedirs(out, exist_ok=True)
    pair_list = pairs(cfg, level)
    key_file = os.path.join(out, "key.json")
    with open(key_file, "w", encoding="utf-8", newline="\n") as handle:
        json.dump({"tool": "blind_eval", "version": VERSION, "level": level, "pairs": pair_list}, handle, indent=1)
    # layer 2 of the task leak check: one sub-agent compares situations, not words
    leak_file = os.path.join(out, "leak.json")
    if not os.path.isfile(leak_file):
        prompt = LEAK_PROMPT.format(tasks="\n".join("- %s: %s" % (t["id"], t["file"]) for t in cfg["tasks"]),
                                    folders="\n".join("- %s" % cfg["versions"][s] for s in SIDES))
        task_dirs = sorted({os.path.dirname(t["file"]) for t in cfg["tasks"]})
        agent(prompt, "leak.json", lv["model"], task_dirs + [cfg["versions"][s] for s in SIDES], claude,
              args.timeout, leak_file)
    try:
        leak = json.loads(read_text(leak_file))
    except (OSError, ValueError):
        leak = None
    if not isinstance(leak, dict) or leak.get("leak") is not False:
        raise Refused("leak check layer 2: %s; see leak.json, fix the tasks and delete leak.json"
                      % ("no valid result" if not isinstance(leak, dict) else "the sub-agent found a leak"))
    tasks = {t["id"]: t for t in cfg["tasks"]}
    keys = answers_needed(pair_list)
    for n, key in enumerate(keys, 1):
        target = answer_path(out, key)
        if os.path.isfile(target):
            continue
        side, tid, _rnd = key
        prompt = fill(cfg["writer_prompt"], {"task": tasks[tid]["text"], "skill_dir": cfg["versions"][side]})
        ok = agent(prompt + WRITER_FOOTER, "answer.md", lv["model"], [cfg["versions"][side]], claude,
                   args.timeout, target)
        print("[writer %d/%d] %s %s" % (n, len(keys), "-".join(key), "ok" if ok else "no answer"))
    leaked = answer_leaks(out, keys, cfg["blind_terms"])
    if leaked:
        for rel, hits in leaked:
            print("ANSWER-LEAK %s names a version (blind term #%s)" % (rel, ",".join(map(str, hits))))
        raise Refused("an answer shows its source; fix the writer prompt, delete those answers and run again")
    verdicts = {}
    for n, p in enumerate(pair_list, 1):
        target = os.path.join(out, "verdicts", "%s.json" % p["pair"])
        if not os.path.isfile(target):
            a, b = answer_path(out, p["A"]), answer_path(out, p["B"])
            if os.path.isfile(a) and os.path.isfile(b):
                prompt = fill(cfg["judge_prompt"], {"task": tasks[p["task"]]["text"], "answer_a": read_text(a),
                                                    "answer_b": read_text(b)})
                agent(prompt + JUDGE_FOOTER, "verdict.json", lv["model"], [], claude, args.timeout, target)
        verdicts[p["pair"]] = read_verdict(target)
        print("[judge %d/%d] %s %s" % (n, len(pair_list), p["pair"],
                                       verdicts[p["pair"]]["winner"] if verdicts[p["pair"]] else "no verdict"))
    verdict, lines = tally(cfg, level, verdicts, pair_list)
    for line in lines:
        print(line)
    return 0 if verdict == "PASS" else 1


def cmd_tally(cfg, args):
    if args.level not in LEVELS:
        raise Refused("tally needs --level %s (the level of the run)" % "|".join(LEVELS), True)
    if not args.out:
        raise Refused("--out <folder> is required", True)
    out = os.path.abspath(args.out)
    try:
        key = json.loads(read_text(os.path.join(out, "key.json")))
    except (OSError, ValueError):
        raise Refused("cannot read key.json in --out", True)
    if key.get("level") != args.level:
        raise Refused("--out was run at level %s, not %s" % (key.get("level"), args.level), True)
    pair_list = key["pairs"]
    for p in pair_list:
        p["A"], p["B"] = tuple(p["A"]), tuple(p["B"])
    verdicts = {p["pair"]: read_verdict(os.path.join(out, "verdicts", "%s.json" % p["pair"])) for p in pair_list}
    verdict, lines = tally(cfg, args.level, verdicts, pair_list)
    for line in lines:
        print(line)
    return 0 if verdict == "PASS" else 1


def report_checks(errors, leaks):
    for e in errors:
        print("BLINDING " + e)
    for tid in sorted(leaks):
        for side, rel, kind, n in leaks[tid]:
            print("LEAK task %s: %s %s, %d %s" % (tid, side, rel, n, kind))


def main(argv=None, ask="terminal"):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="blind comparison of two versions of a skill")
    parser.add_argument("command", choices=["validate", "plan", "run", "tally"])
    parser.add_argument("config", help="test definition (JSON)")
    parser.add_argument("--level", default=None, help="|".join(LEVELS))
    parser.add_argument("--out")
    parser.add_argument("--yes", action="store_true")
    parser.add_argument("--timeout", type=int, default=600)
    args = parser.parse_args(argv)
    try:
        cfg = load(args.config)
        if args.command == "validate":
            errors, leaks = blinding_errors(cfg), task_leaks(cfg)
            report_checks(errors, leaks)
            print("validate: %s (%d task(s), %d blinding error(s), %d task(s) with a leak)" % (
                "OK" if not errors and not leaks else "FAIL", len(cfg["tasks"]), len(errors), len(leaks)))
            return 1 if errors or leaks else 0
        if args.command == "plan":
            if args.level is not None and args.level not in LEVELS:
                raise Refused("unknown --level %r" % args.level, True)
            for name in ([args.level] if args.level else LEVELS):
                print(warning(cfg, name))
            print("plan: nothing was run; 'run' needs --level and --yes")
            return 0
        if args.command == "run":
            return cmd_run(cfg, args, terminal_ask() if ask == "terminal" else ask)
        return cmd_tally(cfg, args)
    except Refused as exc:
        print("blind_eval: %s" % exc, file=sys.stderr)
        return 2 if exc.usage else 1


if __name__ == "__main__":
    sys.exit(main())
