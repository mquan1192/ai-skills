[Tiếng Việt](README.md) · English

# flow-card: the card flow for code and script changes

Plugin `q-flow` · version 2.1.0 · skill invoked by the model or typed by the user · runs on its own (`solo` mode, the default)

## 1. What the skill does, when to use it

`flow-card` makes every code or script change go through a "card": record the state before editing (baseline), edit
inside the declared zones, run the tests (gate), freeze the final version, have a read-only sub-agent review it
independently, and only then release. Every proof ("what changed", "did the tests run", "who looked at it") lives in the
card's files; git is not needed. In `solo` mode one Claude session runs every step as role `SOLO`.

**Use it** when a change must be verified before it ships: a module, a script, a protected config file, or anything sent
outside the project. Example prompts (from the trigger tests `evals/card.triggers.json`):

- "I'm about to refactor the payment module. Set up a card, take a baseline, and make sure tests are gated before anything ships."
- "Run the gate on the checkout fix, freeze it, and get an independent review of the frozen version."
- "Do a dry-run release of the export fix and tell me what would block it."

**Do not use it** for quick edits of about 30 minutes, typo fixes, renaming one variable, explaining code or looking
things up. Text documents need no card either (`SKILL.md`, Constraints). Push, merge, deploy and production writes are
outside the skill.

| Install | Command |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:card` |
| Folder install (`--folder`) | `/flow-card` (skill in `.claude/skills/flow-card/`) |

Argument hint: `[new <name> | status | gate <card> | release <card>]`.

## 2. How it works

Every command runs from the project root: `python .workflow/scripts/flow.py <command> ...`. Only `board` and `stale`
run without asking (pre-approved in `allowed-tools` of `SKILL.md`); Claude asks the user before every other command.

| # | Step | Command |
|---|---|---|
| 1 | Create the card | Copy `<paths.cards>/_TEMPLATE/` to `<paths.cards>/<NNN>-<slug>/`; fill zones, protected paths, Acceptance |
| 2 | Baseline (once, before editing) | `manifest <card> --baseline --as SOLO` |
| 3 | Work in place | Only inside the card zones; stop points: `checkpoint <card> --as SOLO --done ... --doing ... --next ... --check ...` |
| 4 | Gate | `gate <card> --as SOLO`: secret scan, every `test_*.py` in the zones, every `gate.tests` command |
| 5 | Freeze, review | `ticket send <card> --as SOLO --to REVIEW --phase REVIEW`, `ticket accept`, sub-agent review, `ticket done --agent "subagent:<model>" --note "PASS ..."` |
| 6 | Preview | `intake <card>`, then `release <card> --if-safe --as SOLO --dry-run` |
| 7 | Release | `release <card> --if-safe --as SOLO` |
| - | Overview | `board` (rewrites `PROGRESS.md`), `stale` (tickets waiting too long) |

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

**Independent review (step 5).** Claude runs `manifest <card>` and compares the digest with the ticket's. It then starts
a sub-agent limited to Read, Grep and Glob and gives it the card, the frozen digest, the files and the acceptance list
(not its own conclusions). The sub-agent returns `PASS` or `FAIL` with findings. Claude runs `manifest <card>` again;
another digest makes the review `OUTDATED`. A `FAIL` gets one fix round; after two rounds on the same problem, stop and
rethink the design.

**Inputs:** `.workflow/workflow.config.json`, the card's `CARD.md`, the files in the zones.
**Outputs** (in `docs/cards/<card>/` by default):

| File | Written by | Content |
|---|---|---|
| `CARD.md` | The working session (solo) | Scope, Decisions (approval lines), Acceptance, Review, Takeover, State log |
| `baseline.manifest` | `manifest --baseline` | State of the zones at the start; written once |
| `handoff/H-NN.json` | `ticket` | Ticket: `card, n, from, to, phase, manifest_digest, state, agent, history[]`; a frozen ticket also holds `manifest` |
| `receipts/gate.json` | `gate` | `manifest_digest, tests, tests_sha256, policy_sha256, secrets, skipped, result, by, at` |
| `receipts/release.json` | `release` (solo) | Release result |
| `log.md` | `checkpoint`, `release` | Append-only; old lines are never edited |
| `<paths.process_docs>/PROGRESS.md` | `board` | Progress table, generated |

## 3. Technologies used

- **Python 3.8 or newer, standard library only.** `scripts/flow.py` refuses to run on Python older than 3.8. The
  package `scripts/cardflow/` uses `argparse`, `datetime`, `errno`, `fnmatch`, `hashlib`, `importlib`, `json`, `os`,
  `platform`, `re`, `shutil`, `stat`, `subprocess`, `sys`, `tempfile`, `time`.
- **SHA-256** (`hashlib`) for the manifest, the digest, `tests_sha256` and `policy_sha256` (`scripts/cardflow/core.py`, `cards.py`, `gate.py`).
- **The platform shell** for `gate.tests` commands: `cmd.exe` on Windows, `/bin/sh` elsewhere (`scripts/cardflow/gate.py`).
- **No PowerShell** since 2.1. Old `*.Tests.ps1` test files run only when `pwsh` (host `ps7`) or PowerShell 5 (`ps5`) is installed.
- **Hook** `UserPromptSubmit` (`hooks/hooks.json`) runs `hooks/flow_context.py` through `hooks/run-hook.sh` (bash; on
  Windows, Git Bash). The hook uses `json`, `os`, `re`, `sys`, `time`.
- **Installer** `setup/install.py`, built on the shared core `lib/aiskills/installer_core.py`; the Python command is chosen by `setup/pylauncher.py`.

## 4. Notable processing points

- **A manifest instead of a commit.** One line `<sha256>  <relative path>` per added, changed or removed file (removed:
  hash `-`), sorted by path. Digest = SHA-256 of the manifest text (UTF-8, LF line ends, final LF) (`cards.py`). A moved
  or renamed file counts as "old path removed + new path added", so a protected file moved out still shows its old name.
- **Gate.** Each `test_*.py` in the zones runs with the same Python as `-I -B <file>` from the project root; exit code 0
  is PASS. The file must start its tests itself (`if __name__ == "__main__": unittest.main()`). No test at all: the gate
  fails. A `gate.tests` entry has `name`, `run`, `cwd`, `timeout_s`; the receipt lists it as `cmd:<name>`.
- **Secret scan** on every zone file, reporting file, line and rule name, never the value. Rules in `core.py`: private
  key blocks, AWS keys, `sk-` API keys, GitHub and Slack tokens, Google keys, JWTs, `password=` / `token=` ... assignments
  with a value, session ids. Ticket notes and log text that look like a secret are refused too.
- **A receipt becomes `OUTDATED`** when the digest differs from the current manifest, when the `gate.tests` list changed
  after the gate (`tests_sha256`), or when the release rules of the config changed after the gate (`policy_sha256`:
  `mode`, `approver`, `solo`, `zones`, `gate.hosts`, `protected_paths`, `release`, `shared_paths`,
  `shared_paths_except`).
- **`release --if-safe` refuses** (writes nothing, exit 1) unless: gate PASS at the current digest; review PASS or
  FIX-VERIFIED at the current digest, recorded with `subagent:<model>` (or the approver's `-> waives review` line); no
  open ticket; live targets unchanged since the baseline (`task-folder` zones); every changed protected path listed on
  the card and covered by an approval line. No option skips a check.
- **Approval line**, one fixed form, matched as a whole line (`has_approval` in `cards.py`):
  `- <approver> <dd/MM HH:mm>: "<typed sentence>" -> approves <path>[, <path>]`. The user types it; Claude never writes it.
- **What is recorded, not proven:** `--as` and `--agent` are logged; the script cannot tell which session calls it
  (`cli.py`, help of `release`).
- **Zones.** `in-place` (default): the zone is the live path and release copies nothing. `task-folder`: the zone is a
  copy in a task folder; with `release.apply: true`, release copies each file to its target, re-hashes, stops at the
  first mismatch and never deletes.
- **Safe trash:** `trash move | list | restore | purge` moves files into `<paths.trash>/<yyyyMMdd>/` and writes
  `TRASH-LOG.md`; it refuses paths outside the project, `.git`, flow's own files, `protected_paths`, symlinks / junctions.

## 5. Install

**The `flow` plugin alone (solo).**

1. `/plugin marketplace add <bundle folder>` (the unzipped `qkit-v3.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit`
3. Open a new session and type `/q-flow:card` (folder install: `/flow-card`). The first time, Claude runs `python <plugin>/setup/install.py --target .`
   (dry run, writes nothing), shows the plan and runs it again with `--apply` only after the user agrees. Add
   `--init-data` for the card templates.

Folder install (no marketplace): `python setup/install.py --target <project folder> --folder`, read the plan, then add
`--apply`. Choose one route: the plugin plus `--folder` registers the context hook twice.

| `install.py` option | Effect |
|---|---|
| `--mode solo\|multi` | Mode; `multi` for several sessions (skill `tasks`); the old name `team` is accepted and turned into `multi` |
| `--language auto\|vi\|en\|ja` | Language of the reminder line |
| `--init-data` | Card templates; existing files are never overwritten |
| `--turnlog` | Optional hook that logs turn times |
| `--agents-md` | Also writes `AGENTS.md` for other AI tools |
| `--adopt` | Takes over same-name files the install record does not list (backed up) |
| `--uninstall`, `--rollback <stamp>`, `--list-backups` | Remove (add `--apply` to write, otherwise a dry run), undo, list backups |

The installer checks every plugin file against `MANIFEST.json` before writing. Exit code: 0 done or dry run, 1 error, 2 stopped.

**With the other plugins.** Optional. With a `writing-style` skill installed, reports use it; with a `.qkb/` folder,
facts are looked up with `kb-search` first (`integrations.*`, default `auto`). The common keys `mode`, `language`,
`approver` can also come from `.qkit.json` at the project root (the old name `.ai-skills.json` is still read while the new file does not exist).

**From version 1 (`q-…` names).** Skill `q-wf-card` became `flow-card`; hooks `ctxwatch.py` → `flow_context.py`,
`turnlog.py` → `flow_turnlog.py` (`setup/rename-map.json`). `python setup/migrate.py --target <project>` prints the plan
without writing; `--apply` does it (backup at every step, undo with `--rollback <stamp>`). Old names keep working through
redirect skills until 3.0.0. Old cards, tickets and logs need no change; v1 config keys are still read.

**Portable package (Windows x64).** `qkit-v3.1.0-portable.zip` carries the official embeddable Python 3.12.10
from python.org (SQLite with FTS5) and the zips of the 4 plugins; nothing to install, no admin rights. Unpack it into a
fixed folder, run `install-all.cmd --target <project folder> q-flow` (dry run), add `--apply` to write. With one plugin
name, `install-all.cmd` runs that plugin's `setup\install.py` with the bundled Python, adds `--folder` and passes the
other options on. For hooks and new terminals to use this Python:
`setx AI_SKILLS_PYTHON "<folder>\python\python.exe"`. Hooks still need bash (Git for Windows). The root README reports
installs of one plugin and of all 4 on a machine without Python on PATH.

## 6. Configuration, limits, troubleshooting, tests

**Configuration** `.workflow/workflow.config.json` (schema 3; example `config/workflow.config.example.json`):

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo` or `multi` (old name `team`) |
| `approver` | `owner` | Name in the approval line |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` ... | Cards, process docs, scripts, logs, trash |
| `zones.mode`, `zones.ignore` | `in-place`; `.git`, `node_modules`, `__pycache__`, `.pytest_cache` | Zone kind; skipped folders |
| `gate.hosts`, `gate.tests` | `["python"]`, `[]` | Where tests run; declared test commands |
| `release.apply` | `true` | `task-folder`: copy the zone to its target at release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Need an approval line when changed |
| `context.enabled`, `warn_tokens`, `strong_tokens` | `true`, 200,000, 500,000 | Thresholds of the context reminder |
| `integrations.*` | `auto` | Use `writing-style`, `kb-search` when present |

**Context hook** (`flow_context.py`): reads the tail of the session's transcript and takes `input_tokens +
cache_read_input_tokens + cache_creation_input_tokens` of the last assistant turn; above `warn_tokens`, then
`strong_tokens`, it prints one line (at most 160 characters), each level once per session; it always exits 0 and never
blocks the prompt.

**Known limits** (plugin README): tested on Windows, not yet on macOS and Linux; scripts print English; the solo review
relies on Claude Code's own sub-agent and does not replace a human reviewer for sensitive changes; no organisation AI
policy is shipped (`policy_file` points to the project's policy file).

**Troubleshooting**

| Symptom | Usual cause | Fix |
|---|---|---|
| `REFUSED: flow.py needs Python 3.8 or newer` | Old Python | Install a newer Python; on Windows try `py -3` |
| Gate FAIL "no tests" | No `test_*.py` in the zones and empty `gate.tests` | Add a test or a `gate.tests` command |
| Gate FAIL although the test is right | Test file lacks the `if __name__ == "__main__":` block | Add it |
| Release says the receipt is `OUTDATED` | Files, `gate.tests` or release rules changed after the gate | Run the gate again |
| Review `OUTDATED` | Files changed after the freeze | Close the ticket with note `OUTDATED ...`, gate and freeze again |
| Reminder printed twice | Plugin enabled and `--folder` installed | Keep one route |
| Hook exit 1 or 127 on Windows | No Git Bash | Install Git for Windows; the skill still works, only the reminder is lost |

**Tests** (from the plugin folder `plugins/q-flow/`):

```bash
python -I -B tests/run_tests.py        # hooks, installer, skills, card commands (tests/test_*.py)
python -I -B tests/red_proof.py        # deliberately broken release, gate, ticket, secret-scan code must FAIL
python -I -B tests/red_proof_trash.py  # deliberately broken trash code must FAIL
```

Run on 02/12/2026 (Windows 10, Python 3.12.6): `run_tests.py` ran 192 tests, OK, 0 skipped.
