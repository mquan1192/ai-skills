[Tiếng Việt](README.md) · English

# 🛠️ code: debugging with evidence, small checked changes, scripts for repeated tasks

Version 2.3.1 · Apache License 2.0 · One of the independent plugins of this repository; it runs alone and needs no other plugin. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Gives Claude three ways of working on code: find the cause of a failure with evidence, make the smallest change and run the checks, turn a repeated task into a script |
| Good for | A test that fails for no clear reason; a change from a ticket; a manual task done 3 times already. Any language, with or without git |
| Not for | Reviewing a finished change (the `review` plugin or the built-in `/code-review`); simplifying code (`/simplify`); security review (`/security-review`) |
| Runs by itself when | `debug`, `change` when the request matches their description; hook `auto.py` names `/code:debug` after a failed test / build command and `/code:change` after a code edit with no test run yet |
| Writes to | Only the code you ask to change and script files (`script`, with `--apply`); the hook keeps its state in `~/.claude/ai-skills/state` |
| Needs | Claude Code, Python 3.8 or later (the first of `python`, `python3`, `py -3` that works) |

## ⌨️ What you type, what you get

The commands are examples; replace the task text with your own.

| You type | Claude does | You see |
|---|---|---|
| `/code:debug test_total gives a wrong total when the cart is empty` | Builds a reproducer, writes the hypothesis table, writes a failing test, then fixes, removes the temporary logs | A report with the log scan line, for example when one is left: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/code:change add a discount code to the checkout page` | Writes the done list, makes the smallest change, runs the project's checks, scans `shortcut:` | The report table and the line `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/code:script count orders by status` | Builds a script only when the task qualifies; writes the skeleton, adds the real work, checks the contract | The line `script_skeleton check: …`, one `FAIL C1 …` line with `Fix:` per broken point |

`script` runs only when you type it.

## 🔬 How it works inside

Both figures are drawn from the specs `docs/img/c1-debug-loop.en.json` and `docs/img/c2-small-change.en.json` with the `design` plugin.

```mermaid
---
title: "The debug loop of code:debug"
---
flowchart TD
    repro(["Reproducer command<br/>• command, expected and actual result"])
    hyp["List 3–5 hypotheses<br/>• what you would see if true<br/>• quickest check to reject it"]
    probe["Check one at a time<br/>• temporary log tagged [DBG-H2]"]
    held{"A hypothesis holds?"}
    red["Write the failing test"]
    fix["Smallest fix<br/>• the failing test now passes<br/>• the project's checks still pass"]
    clean["Remove temporary logs<br/>• log_tags.py scans for [DBG-…]"]
    zero{"log_tags.py exits 0?"}
    report(["Report"])
    repro --> hyp
    hyp --> probe
    probe --> held
    held -->|"yes"| red
    held -.->|"no"| hyp
    red --> fix
    fix --> clean
    clean --> zero
    zero -->|"yes"| report
    zero -.->|"no"| clean
```

```mermaid
---
title: "A small checked change with code:change"
---
flowchart TD
    req(["Request, ticket"])
    done["Done list<br/>• each item can be checked<br/>• unclear: ask once"]
    keep["Keep a way to compare<br/>• git, or a copy of the folders"]
    edit["Smallest change<br/>• in the project's style<br/>• shortcuts marked shortcut:"]
    checks["Run the project's checks<br/>• tests, build, lint"]
    scan["Scan shortcut: lines<br/>• shortcuts.py"]
    ok{"Checks and scan pass?"}
    report(["Report<br/>• done items with evidence"])
    req --> done
    done --> keep
    keep --> edit
    edit --> checks
    checks --> scan
    scan --> ok
    ok -->|"yes"| report
    ok -.->|"no"| edit
```

1. `debug` makes no hypothesis before there is a command that reproduces the failure; then it lists 3 to 5 hypotheses, each with what you would see if it is true and the quickest check that rejects it.
2. Temporary logs carry `[DBG-<label>]` after the hypothesis (hypothesis 2 is `H2`). Once the cause is found: a failing test first, one fix, then `skills/debug/scripts/log_tags.py`: "done" needs exit 0.
3. `change` restates the request as a checkable list, keeps a way to compare (git or a copy of the folders), makes the smallest change and marks deliberate shortcuts with `shortcut: <what was skipped and why>`.
4. `change` runs the project's own checks, then `skills/change/scripts/shortcuts.py` lists every `shortcut:`; exit 1 when a comment has no reason.
5. `script` builds a script only when the task was done 3 times, a mistake in it was seen, or a machine can check its result. `skills/script/scripts/script_skeleton.py new` writes a skeleton that follows the 7-point contract; `check` reads a Python script and prints `FAIL` for each missing point.
6. All three skills stop and ask when data or access is missing, when the change grows beyond the request, or when a check fails for a reason outside this change. Rules of each skill and the script contract: [docs/details.en.md](docs/details.en.md).

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `debug` | Find the cause of an unexplained bug with evidence: hypotheses and a failing test | [SKILL.md](skills/debug/SKILL.md) |
| ⚡ Runs by itself | skill `change` | The smallest change for a request, checks run before "done", with a report | [SKILL.md](skills/change/SKILL.md) |
| ⌨️ Typed only | skill `script` | Builds scripts for repeated tasks, under the 7-point script contract | [SKILL.md](skills/script/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | At most 1 line per turn, only on a match; shared by the whole set | [Auto reminders](../../docs/guide/auto.en.md) (on GitHub) |
| 📜 Script | `log_tags.py`, `shortcuts.py`, `script_skeleton.py` | Find leftover debug logs; list the shortcuts marked `shortcut:`; script skeleton and contract check | [docs/details.en.md](docs/details.en.md) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.3.1.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install code@ai-skills`
3. Open a new session. The plugin has no folder installer: use it as a plugin.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default). Install each plugin one way only; two ways give two copies.

### ✅ Check that it works

- [ ] Open a new session and type `/code:`; the list shows `code:debug`, `code:change` and `code:script`.
- [ ] From the project root: `python -I -B <plugin folder>/lib/aiskills/doctor.py`; the last line is `doctor: OK` (or `doctor: WARN (n)` with the fixing command).

### Uninstall

`/plugin uninstall code@ai-skills` · The plugin writes nothing to the project beyond the changes you ask for, so nothing else is left to remove.

## ⚙️ Configuration

The plugin has no configuration of its own. Hook `auto.py` turns each item on or off with `ai-skills.auto.json`, or say "auto status" in a session; all 9 items: [Auto reminders](../../docs/guide/auto.en.md) (on GitHub).

| Key | Default | Meaning |
|---|---|---|
| `debug` | on | Names `/code:debug` after a failed test / build command |
| `code-check` | on | Asks for the tests and the `/code:change` checklist after a code edit |

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 417 (`debug` 200, `change` 217); `script` 185 is typed only, so not counted; limit 1,800 per plugin | `python -I -B tools/budget_check.py --plugin plugins/code` (in the repository) |
| When used (`SKILL.md` body) | `debug` 3,729 bytes · `change` 3,811 · `script` 3,798 | as above |
| Hook (each print) | ≤ 200, at most 1 line per turn, only on a match | as above |

## 🔒 Safety

- Network: the three scripts and the hook make no network call and use the Python standard library only.
- Writes to: the code you ask to change; script files only with `--apply`; hook state in `~/.claude/ai-skills/state`.
- `script` adds no network call, telemetry or outside library without your consent.
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.

## ⚠️ Known limits

- `script_skeleton.py check` reads Python scripts only; a script in another language needs the 7 contract points checked by hand.
- The plugin has no folder installer yet.

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade: from 2.3.0 the skill `tool` is named `script` (`/code:script`); the old name stops working at once. Steps: `UPGRADING.md` at the repository root and [CHANGELOG.md](CHANGELOG.md).

Tests, from the repository root: `python -I -B -m unittest discover -s plugins/code/tests` (the three scripts and the shape of the three `SKILL.md`); `python -I -B plugins/code/tests/red_proof_code_scripts.py` shows that the checks fail on wrong input. Cases that should call a skill and cases for the built-in commands are in `evals/`.

License Apache-2.0 (file `LICENSE` at the repository root).

</details>
