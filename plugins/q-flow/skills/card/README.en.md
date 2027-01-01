[Tiếng Việt](README.md) · English

# q-flow:card: the card flow for code and script changes

Plugin `q-flow` · version 4.3.0 · skill invoked by the model or typed by the user · runs on its own (`solo` mode, the default)

## 1. What the skill does, when to use it

`q-flow:card` takes each code or script change through a "card": record the state before editing (baseline), edit inside the
declared zones, run the tests (gate), freeze the final version, have a read-only sub-agent review it independently, and only
then release.

Four things it keeps without git: a version frozen by hash, a release gate that refuses when a proof is missing, approval lines
typed by a person, and test receipts. Claude Code has several similar features built in; which one to use when: see the
comparison table in the [README of `tasks`](../tasks/README.en.md), section 2.

**Use it** when a change must be verified before it ships: a module, a script, a protected config file, or anything sent
outside the project. Example prompts (from the trigger tests `evals/card.triggers.json`):

- "I'm about to refactor the payment module. Set up a card, take a baseline, and make sure tests are gated before anything ships."
- "Run the gate on the checkout fix, freeze it, and get an independent review of the frozen version."
- "Do a dry-run release of the todo app export fix and tell me what would block it."

**Do not use it** for one small edit that is easy to undo and touches no protected path or shared interface; for ordinary bug
fixes (use `q-code:debug`, `q-code:change`); for text documents; or to explain code. In a project without `.workflow/`, the skill
does not offer the installer unless you mention a card. Push, merge, deploy and production writes are outside the skill.

| Install | Command |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:card` |
| Folder install (`--folder`) | `/flow-card` (skill in `.claude/skills/flow-card/`) |

Argument hint: `[new <name> | status | gate <card> | release <card>]`.

## 2. How it works

Every command runs from the project root: `q flow <command> ...`. Whether Claude asks first follows `autonomy.level`: `standard`
(the default) runs the card commands without asking, `cautious` asks before each command that writes a file. Claude Code's own
permission prompts apply as usual. Which command reads and which writes: the table in [solo.md](references/solo.md), section 2.

| # | Step | Command |
|---|---|---|
| 1 | Create the card | Copy `<paths.cards>/_TEMPLATE/` to `<paths.cards>/<NNN>-<slug>/`; fill zones, protected paths, Acceptance, the tier `risk_class` |
| 2 | Baseline (once, before editing) | Write the way back under Rollback, then `manifest <card> --baseline --as SOLO`; without git add `--keep-copy` |
| 3 | Work in place | Only inside the card zones; for a bug fix write the failing test first and record it with `checkpoint ... --check "RED: ..."` |
| 4 | Gate, freeze | `review start <card> --as SOLO`: files outside the zones, secret scan, every `test_*.py` in the zones, every `gate.tests` command, review ticket sent and accepted |
| 5 | Review | Read-only sub-agent, then `review done <card> --as SOLO --agent "subagent:<model>" --report receipts/review-NN.md --note "PASS ..."`: records the verdict and prints what `release` will check |
| 6 | Release | `release <card> --if-safe --as SOLO --dry-run`, then without `--dry-run` |
| - | Overview | `board` (rewrites `PROGRESS.md`), `stale` (tickets waiting too long) |

A `low` card without a second round takes 5 commands (baseline, `review start`, `review done`, `release` twice), a bug
fix one `checkpoint` more. The single commands (`scope-check`, `gate`, `ticket send`, `ticket accept`, `ticket done`, `intake`) still work for
doing one part again; the joined ones check exactly what the single ones check and skip nothing.

```mermaid
flowchart TD
    A["Create card"] --> B["Baseline"]
    B --> C["Edit inside the zones"]
    C --> D["Gate: secret scan + tests"]
    D -->|FAIL| C
    D -->|PASS| E["Freeze: manifest + digest"]
    E --> F["Review by a read-only sub-agent"]
    F -->|FAIL| G["One fix round"] --> D
    F -->|PASS| H{"Protected path changed?"}
    H -->|Yes| I["Approver types the approval line"] --> J["release --if-safe"]
    H -->|No| J
```

**Tiers of a card.** `low`, `medium` and `critical` decide who reviews and what extra proof is needed; the smallest work needs no
card. Full table: [solo.md](references/solo.md), section 1. The mark of 200 lines in it is an estimate, not measured.

**Independent review.** Claude compares the current digest with the ticket's, then gives a sub-agent limited to Read, Grep and
Glob the card, the digest, the changed files and the old copy or diff, without its own reasoning. The sub-agent returns one row
per acceptance item (met, not met, cannot verify), findings with `file:line`, what it did not judge, and `PASS` or `FAIL`. The
answer is saved unchanged as the report; no report, no PASS. The command also reads the report: one that
concludes FAIL, has a row "Not met" or "FAIL", an open Critical or Major finding, or no `file:line` at all, records no PASS, and the refusal
names the line. A line that it cannot settle gives a warning. It reads tables, item lines and labels, not free prose, so read
the report too. If the digest changes during the review, the result is `OUTDATED`. A
`FAIL` gets one fix round; after two rounds on the same problem, stop and rethink the design.

**Inputs:** `.workflow/workflow.config.json`, the card's `CARD.md`, the files in the zones.
**Outputs** (in `docs/cards/<card>/` by default):

| File | Written by | Content |
|---|---|---|
| `CARD.md` | The working session (solo) | Scope, Rollback, Decisions (approval lines), Acceptance, Review, Takeover, State log |
| `baseline.manifest`, `baseline.policy.json` | `manifest --baseline` | State of the zones, release rules and `gate.tests` at the start; written once |
| `baseline.copy/` | `manifest --baseline --keep-copy` | Copy of the zones to go back to, at most 200 MB; delete it by hand |
| `handoff/H-NN.json` | `ticket` | Ticket: sender, receiver, digest, state, history, the review report with its hash |
| `receipts/gate.json` | `gate` | Digest, file list, each test command, number of tests run, last 5 lines, result |
| `receipts/review-NN.md` | The working session | The reviewer's answer, unchanged |
| `receipts/release.json` | `release` (solo) | Release result |
| `log.md` | `checkpoint`, `release` | Append-only; old lines are never edited |

## 3. Technologies used

- **One program, `q`** (Rust); the card commands need no Python. The plugin `q-core` puts `q` on the machine; there are builds for
  Windows x64 and Linux x64. Without `q` the skill says which steps cannot run and does not guess a result.
- **Python 3 is only needed for `test_*.py` files** in the zones. On a machine without Python 3 those files FAIL the gate; declare the
  test command in `gate.tests`.
- **SHA-256** for the manifest, the digest, the review report, the `gate.tests` list and the release rules.
- **The platform shell** for `gate.tests` commands: `cmd.exe` on Windows, `/bin/sh` elsewhere. Old `*.Tests.ps1` test files need
  PowerShell 7 (`pwsh`) or PowerShell 5, as set in `gate.hosts`.

## 4. Notable processing points

- **A manifest instead of a commit.** One line `<sha256>  <relative path>` per added, changed or removed file (removed: `-`). A
  renamed file counts as old path removed and new path added, so a protected file moved out still shows its old name.
- **A late baseline is noticed.** With an empty manifest (`entries: 0`), `gate` and `release` refuse. With git, when the zones were
  already edited before the baseline, the command warns and `release` lists those files again.
- **The checks are fixed at the baseline.** If `gate.tests` or the release rules change on the way, `release` asks for an approval line
  for `.workflow/workflow.config.json`. A card made with 3.1.0 needs such a line too.
- **Secret scan** on every zone file: private keys, API keys, tokens, password assignments with a value. It reports file, line and
  rule name, never the value.
- **A receipt becomes `OUTDATED`** when files, `gate.tests` or the release rules change after the gate. A PASS receipt with 0 tests run
  still means "not checked": Claude has to read the count.
- **Approval line**, one fixed form, typed by the user:
  `- <approver> <dd/MM HH:mm>: "<sentence naming digest <first 12>>" -> approves <path>[, <path>]`. When the digest changes the line is
  void. `q` compares only the paths; comparing the digest is up to Claude and you.
- **Zones.** `in-place` (default): the zone is the live path and release copies nothing. `task-folder`: the zone is a copy in a task
  folder; with `release.apply: true`, release copies it to the target, re-hashes, stops at the first mismatch and never deletes.
- **Not machine proof:** `--as`, `--agent` and the review report are written by the session. In a GitHub project, turn on branch
  protection to make the approval certain: `q` cannot know who typed the approval line.

## 5. Install

1. `/plugin marketplace add <bundle folder>` (from GitHub: `mquan1192/ai-skills`), then `/plugin install q-flow@qkit`.
2. Open a new session and type `/q-flow:card`. The first time, Claude runs `q setup plugin flow --target . --init-data` (dry run,
   writes nothing), shows the plan, and adds `--apply` only after you agree.

| Option of `q setup plugin flow` | Effect |
|---|---|
| `--mode solo\|multi` | Mode; `multi` for several sessions (skill `tasks`) |
| `--language auto\|vi\|en\|ja` | Language of the reminder line |
| `--init-data` | Card templates; existing files are never overwritten |
| `--agents-md` | Also writes `AGENTS.md` for other AI tools |
| `--folder` | Copies the skill into `.claude/`; choose this or the plugin, not both |
| `--uninstall`, `--rollback <stamp>`, `--list-backups` | Remove (add `--apply` to write), undo, list backups |

Other options, updates, moving from an old version, uninstalling: [docs/details.en.md](../../docs/details.en.md). Old cards, tickets and
logs need no change. With a `q-write` skill installed, reports use it; with a `.qkb/` folder, facts are looked up with
`q-kb:search` first.

## 6. Configuration, limits, troubleshooting, tests

**Configuration** `.workflow/workflow.config.json` (schema 3; example `config/workflow.config.example.json`):

| Key | Default | Meaning |
|---|---|---|
| `mode`, `approver` | `solo`, `owner` | Mode; name in the approval line |
| `autonomy.level` | `standard` | `cautious`: ask before each command that writes |
| `paths.cards`, `paths.trash` | `docs/cards`, `.workflow/trash` | Where cards and the trash are |
| `zones.mode`, `zones.ignore` | `in-place`; `.git`, `node_modules`, `__pycache__`, `.pytest_cache` | Zone kind; skipped folders |
| `gate.tests` | `[]` | The project's test commands, declared before the baseline |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/workflow.config.json`, `hooks/`, `migrations/` ... | Need an approval line when changed |

**Known limits:** the commands print English; the solo review relies on Claude Code's own sub-agent and does not replace a human
reviewer for sensitive changes; `release` does not run `scope-check` by itself, so a weakened test outside the zones shows only
in `scope-check`, `review start` and `review done`. In a git project, files that git ignores (such as `target/`) are only counted;
`scope-check --ignored` lists them.

**Troubleshooting**

| Symptom | Usual cause | Fix |
|---|---|---|
| The command `q` is not found | `q-core` is not installed, or the session was opened before the install | Install `q-core`, open a new session |
| Gate FAIL "no tests" | No `test_*.py` in the zones and empty `gate.tests` | Declare the project's test command; do not add an empty test |
| Gate or release reports an empty manifest | Baseline taken after the edit, or wrong zones | Get the old copy back (`git stash`), start a new card and take the baseline again |
| Gate FAIL although the test is right | Test file lacks the `if __name__ == "__main__":` block | Add it |
| Release says `OUTDATED` | Files, `gate.tests` or release rules changed after the gate | Run the gate again |
| Review `OUTDATED` | Files changed after the freeze | Close the ticket with note `OUTDATED ...`, gate and freeze again |
| `ticket done` refuses a PASS | No `--report`, or the report was used for another ticket | Save the reviewer's answer and give its path to `--report` |
| A PASS is refused because of the report | It says FAIL, "Not met", names a Critical / Major finding, or has no `file:line` | Open the line that the message names. Record `FAIL` and fix, or run the review again; do not edit the report |
| `review start` stops on files outside | Files outside the zones of the card changed | Add them to the card, or give the reason with `--outside "..."` |

**Tests:** the card commands are covered by the Rust tests of the crate `qflow` in the source repository.
