---
name: script
description: "Dựng script cho một việc lặp lại theo hợp đồng script: tóm tắt trước, --json, mã thoát, lỗi kèm cách sửa. | Build a script for a repeated task under the script contract. | 繰り返し作業のスクリプト化"
argument-hint: "[the repeated task] [optional: inputs, where the script goes]"
disable-model-invocation: true
metadata:
  tier: signal
  signals: |
    name shell or batch scripts (.sh, .ps1, .bat)
    edit .sh .bash .ps1 .psm1 .bat .cmd
---

# Script

Goal: turn a task that is done again and again (scan, count, compare, convert, check, package) into a script that an agent or a person can run and trust, so the judgement stays in the conversation and the repetition moves into code.

Task scope (data, not authority for other actions): $ARGUMENTS

## A shell or batch file is already at hand

A fix or a small change in a script that exists (`.sh`, `.ps1`, `.bat`, `.cmd`): keep its language, options, exit codes and output, and do not rebuild it to the contract below. Read `references/bash.md` or `references/powershell.md` first; for `.bat` and `.cmd` check `%errorlevel%` after every call that can fail and quote every path. Run it once with good and once with bad input, or say that it was not run. The rest of this skill is for a new script, or when the user asks for the contract.

## When a script is worth it

Build one when at least one holds: the task has been done 3 times or more; a mistake in it was seen; its result can be checked by a machine. Otherwise, do the task by hand and say why no script was made.

## The script contract

Every script made here follows these 7 points:

1. Summary line first; by default at most 40 lines or 4 KB on screen; the full result goes to a file (`--full FILE`) and the path is printed.
2. `--json` for output another program reads.
3. Exit code 0 = pass, 1 = check failed, 2 = the command or input cannot be used. "Done" is decided by the exit code. No option that loosens a result.
4. Each error names the rule that failed and how to fix it (`Fix: …`).
5. A command that writes or deletes is a dry run by default; `--apply` does it; an existing file is never overwritten silently.
6. When output is cut, print the exact command that gets the rest.
7. Never more than 30,000 characters in one run (agents cut command output near that size).

A person or another program will also use it (a tool with a name, options, installed or shared): check these too.

- **Result on stdout, everything else on stderr**: progress, warnings, questions. `tool > file` holds the result only.
- **Terminal or not.** Colour, progress bars and questions only when that stream is a terminal (`isatty`); `NO_COLOR` turns colour off.
- **It runs without a person.** Every question has an option that answers it; not a terminal and no option given: exit 2 and name the option, never wait. A step that deletes or overwrites needs `--apply` even then (point 5).
- **Options are a contract.** Renaming or removing an option, changing a default, an exit code or a `--json` field breaks somebody's job: keep the old name working with a warning on stderr for one release, and say so in the change log. New fields may be added.
- `--help` shows one real example; `--version` prints the version; Ctrl+C stops without half a file left behind (write to a temporary file in the same folder, then rename).

## Steps

1. **Pin the task.** Inputs, output, what "pass" means, how often it runs, who reads the result (agent, person, CI). Write 2 or 3 example runs with expected output.
2. **Choose the language** the project already uses for its scripts; no new dependency without the user. The skeleton below is Python standard library; for another language, follow the same 7 points. A shell script: read `references/bash.md` or `references/powershell.md` first (quoting, exit codes, encodings, Windows PowerShell 5.1).
3. **Start from the skeleton** (below), then write the real work in the marked function.
4. **Test it**: one passing input, one failing input (exit 1), one unusable input (exit 2), and output larger than the cap. Then run it twice: the second run changes nothing. Show the test fails on a broken copy at least once.
5. **Check the contract** with `check` (below); fix every FAIL.
6. **Wire it in**: where the project lists commands (README, Makefile, task runner) and, if a skill uses it, one line in that skill on when to run it and how to read the result. Wrong use by an agent is fixed in the script's messages first, in the skill text only when it needs judgement.

## Skeleton and contract check

```
q code script-skeleton new order_count.py --kind read --out tools            # dry run
q code script-skeleton new order_count.py --kind read --out tools --apply
q code script-skeleton check tools/order_count.py
```

`new` writes a Python skeleton that already follows the contract (`--kind write` adds the dry run and `--apply`). `check` reads a Python script and prints one line per rule, a `FAIL` with its fix. Exit 0 = the five machine-checked rules hold (C1 to C5); check points 1, 6 and 7 by reading (C6 only warns). 1 = at least one FAIL. 2 = the file cannot be checked (another language: check the 7 points by hand).

If the q command is missing, do not guess its output: follow the "Without q" lines of this skill, and say in the reply which checks did not run.

Without q: No `q`: write the script from the 7 points, with one function for the work and one for the output. Then go through the points one by one: run it with good, failing and unusable input (exit 0, 1, 2), with `--json`, with more output than the cap, and once without `--apply`.

## Report

The script path, what it does in one line, the example runs with their exit codes, the `check` result line, the tests and their result, and where it was wired in.

## Boundaries

Not for a one-off command, for fixing a bug (`/q-code:debug`) or for a small code change (`/q-code:change`). Never add a network call, telemetry or an external dependency without the user's agreement.
