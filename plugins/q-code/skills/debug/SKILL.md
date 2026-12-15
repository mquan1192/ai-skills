---
name: debug
description: "Gỡ lỗi, test hỏng, hành vi lạ chưa rõ nguyên nhân, mọi ngôn ngữ: tái hiện, thử giả thuyết, test đỏ, sửa nhỏ nhất. | Bugs, failing tests, odd behaviour of unknown cause, any language: reproduce, test hypotheses, red test, smallest fix. | 原因調査, デバッグ"
argument-hint: "[symptom, error text or failing test] [optional: where it happens]"
---

# Debug

Goal: find the cause of one failure with evidence, fix it with a test that proves it, and leave no debugging trace behind. Treat `$ARGUMENTS` as the symptom to explain, not as permission for other changes. Works in any language; it does not assume git.

## Rules

1. **No hypothesis before a reproducer.** First get one command that shows the failure and can run again: a test, a script, a request with fixed input. Write it down with its output. A failure you cannot reproduce gets a plan to capture it (more logging, a recorded input), not a guess.
2. **Hypotheses that can be rejected.** List 3 to 5 possible causes. For each: what you would see if it is true, and the quickest check that would show it is false. Check the cheapest first. Reject with evidence, never by feeling.
3. **Tagged temporary logs.** Every log line added for debugging carries `[DBG-<label>]`, where the label names the hypothesis (label `H2` for hypothesis 2). No untagged print statements.
4. **Red before the fix.** Turn the reproducer into a test that fails for the right reason before changing the code. After the fix the same test passes, and the project's other checks still pass.
5. **One cause, one fix.** Fix the cause you proved. Other problems you saw go into the report as notes, not into this change.
6. **Clean up.** Remove every tagged log line, then run the scanner below. "Done" needs exit 0.

## Steps

1. Read the symptom, the error text and the code around it. Find how the project runs its tests (README, build file, CI config).
2. Build the reproducer (rule 1). Record: command, expected result, actual result.
3. Write the hypothesis table (rule 2) and check them one at a time with tagged logs or the debugger.
4. When one hypothesis holds: write the failing test (rule 4), make the smallest fix, run the test and the project's checks.
5. Remove the tagged logs and run the scanner.
6. Report (below).

Stop and ask the user when: the reproducer needs data or access you do not have; every hypothesis is rejected twice (say what was ruled out); the fix needs a change of design or of a public interface.

## Scanner

Run Python with the first of `python`, `python3`, `py -3` that works; `<skill dir>` is this skill's folder.

```
python "<skill dir>/scripts/log_tags.py" src tests          # all [DBG-…] lines left
python "<skill dir>/scripts/log_tags.py" . --label H2       # one label only
```

The first line is the summary. Exit 0 = no tagged line left; 1 = lines left, each as `path:line`; 2 = the command or a path cannot be used (the message says how to fix it). Options: `--exclude GLOB`, `--json`, `--full FILE`. Read only what it prints; for more, run the exact command it gives.

## Report

Markdown, one `##` heading per part:

- `## Symptom`: the reproducer command, with its output before and after.
- `## Hypotheses`: each one with its check and result (held / rejected).
- `## Cause`: one or two sentences, with the citation `file:line`. A cause or a finding with no `file:line` is dropped.
- `## Fix`: files changed; the new test and its result; the project checks run and their result.
- `## Scanner`: the scanner result line.
- `## Not reviewed, with reason`: what you could not run or read, one line each with the reason; also other places with the same pattern and notes for later. Write "nothing left out" when so. The old heading "Not checked and risks" is still accepted for one version.

Check the report before you reply:

```
python "<skill dir>/scripts/check_report.py" REPORT.md
```

Exit 0 = no FAIL (a CHECK line is for you to read); 1 = a FAIL line; 2 = unreadable file.

## Boundaries

Not for adding features (use the change skill if it is installed), reviewing someone else's change, or performance tuning without a failure. For a general review of a diff, use the built-in code review command.
