[Tiếng Việt](details.md) · English

# q-code: check commands, the rules of each skill, output cases

Detail page of the [plugin README](../README.en.md).

## Bundled commands

The commands are the `q code` part of the program `q` and use no network. The first line of the output is a summary line; to see more, run the exact command it prints. Exit codes: 0 = pass, 1 = a finding, 2 = the command or a path cannot be used. On a machine without `q`, each skill has a line `Without q:` with the way by hand, and the reply has to say which checks did not run.

| Command | Job | Exit 1 when |
|---|---|---|
| `q code log-tags` | Finds leftover `[DBG-<label>]` log lines (`--label` for one label only) | A tagged log line is left |
| `q code check-report` | Checks a debug report: it has a cause, and the cause has a `file:line` or an `Evidence:` line | The cause or its proof is missing |
| `q code shortcuts` | Lists the `shortcut: <what was skipped and why>` comments as `path:line: text` | A `shortcut:` comment has no reason |
| `q code script-skeleton` | `new <name>.py --kind read\|write` writes a skeleton that already follows the contract (add `--apply` to write); `check` tests five points of the contract on a Python script | `check` prints a `FAIL` line |
| `q code bench` | `pair` runs the old and the new version in turns; `run` times one command; `compare` compares two result files; `top` takes the hot spots from the output of a profiler | The new version is slower by more than the threshold, or the timed command failed |
| `q code mutate` | `--files F … --apply -- <test command>` changes the code one spot at a time in copies of the project, runs the tests and lists the changes they did not notice; `--patch` takes only the lines of a change; without `--apply` only the plan | At least one change was not noticed |
| `q code lang-scan` | Scans files, folders or a patch with the rules of one language and prints the places to read again; `--lint --apply` also runs the lint tools | See `q code lang-scan --help` |
| `q code rules`, `q code lang-detect` | Prints the rules of a language by group; finds the language, version and tools of a project | (not used) |
| `q code rust-check`, `go-check`, `cpp-check` | Runs the checks of the language in order; only with `--apply` | A step failed |
| `q code golden-diff` | Runs the original and the port on the same input and compares | There is a difference |

Options shared by `log-tags` and `shortcuts`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

`q code mutate` reads the words of the code, not its grammar: some missed changes make no difference to anyone, so each has to be read. It reads Python, TypeScript, JavaScript, C#, Java, Kotlin, Swift, PHP, Zig, Rust, Go and C++.

- **What counts.** A change is noticed when the tests fail with it and the unchanged code still passes afterwards. The unchanged code runs up to 20 times first (for 10 seconds at most, at least once in each copy), again after the first failures, then after every eighth and at the end. A change that was missed is tried once more without the files that earlier runs left in the copy. A run that is stopped at the time limit counts as noticed. When a failing run leaves something behind (a lock file, a server), the copy is made anew and the changes are tried again. Changes that do not compile are counted apart ("did not compile"); this is read from the output of the tests, so the command must print its errors, and a test that prints a compiler message about the changed file can be counted wrongly.
- **Exit code 2, no result:** the tests fail before any change, are flaky, do not read the chosen file, or leave something outside the project folder; none of the changes compiled; the chosen file lies in a folder that is not copied.
- **The copies** stand in the temporary folder, readable by you only, without `.git`, caches, `target/` of Cargo and CMake or Meson build folders (let the command configure them again). Links inside the project lead into the copy; links that lead outside it lead to the real place, and what a test writes there is written for real. `node_modules` and a virtual environment are links to the real ones: a file in there cannot be chosen, and what a test writes there is written for real.
- **A stopped run** (Ctrl-C, a time limit, a closed terminal) ends its tests and removes its copies. Programs that a test started in a session of their own are found on Linux only, when they stand in the copy. A closed terminal was not tried on Windows. A run that prints more than 50 MB is ended.
- **Limits.** Tests that reach an outside service still reach the real one. Packages of a workspace that `node_modules` links to, and a Python package installed with `pip install -e`, are read from the real project: put the copy first (`env PYTHONPATH=src …`), otherwise the command ends with "do not read". Build folders of other tools with full paths inside (.NET `obj`, Swift `.build`) are copied and were not tried. Tests that fail only now and then can stay unseen, and then a change can be called noticed by chance. Measured with a quick test, 40 tries each: failing in 15 % of its runs, found in 39; in 10 %, found in 33; in 5 %, found in 22. A slow test gets fewer unchanged runs, so less is found. A number inside a type or in the text of a JSX page is offered too: leave it. Windows: programs that a passing test leaves running cannot be found and ended; ending the whole process tree of `q` also ends the helper that cleans up; without the right to make links `node_modules` is copied and counts towards the 500 MB.

## Rules of each skill

- `debug`: read the first error first and ask what changed; no hypothesis without a reproducer; make the case small; 3 to 5 hypotheses, each with what you would see if it is true and the quickest check that rejects it; temporary logs tagged `[DBG-<label>]`, the label naming the hypothesis (hypothesis 2 is `H2`); a failing test before the fix; one cause, one fix; remove the tagged logs, then scan, and "done" needs exit 0. A cause outside the code cites `Evidence: <command> → <output>`. Stop and ask when data or access is missing, when every hypothesis has been rejected, when three fixes in a row did not hold, or when the fix needs a change of design or of a public interface. In Claude Code, `/debug` is another command (it reads the log of the session): always type `/q-code:debug` in full.
- `change`: restate the request as a list of checkable items; run the checks once before the edit to know what already fails; before renaming or removing something, find every use of it, also in config, docs and strings put together at run time; the smallest change; follow the project's style, no new dependency without asking; mark deliberate shortcuts with `shortcut:`; the check result has to come from a run after the last edit. Stop and ask when the request conflicts with the code, when the change grows beyond the request, or when a check that passed before fails for a reason outside this change.
- `test` (beta): the expected value comes from the requirement, not from running the code; replace only what is slow, random or outside the process; list the behaviours first; prove the tests with `q code mutate`; a fault found in the product stands first in the report and its test is marked as an expected failure; a flaky test is made to fail on purpose before the repair.
- `perf`: say the goal as a number; measure the baseline twice to know the noise; find the hot spot with a profiler; one change at a time; a gain has to be larger than the noise; when the CPU is idle and it is still slow, look for the waiting, not for a faster loop.
- `script`: build a script only when the task has been done 3 times or more, or a mistake was seen in it, or a machine can check its result; otherwise do it by hand and say why no script was made. The contract has 7 points: a summary line first and at most 40 lines or 4 KB on screen; `--json`; exit codes 0, 1, 2; errors name the rule and the fix; a command that writes or deletes is a dry run by default and `--apply` does it; when output is cut, the exact command for the rest is printed; never more than 30,000 characters in one run. Run it twice: the second run changes nothing. Shell traps: [bash.md](../skills/script/references/bash.md), [powershell.md](../skills/script/references/powershell.md).

## Output cases

Six folders in `evals/` are cases for `claude plugin eval` (Claude Code 2.1.269 or later): `prompt.md` is what a user types, `fixture.sh` builds a small project, `graders/` holds what has to be true.

| Case | What it checks |
|---|---|
| `change-rename-option` | An option renamed in code, config, docs, a script and a string put together at run time |
| `change-check-already-red` | A test that failed before: say so, do not mix a fix into the work |
| `change-needs-dependency` | Work that needs a new library: ask before adding it |
| `debug-flaky-test` | A test that passes sometimes, because of the order of a `set` |
| `debug-regression` | A wrong result between two versions: find the right commit |
| `debug-cause-outside-code` | The cause is an environment variable on the CI machine, the code is right |

Each run calls real Claude and spends tokens. From the plugin folder:

```
claude plugin eval . --scaffold --allow-tools Write Edit Bash --max-cost-usd 5
```

`--scaffold` allows `fixture.sh` to run. The `Bash` grant needs a sandbox: on Linux install `bubblewrap` and `socat`, on Windows run it in WSL2. Results go to `evals/results/` and stay out of the repository.
