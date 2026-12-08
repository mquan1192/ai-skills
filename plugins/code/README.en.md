English · [Tiếng Việt](README.md)

# code: debugging with evidence, small checked changes, scripts for repeated tasks

Version 2.2.0 · Apache License 2.0 · One of the 6 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files. The plugin runs alone and needs no other plugin.

## Part 1. In short (for everyone)

### What it does

The plugin has 3 skills for any language and any project, with or without git. It does not repeat the built-in Claude Code commands for code review, code simplification and security review.

- `debug`: finds the cause of one failure with evidence. A command that reproduces the failure comes before any hypothesis; then 3 to 5 hypotheses that a test can reject, temporary tagged logs, a failing test before the fix, and every temporary log removed before the report.
- `change`: makes a code change for a request. The smallest change that does the job, nothing outside the request, the project's own checks run with their result shown before "done". Deliberate shortcuts are marked so that the final report lists all of them.
- `tool`: turns a repeated task into a script under the script contract (summary first, `--json`, exit codes, errors with a fix, output cap, dry run for scripts that write).

### What you type, what you get

The commands in the table are examples; replace the task text with your own.

| You type | Claude does |
|---|---|
| `/code:debug test_total gives a wrong total when the cart is empty` | Builds a reproducer, writes a hypothesis table, finds the cause, fixes it with a failing test first, removes the temporary logs, then reports |
| `/code:change add a discount code to the checkout page` | Writes the done list, makes the smallest change, runs the project's checks, scans the `shortcut:` lines, then reports |
| `/code:tool count orders by status` | Builds a script only when the task qualifies; writes a skeleton, adds the real work, checks it against the contract and reports |

`debug` and `change` run by themselves when your request matches their description. `tool` runs only when you type it.

### Install from GitHub (updates itself)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: see `repository` in `.claude-plugin/plugin.json`)
2. `/plugin install code@ai-skills`
3. Open a new session. The plugin has no folder installer: use it as a plugin.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default).
No network: unzip `code-v2.2.0.zip`, run `/plugin marketplace add <unzip place>/code-v2.2.0`, then `/plugin install code@ai-skills-code`. Install each plugin one way only; both ways give two copies.

### Check that it works

Open a new session, type `/code:` and look at the list: it shows `code:debug`, `code:change` and `code:tool`.

### Remove · Requirements

`/plugin uninstall code@ai-skills` (zip install: `code@ai-skills-code`). The plugin writes nothing into the project, so nothing else needs removing.
Needs: Claude Code; Python 3.8 or later for the bundled scripts (use the first of `python`, `python3`, `py -3` that runs).

## Part 2. Details (for technical readers)

### Bundled scripts

All three scripts use the Python standard library only and no network. The first line of the output is a summary line; to see more, run the exact command the script prints. Exit codes: 0 = pass, 1 = a finding, 2 = the command or a path cannot be used.

| Script | Job | Exit 1 when |
|---|---|---|
| `skills/debug/scripts/log_tags.py` | Finds leftover `[DBG-<label>]` log lines (`--label` for one label only) | A tagged log line is left |
| `skills/change/scripts/shortcuts.py` | Lists the `shortcut: <what was skipped and why>` comments as `path:line: text` | A `shortcut:` comment has no reason |
| `skills/tool/scripts/script_skeleton.py` | `new <name>.py --kind read\|write` writes a skeleton that already follows the contract (dry run, add `--apply` to write; a `write` skeleton has the dry run and `--apply` built in); `check` tests a Python script against the contract | `check` prints a `FAIL` line |

Options shared by `log_tags.py` and `shortcuts.py`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

### Rules of each skill

- `debug`: no hypothesis without a reproducer; 3 to 5 hypotheses, each with what you would see if it is true and the quickest check that rejects it; temporary logs tagged `[DBG-<label>]`, the label naming the hypothesis (hypothesis 2 is `H2`); a failing test before the fix; one cause, one fix; remove the tagged logs, then run `log_tags.py`, and "done" needs exit 0. Stop and ask when data or access is missing, when every hypothesis has been rejected twice, or when the fix needs a change of design or of a public interface.
- `change`: restate the request as a list of checkable items; the smallest change, no reformatting or renaming of code that did not need it; follow the project's style, no new dependency without asking; mark deliberate shortcuts with `shortcut:`; run the project's checks and show the result lines. The report holds the done list with evidence, the changed files, each check command and its result, the `shortcut:` list and the risks. Stop and ask when the request conflicts with the code, when the change grows beyond the request, or when a check fails for a reason outside this change.
- `tool`: build a script only when the task has been done 3 times or more, or a mistake was seen in it, or a machine can check its result; otherwise do it by hand and say why no script was made. The contract has 7 points: a summary line first and at most 40 lines or 4 KB on screen; `--json`; exit codes 0, 1, 2; errors name the rule and the fix; a command that writes or deletes is a dry run by default and `--apply` does it; when output is cut, the exact command for the rest is printed; never more than 30,000 characters in one run.

### Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill descriptions | 411 characters (`debug` and `change`); `tool` (185) is manual-only, so it is not in the context; the cap is 1,800 per plugin | 0 | `python tools/budget_check.py --plugin plugins/code` (in the repository) |
| Always-loaded rules, hooks | 0 | 0 | same |
| `SKILL.md` bodies | 0 | `debug` 3,767 bytes · `change` 3,776 bytes · `tool` 3,834 bytes | same |

### Safety

- The plugin has no hooks, no installer and no settings, makes no network call, and writes into the project only what you ask for: code changes (`change`, `debug`) and script files (`tool`, only with `--apply`).
- `tool` adds no network call, telemetry or external dependency without your agreement.
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.

### Tests · Known limits · License

- Tests, run from the repository root: `python -I -B plugins/code/tests/test_code_scripts.py` (the three scripts and the structure of the three `SKILL.md` files); `python -I -B plugins/code/tests/red_proof_code_scripts.py` (shows that the checks fail on wrong input). The cases that should call a skill and the cases that belong to built-in commands (and must not call a skill) are in `evals/`.
- Limits: this is the first version of the plugin. `script_skeleton.py check` reads Python scripts only; a script in another language needs a manual check of the 7 contract points. The plugin has no folder installer.
- Apache-2.0 license.
