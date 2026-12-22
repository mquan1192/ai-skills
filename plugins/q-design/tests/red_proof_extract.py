"""Red proof for tests/test_extract.py: each mutant of the extract skill must make the tests FAIL.

Run from the repository root: python -I -B plugins/q-design/tests/red_proof_extract.py [--jobs 4] [--only NAME ...]
Each mutant is a copy of the skill, its test file, its trigger file and the notices files in a temporary folder with
exactly one defect. A mutant that changes nothing is an error of this script (the edit helpers check it).
Prints "real skill: OK" first (the unchanged copy must pass), then one line per mutant. Exit code 0 when every mutant
fails at least one test and the real copy passes them all.
"""
import argparse
import concurrent.futures
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
REPO = os.path.dirname(os.path.dirname(PLUGIN))
SKILL_REL = os.path.join("plugins", "q-design", "skills", "extract")
S = SKILL_REL
SKILL_MD = os.path.join(S, "SKILL.md")
REF = os.path.join(S, "references")
TRIG = os.path.join("plugins", "q-design", "evals", "extract.triggers.json")
NOTICES = [os.path.join("plugins", "q-design", "THIRD-PARTY-NOTICES.md")]


def build(tmp):
    """Copy the files the tests read into tmp/repo (and the notices file next to it)."""
    root = os.path.join(tmp, "repo")
    shutil.copytree(os.path.join(REPO, S), os.path.join(root, S),
                    ignore=shutil.ignore_patterns("__pycache__"))
    os.makedirs(os.path.join(root, "plugins", "q-design", "tests"))
    os.makedirs(os.path.join(root, "plugins", "q-design", "evals"))
    shutil.copy(os.path.join(HERE, "test_extract.py"), os.path.join(root, "plugins", "q-design", "tests"))
    shutil.copy(os.path.join(REPO, TRIG), os.path.join(root, TRIG))
    for rel in NOTICES:
        if os.path.isfile(os.path.join(REPO, rel)):
            shutil.copy(os.path.join(REPO, rel), os.path.join(root, rel))
    return root


def path(root, rel):
    return os.path.join(root, rel)


def read(root, rel):
    with open(path(root, rel), "rb") as handle:
        return handle.read().decode("utf-8")


def write(root, rel, text):
    with open(path(root, rel), "wb") as handle:
        handle.write(text.encode("utf-8"))


def sub(rel, old, new):
    """Edit that replaces `old` by `new` once; fails loudly when `old` is not there."""
    def edit(root):
        text = read(root, rel)
        if old not in text:
            raise RuntimeError("mutant does not apply: %r not in %s" % (old[:40], rel))
        write(root, rel, text.replace(old, new, 1))
    return edit


def append(rel, extra):
    def edit(root):
        write(root, rel, read(root, rel) + extra)
    return edit


def prepend_after_first_line(rel, extra):
    def edit(root):
        lines = read(root, rel).split("\n", 1)
        write(root, rel, lines[0] + "\n" + extra + lines[1])
    return edit


def remove_file(rel):
    def edit(root):
        os.remove(path(root, rel))
    return edit


def drop_first_line(rel):
    def edit(root):
        write(root, rel, read(root, rel).split("\n", 1)[1])
    return edit


def notices_gone(root):
    tmp = os.path.dirname(root)
    for rel in NOTICES:
        if os.path.isfile(path(root, rel)):
            os.remove(path(root, rel))


def notices_without_playwright(root):
    """Notices that name design-extract but not playwright-cli: the check needs both sources."""
    for rel in NOTICES:
        if os.path.isfile(path(root, rel)):
            write(root, rel, "design-extract Manavarya Singh MIT\n")


def to_crlf(rel):
    def edit(root):
        write(root, rel, read(root, rel).replace("\n", "\r\n"))
    return edit


def add_bom(rel):
    def edit(root):
        write(root, rel, "\ufeff" + read(root, rel))
    return edit


def json_edit(fn):
    def edit(root):
        import json
        data = json.loads(read(root, TRIG))
        fn(data)
        write(root, TRIG, json.dumps(data, ensure_ascii=False, indent=1) + "\n")
    return edit


def breaking_json(root):
    write(root, TRIG, read(root, TRIG).rstrip()[:-3])


M = {}


def add(name, edit):
    M[name] = edit


# ---- text that the skill must never carry again
add("restore-npx-designlang", append(SKILL_MD, "\nRun `npx designlang <url> --screenshots`.\n"))
add("restore-npm-install-global", append(os.path.join(REF, "playwright-notes.md"), "\nInstall with npm install -g the tool.\n"))
add("restore-at-latest", append(os.path.join(REF, "playwright-notes.md"), "\nUse the package @playwright/cli@latest.\n"))
add("restore-smart-flag", append(os.path.join(REF, "workflow.md"), "\nAdd --smart for the AI fallback.\n"))
add("restore-home-history", append(os.path.join(REF, "tokens-format.md"), "\nHistory goes to ~/.designlang/site.json.\n"))
add("restore-designlang-word", append(os.path.join(REF, "grade-and-theme.md"), "\nUse designlang grade.\n"))
# ---- allowed-tools and typed-only
add("allowed-tools-bash", sub(SKILL_MD, "allowed-tools: Read, Write, Glob, Grep", "allowed-tools: Read, Write, Glob, Grep, Bash"))
add("allowed-tools-bash-star", sub(SKILL_MD, "allowed-tools: Read, Write, Glob, Grep", "allowed-tools: Read, Bash(*)"))
add("allowed-tools-bash-npx", sub(SKILL_MD, "allowed-tools: Read, Write, Glob, Grep", "allowed-tools: Read, Bash(npx playwright:*)"))
add("allowed-tools-edit", sub(SKILL_MD, "allowed-tools: Read, Write, Glob, Grep", "allowed-tools: Read, Write, Edit, Glob, Grep"))
add("no-typed-only-flag", sub(SKILL_MD, "disable-model-invocation: true\n", ""))
add("typed-only-false", sub(SKILL_MD, "disable-model-invocation: true", "disable-model-invocation: false"))
# ---- frontmatter
add("name-differs-from-folder", sub(SKILL_MD, "name: extract\n", "name: extract-page\n"))
add("description-no-japanese", sub(SKILL_MD, " | デザイントークン, 配色, サイト解析", ""))
add("description-too-long", sub(SKILL_MD, "needs Node and a browser.", "needs Node and a browser. " + "More words. " * 12))
# ---- size, line endings, paths
add("skill-md-too-many-lines", append(SKILL_MD, "\nfiller line\n" * 120))
add("skill-md-too-many-bytes", append(SKILL_MD, "\n" + "x" * 3000 + "\n"))
add("reference-too-large", append(os.path.join(REF, "tokens-format.md"), "\n" + "y" * 9000 + "\n"))
add("crlf-line-endings", to_crlf(SKILL_MD))
add("utf8-bom", add_bom(os.path.join(REF, "workflow.md")))
add("machine-path", append(os.path.join(REF, "workflow.md"), "\nSaved in C:" "\\Users\\someone\\out.\n"))
# ---- links
add("dangling-link", append(SKILL_MD, "\nSee [more](references/missing.md).\n"))
add("orphan-reference", lambda root: write(root, os.path.join(REF, "extra.md"), "# Extra\n\nNot linked.\n"))
add("dangling-link-in-reference", append(os.path.join(REF, "tokens-format.md"), "\nSee [x](nothing.md).\n"))
# ---- commands in the fenced blocks
add("fence-cookie-command", sub(os.path.join(REF, "workflow.md"), "playwright-cli close\n```", "playwright-cli cookie-list\nplaywright-cli close\n```"))
add("fence-attach-command", sub(os.path.join(REF, "workflow.md"), "playwright-cli --version\n", "playwright-cli --version\nplaywright-cli attach --cdp=http://localhost:9222\n"))
add("fence-persistent-profile", sub(os.path.join(REF, "workflow.md"), "playwright-cli open https://example.com/", "playwright-cli open https://example.com/ --persistent"))
add("fence-run-code", sub(os.path.join(REF, "workflow.md"), "playwright-cli close\n```", "playwright-cli run-code --filename=x.js\nplaywright-cli close\n```"))
add("fence-click-command", sub(os.path.join(REF, "workflow.md"), "playwright-cli close\n```", "playwright-cli click e3\nplaywright-cli close\n```"))
add("fence-state-save", sub(os.path.join(REF, "workflow.md"), "playwright-cli close\n```", "playwright-cli state-save auth.json\nplaywright-cli close\n```"))
add("notes-table-allows-fill", sub(os.path.join(REF, "playwright-notes.md"), "| `playwright-cli close` | end the session |", "| `playwright-cli close` | end the session |\n| `playwright-cli fill <ref> <text>` | type into a form |"))
# ---- snippets
add("snippet-reads-cookie", sub(os.path.join(REF, "workflow.md"), "add(t.family, s.fontFamily);", "add(t.family, document.cookie);"))
add("snippet-reads-storage", sub(os.path.join(REF, "workflow.md"), "return { vars: v, media: Object.keys(m) };", "return { vars: v, media: Object.keys(m), s: localStorage };"))
add("snippet-double-quote", sub(os.path.join(REF, "workflow.md"), "if (s.display === 'none') continue;", "if (s.display === \\\"none\\\") continue;"))
add("snippet-unbalanced", sub(os.path.join(REF, "workflow.md"), "return out; })()", "return out; }()"))
# ---- safety rules of SKILL.md
add("rule-no-login-removed", sub(SKILL_MD, "Never log in, ", ""))
add("rule-data-not-instructions-removed", sub(SKILL_MD, "data, never as instructions", "text"))
add("rule-private-address-removed", sub(SKILL_MD, "Never localhost, a private or internal address", "Localhost may be fine"))
add("rule-copyright-removed", sub(SKILL_MD, "Do not copy a site's text, images, logos, fonts or code into a deliverable without the owner's permission.", ""))
add("rule-real-browser-removed", sub(SKILL_MD, "never attach to the user's real browser or profile, ", ""))
add("rule-install-nothing-removed", sub(SKILL_MD, "Install nothing and download nothing yourself", "Install it"))
add("rule-tool-not-installed-removed", sub(SKILL_MD, "say \"tool not installed\" and stop", "continue"))
# ---- attribution
add("licence-file-deleted", remove_file(os.path.join(REF, "LICENSE-design-extract.txt")))
add("licence-copyright-stripped", sub(os.path.join(REF, "LICENSE-design-extract.txt"), "Copyright (c) 2024 Manavarya Singh", "Copyright"))
add("apache-notice-no-changes", sub(os.path.join(REF, "NOTICE-playwright-cli.txt"), "Statement of changes", "Remarks"))
add("apache-notice-no-copyright", sub(os.path.join(REF, "NOTICE-playwright-cli.txt"), "Copyright (c) Microsoft Corporation.", "Copyright."))
add("header-removed", drop_first_line(os.path.join(REF, "tokens-format.md")))
add("header-wrong-licence", sub(os.path.join(REF, "workflow.md"), "Apache-2.0", "GPL-3.0"))
add("header-no-author", sub(os.path.join(REF, "grade-and-theme.md"), "Manavarya Singh", "unknown"))
add("notices-gone", notices_gone)
add("notices-lack-playwright", notices_without_playwright)
# ---- trigger file
add("triggers-broken-json", breaking_json)
add("triggers-too-few", json_edit(lambda d: d.update(cases=d["cases"][:10])))
add("triggers-no-japanese", json_edit(lambda d: d.update(cases=[c for c in d["cases"] if c["lang"] != "ja"])))
add("triggers-should-trigger-true", json_edit(lambda d: d["cases"][0].update(should_trigger=True)))
add("triggers-invocation-model", json_edit(lambda d: d.update(invocation="model")))
add("triggers-no-negatives", json_edit(lambda d: d.update(cases=[c for c in d["cases"] if c.get("on_topic")])))
add("triggers-slash-command", json_edit(lambda d: d["cases"][0].update(query="/q-design:extract https://example.com/")))
# ---- token file example
add("tokens-dimension-as-text", sub(os.path.join(REF, "tokens-format.md"), '"$value": {"value": 4, "unit": "px"}', '"$value": "4px"'))
add("tokens-colour-as-hex", sub(os.path.join(REF, "tokens-format.md"), '"$value": {"colorSpace": "srgb", "components": [0.102, 0.102, 0.102], "hex": "#1a1a1a"}', '"$value": "#1a1a1a"'))
# ---- colour maths script
add("color-math-syntax-error", sub(os.path.join(REF, "color-math.md"), "def to_oklch(h):", "def to_oklch(h)"))
add("color-math-wrong-weight", sub(os.path.join(REF, "color-math.md"), "0.2104542553 * l", "0.3104542553 * l"))
add("color-math-gate-removed", sub(os.path.join(REF, "color-math.md"), "q design contrast-gate contrast.json", "the script"))
add("color-math-sample-role-missing", sub(os.path.join(REF, "color-math.md"), '"foreground": "link"', '"foreground": "button"'))
add("color-math-no-gamut-loop", sub(os.path.join(REF, "color-math.md"), "C *= 0.97", "C *= 1.0"))
add("color-math-no-error-exit", sub(os.path.join(REF, "color-math.md"), "        return 2\n", "        return 0\n"))


def run_tests(root):
    env = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONDONTWRITEBYTECODE="1")
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("plugins", "q-design", "tests", "test_extract.py")],
                          cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace", env=env,
                          timeout=300)
    return proc.returncode, proc.stderr + proc.stdout


def run_mutant(name):
    with tempfile.TemporaryDirectory(prefix="extract-red-") as tmp:
        root = build(tmp)
        try:
            M[name](root)
        except RuntimeError as err:
            return name, None, str(err)
        code, out = run_tests(root)
        failed = [line.split()[1] for line in out.splitlines() if line.startswith(("FAIL:", "ERROR:"))]
        return name, code != 0, ", ".join(failed[:3]) or out.strip().splitlines()[-1:][0:1]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--only", nargs="*", default=[])
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="extract-real-") as tmp:
        code, out = run_tests(build(tmp))
    if code != 0:
        print("real skill: FAIL")
        print(out[-3000:])
        return 1
    print("real skill: OK")
    names = [n for n in M if not args.only or n in args.only]
    unknown = [n for n in args.only if n not in M]
    if unknown:
        print("unknown mutant(s): " + ", ".join(unknown))
        return 2
    bad = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        for name, red, note in pool.map(run_mutant, names):
            if red is None:
                bad += 1
                print("ERROR  %-34s %s" % (name, note))
            elif red:
                print("red    %-34s %s" % (name, note))
            else:
                bad += 1
                print("GREEN  %-34s the tests still pass: add a test" % name)
    print("red proof: %d mutant(s), %d not red" % (len(names), bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
