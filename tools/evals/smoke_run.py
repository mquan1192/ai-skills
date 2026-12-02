#!/usr/bin/env python3
"""smoke_run.py - smoke test of one plugin set (tools/evals/smoke-configs.json) in a new empty project, frame S-0.

Usage:
  python -I -B tools/evals/smoke_run.py --config <name> [--root <repo>] [--solo-terms <file>] [--keep]
  python -I -B tools/evals/smoke_run.py --config <name> --keep-installed    stop before S0-7: the project stays
        installed, the files of the Claude checks are created in it, and the Claude steps are printed with it
  python -I -B tools/evals/smoke_run.py --config <name> --print-claude      the Claude steps only, runs nothing
  python -I -B tools/evals/smoke_run.py --all [...]                         the 7 sets one after another
Offline steps (no Claude, no network):
  S0-1  a new empty folder in the system temp folder, never inside the repository
  S0-2  git init (skipped with a reason when git is missing)
  S0-3  each plugin with "setup" in plugins/<p>/tests/smoke/smoke.json: setup/install.py dry run (no file added,
        removed or changed: names and SHA-256 of every file compared), then --apply (exit 0)
  S0-5  no solo-mode word in a file name, or in a text file a person or the model reads (.md .txt .json .yml
        .yaml .toml, no extension; scripts are code and are not scanned; UTF-16 is decoded; a file that cannot be
        read is counted and named), whole words, case-sensitive; the words come from --solo-terms or
        $AI_SKILLS_SOLO_TERMS (one per line, kept outside the repository; hits print term#n only); no list -> SKIP
  S0-6  no skill name twice in the set
  PRE   tools/evals/preload_measure.py on the set, hooks run inside the project
  S0-7  --uninstall --apply in reverse order: only .git, the installers' backups (<state folder>/backup/, kept so
        that an uninstall can be undone) and the "keep_after_uninstall" paths are left (not run with
        --keep-installed)
Claude steps (S0-4 and the plugin checks "claude_checks" of smoke.json) are printed as commands for a person to
run and judge; this script never starts Claude.
Exit code: 0 = every offline step ok or skipped, 1 = a step failed, 2 = usage error.
"""
import argparse
import fnmatch
import hashlib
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
sys.path.insert(0, HERE)
import repo_lib  # noqa: E402
import preload_measure  # noqa: E402


def load_configs(root):
    return {c["name"]: c["plugins"] for c in repo_lib.read_json(os.path.join(root, "tools", "evals", "smoke-configs.json"))["configs"]}


def load_spec(folder):
    path = os.path.join(folder, "tests", "smoke", "smoke.json")
    return repo_lib.read_json(path) if os.path.isfile(path) else {}


def project_files(target):
    return [p for p in repo_lib.walk_files(target)]


def snapshot(target):
    """{relative path: SHA-256 of the content} of every file of the project."""
    result = {}
    for rel in project_files(target):
        digest = hashlib.sha256()
        with open(os.path.join(target, rel), "rb") as handle:
            for block in iter(lambda: handle.read(65536), b""):
                digest.update(block)
        result[rel] = digest.hexdigest()
    return result


def changed(before, after):
    """(added, removed, changed) file counts between two snapshots."""
    added = len([p for p in after if p not in before])
    removed = len([p for p in before if p not in after])
    edited = len([p for p in after if p in before and after[p] != before[p]])
    return added, removed, edited


def read_project_text(path):
    """Text of a project file: UTF-8 (BOM ok) or UTF-16 with a BOM; None when it cannot be read."""
    with open(path, "rb") as handle:
        data = handle.read()
    if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return data.decode("utf-16", errors="replace")
    try:
        return data.decode("utf-8-sig")
    except UnicodeDecodeError:
        return None


def read_terms(path):
    terms = []
    for line in repo_lib.read_text(path).splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            terms.append(line)
    return terms


TEXT_EXT = (".md", ".txt", ".json", ".yml", ".yaml", ".toml", "")


def scan_solo(target, terms, unread=None):
    """[(path, line, label)] of whole-word, case-sensitive hits in every file name and in text files.
    Text files that cannot be read are added to the list `unread` (when given)."""
    rxs = [(i + 1, re.compile(r"(?<![\w-])" + re.escape(t) + r"(?![\w-])")) for i, t in enumerate(terms)]
    hits = []
    for rel in project_files(target):
        for n, rx in rxs:
            if rx.search(rel):
                hits.append((rel, 0, "term#%d" % n))
        if os.path.splitext(rel)[1].lower() not in TEXT_EXT:
            continue
        try:
            text = read_project_text(os.path.join(target, rel))
        except OSError:
            text = None
        if text is None:
            if unread is not None:
                unread.append(rel)
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            for n, rx in rxs:
                if rx.search(line):
                    hits.append((rel, lineno, "term#%d" % n))
    return hits


def mask(text, terms):
    for i, t in enumerate(terms):
        text = re.sub(re.escape(t), "term#%d" % (i + 1), text)
    return text


def run_installer(folder, target, extra):
    argv = [sys.executable, "-I", "-B", os.path.join(folder, "setup", "install.py"), "--target", target] + list(extra)
    proc = subprocess.run(argv, cwd=target, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=300)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def tail(text, n=3):
    return " | ".join(text.strip().splitlines()[-n:])


def claude_steps(root, names, project=None):
    """The Claude steps as text. They must run in an INSTALLED project (--keep-installed), never in a project
    after S0-7; with `project` every command starts with a cd into it."""
    folders = [os.path.join(root, "plugins", n) for n in names]
    plugin_args = " ".join('--plugin-dir "%s"' % f for f in folders)
    where = ('cd "%s" && ' % project) if project else "(in the project kept by --keep-installed) "
    lines = []
    for name, folder in zip(names, folders):
        for check in load_spec(folder).get("claude_checks", []):
            files = check.get("files") or {}
            made = [f for f in sorted(files) if not settings_file(f)]
            just_before = [f for f in sorted(files) if settings_file(f)]
            prep = []
            if made:
                prep.append("  check files%s: %s" % (" (created by --keep-installed)" if project else
                                                     " (create first; content in smoke.json)", ", ".join(made)))
            for f in just_before:
                prep.append("  create just before this step, remove after it (changes the other steps): %s = %s"
                            % (f, json.dumps(files[f])))
            prep = "\n".join(prep)
            lines.append("%s %s\n  %sclaude -p \"%s\" %s\n  expect: %s%s" % (
                name, check["id"], where, check["prompt"].replace('"', '\\"'), plugin_args, check["expect"],
                "\n" + prep if prep else ""))
    return lines


def settings_file(rel):
    """A dot file or folder at the top of the project (for example a plugin settings file)."""
    return rel.split("/", 1)[0].startswith(".")


def write_check_files(target, names, root):
    """Create the files listed by the Claude checks ("files": {path: text}) in the project; returns their paths."""
    made = []
    for name in names:
        for check in load_spec(os.path.join(root, "plugins", name)).get("claude_checks", []):
            for rel, text in sorted((check.get("files") or {}).items()):
                if settings_file(rel):
                    continue  # a settings file changes every later step: created by hand just before its step
                path = os.path.join(target, *rel.split("/"))
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8", newline="\n") as handle:
                    handle.write(text)
                made.append(rel)
    return made


def smoke(root, config, names, terms, keep, keep_installed=False):
    results = []

    def step(sid, ok, text):
        mark = "ok  " if ok is True else ("SKIP" if ok is None else "FAIL")
        results.append(ok)
        print("[%s] %s %s" % (mark, sid, text))

    folders = [(n, os.path.join(root, "plugins", n)) for n in names]
    missing = [n for n, f in folders if not os.path.isdir(f)]
    if missing:
        step("S0-1", False, "plugin folder missing: " + ", ".join(missing))
        return False
    target = tempfile.mkdtemp(prefix="smoke-%s-" % re.sub(r"[^\w-]", "-", config))
    top = os.path.normcase(os.path.realpath(root))
    try:
        inside = os.path.normcase(os.path.realpath(target)).startswith(top + os.sep)
        step("S0-1", not inside, "new empty project folder" + (" INSIDE the repository" if inside else ""))
        if inside:
            return False
        if shutil.which("git"):
            proc = subprocess.run(["git", "init", "-q"], cwd=target, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            step("S0-2", proc.returncode == 0, "git init")
        else:
            step("S0-2", None, "git not found")
        installed = []
        for name, folder in folders:
            spec = load_spec(folder)
            setup = spec.get("setup")
            if not setup:
                step("S0-3", None, "%s: no project setup (plugin install only)" % name)
                continue
            before = snapshot(target)
            code, out = run_installer(folder, target, setup.get("args", []))
            after = snapshot(target)
            diff = changed(before, after)
            step("S0-3", code == 0 and before == after, "%s: dry run exit %s, %s" % (
                name, code, "nothing written" if before == after else
                "WROTE: %d added, %d removed, %d changed" % diff))
            code, out = run_installer(folder, target, list(setup.get("args", [])) + ["--apply"])
            step("S0-3", code == 0, "%s: --apply exit %s%s" % (name, code, "" if code == 0 else ": " + mask(tail(out), terms or [])))
            if code == 0:
                installed.append((name, folder, spec))
        if terms is None:
            step("S0-5", None, "no solo word list (--solo-terms or AI_SKILLS_SOLO_TERMS)")
        else:
            unread = []
            hits = scan_solo(target, terms, unread)
            for rel, lineno, label in hits[:20]:
                print("    %s:%d: %s" % (mask(rel, terms), lineno, label))
            for rel in unread[:20]:
                print("    not readable as text, check by hand: %s" % mask(rel, terms))
            step("S0-5", not hits, "%d solo-mode word hit(s) in %d file(s)%s" % (
                len(hits), len(project_files(target)), (", %d not readable" % len(unread)) if unread else ""))
        seen, twice = {}, []
        for name, folder in folders:
            for skill, _f in repo_lib.skill_dirs(folder):
                if skill in seen:
                    twice.append("%s (%s, %s)" % (skill, seen[skill], name))
                seen[skill] = name
        step("S0-6", not twice, "skill names unique" if not twice else "twice: " + ", ".join(twice))
        argv = ["--root", root, "--project", target] + sum((["--plugin-dir", f] for _n, f in folders), [])
        print("    preload_measure " + config)
        code = preload_measure.main(argv)
        step("PRE", code == 0, "preload_measure exit %d" % code)
        if keep_installed:
            made = write_check_files(target, names, root)
            step("S0-7", None, "not run: project kept installed for the Claude steps (%d check file(s) created)"
                 % len(made))
            for line in claude_steps(root, names, target):
                print(line)
            return finish(results, config)
        for name, folder, spec in reversed(installed):
            code, out = run_installer(folder, target, list(spec["setup"].get("args", [])) + ["--uninstall", "--apply"])
            step("S0-7", code == 0, "%s: --uninstall --apply exit %s" % (name, code))
        keep_globs = sum((spec.get("keep_after_uninstall", []) for _n, _f, spec in installed), []) + ["*/backup/*"]
        left = [p for p in project_files(target) if not any(fnmatch.fnmatch(p, g) for g in keep_globs)]
        if installed:
            step("S0-7", not left, "project back to empty" if not left else "%d file(s) left: %s" % (
                len(left), ", ".join(mask(p, terms or []) for p in left[:5])))
    finally:
        if keep or keep_installed:
            print("    kept%s: %s" % (" (installed)" if keep_installed else " (after uninstall)", target))
        else:
            shutil.rmtree(target, ignore_errors=True)
    return finish(results, config)


def finish(results, config):
    ok = all(r is not False for r in results)
    print("smoke %s: %s" % (config, "OK" if ok else "FAIL"))
    return ok


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="smoke test of a plugin set, frame S-0")
    parser.add_argument("--root", default=None)
    parser.add_argument("--config")
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--solo-terms", default=os.environ.get("AI_SKILLS_SOLO_TERMS"))
    parser.add_argument("--print-claude", action="store_true")
    parser.add_argument("--keep", action="store_true", help="keep the project after S0-7 (uninstalled)")
    parser.add_argument("--keep-installed", action="store_true",
                        help="stop before S0-7, keep the installed project and print the Claude steps for it")
    args = parser.parse_args(argv)
    root = repo_lib.repo_root(args.root)
    configs = load_configs(root)
    if args.all == bool(args.config):
        print("smoke_run: give --config <name> or --all (sets: %s)" % ", ".join(configs), file=sys.stderr)
        return 2
    chosen = list(configs) if args.all else [args.config]
    for name in chosen:
        if name not in configs:
            print("smoke_run: unknown set %r" % name, file=sys.stderr)
            return 2
    if args.print_claude:
        for name in chosen:
            print("== %s" % name)
            for line in claude_steps(root, configs[name]):
                print(line)
        return 0
    terms = None
    if args.solo_terms:
        if not os.path.isfile(args.solo_terms):
            print("smoke_run: solo word list not found", file=sys.stderr)
            return 2
        terms = read_terms(args.solo_terms)
    if args.keep and args.keep_installed:
        print("smoke_run: give --keep or --keep-installed, not both", file=sys.stderr)
        return 2
    failed = [name for name in chosen if not smoke(root, name, configs[name], terms, args.keep, args.keep_installed)]
    if len(chosen) > 1:
        print("smoke_run: %d set(s), %d failed%s" % (len(chosen), len(failed), (": " + ", ".join(failed)) if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
