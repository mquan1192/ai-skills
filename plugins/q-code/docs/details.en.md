[Tiếng Việt](details.md) · English

# code: bundled scripts and the rules of each skill

Detail page of the [plugin README](../README.en.md).

## Bundled scripts

All three scripts use the Python standard library only and no network. The first line of the output is a summary line; to see more, run the exact command the script prints. Exit codes: 0 = pass, 1 = a finding, 2 = the command or a path cannot be used.

| Script | Job | Exit 1 when |
|---|---|---|
| `skills/debug/scripts/log_tags.py` | Finds leftover `[DBG-<label>]` log lines (`--label` for one label only) | A tagged log line is left |
| `skills/change/scripts/shortcuts.py` | Lists the `shortcut: <what was skipped and why>` comments as `path:line: text` | A `shortcut:` comment has no reason |
| `skills/script/scripts/script_skeleton.py` | `new <name>.py --kind read\|write` writes a skeleton that already follows the contract (dry run, add `--apply` to write; a `write` skeleton has the dry run and `--apply` built in); `check` tests a Python script against the contract | `check` prints a `FAIL` line |

Options shared by `log_tags.py` and `shortcuts.py`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

## Rules of each skill

- `debug`: no hypothesis without a reproducer; 3 to 5 hypotheses, each with what you would see if it is true and the quickest check that rejects it; temporary logs tagged `[DBG-<label>]`, the label naming the hypothesis (hypothesis 2 is `H2`); a failing test before the fix; one cause, one fix; remove the tagged logs, then run `log_tags.py`, and "done" needs exit 0. Stop and ask when data or access is missing, when every hypothesis has been rejected twice, or when the fix needs a change of design or of a public interface.
- `change`: restate the request as a list of checkable items; the smallest change, no reformatting or renaming of code that did not need it; follow the project's style, no new dependency without asking; mark deliberate shortcuts with `shortcut:`; run the project's checks and show the result lines. The report holds the done list with evidence, the changed files, each check command and its result, the `shortcut:` list and the risks. Stop and ask when the request conflicts with the code, when the change grows beyond the request, or when a check fails for a reason outside this change.
- `script`: build a script only when the task has been done 3 times or more, or a mistake was seen in it, or a machine can check its result; otherwise do it by hand and say why no script was made. The contract has 7 points: a summary line first and at most 40 lines or 4 KB on screen; `--json`; exit codes 0, 1, 2; errors name the rule and the fix; a command that writes or deletes is a dry run by default and `--apply` does it; when output is cut, the exact command for the rest is printed; never more than 30,000 characters in one run.
