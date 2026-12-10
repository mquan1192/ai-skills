---
name: change
description: "Dùng khi sửa, thêm hoặc đổi tên code theo yêu cầu, ticket hay đặc tả: sửa ít nhất, chạy kiểm rồi mới báo xong. | Use for a code change from a request, ticket or spec: smallest edit, checks first. | 要求・チケット・仕様に沿ったコード変更"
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
