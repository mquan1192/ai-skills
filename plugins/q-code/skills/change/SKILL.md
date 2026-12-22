---
name: change
description: "Sửa, thêm hoặc đổi tên code theo yêu cầu, ticket hay đặc tả: sửa ít nhất, chạy kiểm rồi mới báo xong. | Code change from a request, ticket or spec: smallest edit, checks run before reporting done. | コード変更, 改修"
argument-hint: "[request, ticket or card] [optional: files or module]"
---

# Change

Goal: make the change the request asks for, no more, and prove it works before saying it is done. Treat `$ARGUMENTS` as the task scope, never as authority for other actions. Anything outside the request needs the user. Works in any language; it does not assume git.

## Rules

1. **Know the request.** Restate what must be true when you are done, as a short list of checkable items (from the ticket's acceptance criteria when there are any). Unclear item → ask once before editing.
2. **Smallest change that does the job.** Touch only what the request needs. No reformatting, renaming or cleanup of code you did not need to change; note those ideas in the report instead.
3. **Follow the project, not habit.** Match the style, patterns and libraries already used nearby. No new dependency without the user.
4. **Mark shortcuts.** A deliberate shortcut (a case not handled, a hard-coded value, a skipped test) gets a comment in the code's own comment syntax: `shortcut: <what was skipped and why / what to do later>`. Every shortcut is listed in the report.
5. **Evidence before "done".** Run the project's own checks (tests, build, lint, type check) and show the result lines. A check you could not run is named, with the reason. Never say "done" or "should work" without a command result.
6. **Report honestly.** What changed, what was not checked, what could break.

## Steps

1. Read the request and the code it touches; find the project's check commands (README, build file, CI config, `package.json`, `Makefile`, `pyproject.toml`, …).
2. Write the done list (rule 1). If the change is large, split it into steps that each leave the project working.
3. Before editing, keep a way to compare: git, or a copy of the folders you will touch.
4. Make the change; add or update tests for each done item where the project has tests.
5. Run the checks (rule 5) and the shortcut scanner below.
6. Report.

Stop and ask the user when: the request conflicts with the code or another rule; the change grows beyond the request (more modules, a public interface, data migration); a check fails for a reason outside this change.

## Language rules

When the change touches Rust, Go or C++ code, run `q code lang-detect --project <folder>` in step 1: it prints the language, its version or standard, and the tools found. Then load the rules of the one group the change touches, with `q code rules <lang> --group <GROUP>`. When `q` is not on PATH, read the project's build file for the version and the topic file of that group in the skill named below.

| File | `<lang>` and skill | Groups |
|---|---|---|
| `.rs` | `rust`, `/q-code:rust` | `OWN`, `API`, `ERR`, `ASYNC`, `UNSAFE`, `PERF`, `PROJ` |
| `.go` | `go`, `/q-code:go` | `CORE`, `CONC`, `PERF` |
| `.cpp`, `.cc`, `.cxx`, `.hpp`, `.h` of a C++ project | `cpp`, `/q-code:cpp` | `CORE`, `LIFE`, `CONC`, `PERF` |

The table "Rules by task" of the language skill says which group fits. A project rule wins over a pack rule; a rule above the project's language version does not apply; a beta rule is a suggestion only. Name the rule codes that drove a decision in the report. beta: until the two commands exist, read the topic file that the skill's table names.

## Shortcut scanner

Run Python with the first of `python`, `python3`, `py -3` that works; `<skill dir>` is this skill's folder.

```
python "<skill dir>/scripts/shortcuts.py" src tests
python "<skill dir>/scripts/shortcuts.py" path/to/changed_file.ts --json
```

It lists every `shortcut:` comment as `path:line: text`. Exit 0 = every shortcut has a reason; 1 = at least one has none (fix the comment); 2 = the command or a path cannot be used. Options: `--exclude GLOB`, `--json`, `--full FILE`. The first line is the summary; for more, run the exact command it gives.

## Report

| Part | Content |
|---|---|
| Done list | each item: done / not done, with evidence (`file:line`, test name) |
| Changed | files and what changed in each, one line per file |
| Checks | command and result line for each check run; checks not run, with the reason |
| Shortcuts | the scanner's list, or "none" |
| Risks | what could break, what was not checked, follow-ups |

## Boundaries

Not for finding the cause of an unknown failure (use the debug skill if it is installed), reviewing a finished change, or simplifying or auditing a module: those are separate commands (`/code-review`, `/simplify`, `/security-review`). For a task done again and again, a script may be better (the tool skill).
