[Tiếng Việt](README.md) · English

# 🔄 q-flow: a card workflow for code and scripts, one session is enough

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). Technical details: [docs/details.en.md](docs/details.en.md).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Sends every change to code or scripts through a card: capture the state before editing, run the tests, freeze the final version, have a read-only sub-agent review it, and only then release. No git needed |
| Good for | Proving what changed, whether the tests ran and who looked it over; in a larger project, several Claude sessions sharing tasks by file, without roles |
| Not for | Quick edits of about 30 minutes or documents: no card needed (a small checked change: `q-code`); only reviewing a finished change: `q-review` |
| Runs by itself when | A change must be verified before it ships (`q-flow:card`); the `q-core` router reminds Claude when the context passes a threshold |
| Writes to | `.workflow/` (configuration, logs, trash), the cards folder (default `docs/cards/`), one short block in `CLAUDE.md` |
| Needs | Claude Code on Windows x64 or Linux x64, the `q-core` plugin (it carries the `q` program); no git. Python 3 only when a card has `test_*.py` tests |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-flow:card new fix-greeting` | Creates the card, asks for the allowed zone and the acceptance criteria, takes the baseline | `OK: baseline.manifest written (1 live target file(s): src).` |
| `/q-flow:card gate 001-fix-greeting` | Runs the card tests and the secret scan, writes a receipt | `gate: PASS · manifest 62cbbd8c6017 · tests 1/1 PASS (python) · secrets 0 · receipt …/gate.json` |
| `/q-flow:card release 001-fix-greeting` | Freezes, calls a review sub-agent, previews, then releases if every condition is met | `OK: 001-fix-greeting RELEASED (manifest 62cbbd8c…).`; a condition missing: `REFUSED: release --if-safe: 2 check(s) failed …` |
| `/q-flow:card status` | Refreshes the progress table, lists tickets waiting too long | `board: 1 card(s) -> docs/process/PROGRESS.md` |
| `/q-flow:require "export orders to a file"` | Asks with choices, writes requirements, an error table and acceptance criteria; no code | `Requirements_<name>_<date>.md`; its first line says whether it is ready for a card |
| `/q-flow:plan make spec.md` | A project plan for people: WBS, effort and dates as CSV, then the check | The CSV file and `plan-check: OK` or a list of `FAIL` lines |
| `/q-flow:tasks claim T-01` | `multi` mode only: claim a task in `.workflow/tasks/`, hold its lease, note progress, report done | `OK: task T-01 claimed by s1 until … TOKEN …`; overlapping write set: `REFUSED: …` |

`q` prints English; Claude answers you in the `language` setting. Commands around a card (`trash`, `daily`, `scope-check`, `skills`, `outscan`): [docs/details.en.md](docs/details.en.md#clean-up-day-report-scope-check-and-output-scan-220).

## 🔬 How it works inside

<!-- diagram made by q design diagram from f1-card.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "Life of a card"
---
stateDiagram-v2
    state "Baseline" as base
    base : • manifest --baseline (written once)
    state "Edit inside the zones" as edit
    edit : • checkpoint at stop points
    state "Gate" as gate
    gate : • secret scan + tests
    gate : • receipt gate.json
    state "Frozen" as frozen
    frozen : • manifest + digest
    state "Review" as review
    review : • read-only sub-agent
    review : • PASS / FAIL at the digest
    state "RELEASED" as released
    released : • release --if-safe
    [*] --> base : create card
    base --> edit
    edit --> gate
    gate --> edit : FAIL
    gate --> frozen : PASS
    frozen --> review
    review --> edit : FAIL: one fix round
    review --> released : PASS, all checks met
    released --> [*]
```

Every command runs from the project root: `q flow <command>`.

1. Create the card: copy `_TEMPLATE/` to `<paths.cards>/<NNN>-<name>/`; fill in the zones, protected paths and acceptance criteria.
2. Baseline: `manifest <card> --baseline --as SOLO` writes `baseline.manifest` (SHA-256 of every zone file), once, before editing; the set of checks is locked from here on too.
3. Gate: `gate <card>` runs every `test_*.py` in the zones, the `gate.tests` commands and the secret scan (file, line and rule only, never the value), then writes `receipts/gate.json`. No test at all, or no file changed since the baseline, does not pass.
4. Freeze and review: `review start` runs the gate and freezes the manifest and its digest; a sub-agent with only Read, Grep and Glob reads the frozen version and returns PASS or FAIL; a PASS ticket must carry a report that does not contradict it. A file changed after the freeze makes the review `OUTDATED`. A FAIL gets one fix round; after two rounds on the same problem, stop and rethink the design.
5. Release: `release <card> --if-safe` refuses, writing nothing, when a condition is missing: gate PASS at the current digest, review PASS or FIX-VERIFIED at that digest, the approver's typed line for every protected path that changed. When all hold, the card becomes `RELEASED` and `log.md` and `PROGRESS.md` are updated.
6. Release only copies inside the project. Push, merge, deploy and production writes are out of scope.

Mode `solo` (default) uses `/q-flow:card` with the role `SOLO`. Mode `multi` (old name `team`, changed by the installer) adds `/q-flow:tasks`: several sessions without roles, one folder `.workflow/tasks/<ID>/` per task, atomic claims, leases, stop orders, takeover; cards keep the step labels LEAD, BUILD, REVIEW. Switch with `mode: multi`.

![Modes solo and multi](docs/img/f2-modes.en.svg)

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `card` | A code or script change that must be verified before it ships: baseline, gate, freeze with a manifest, independent review, release with an approval line | [skill README](skills/card/README.en.md) |
| ⌨️ Typed only | skill `tasks` | `multi` mode: create and claim tasks by file, leases, stop orders, takeover, check levels, decision table, model tiers, one task through the API (paid) | [skill README](skills/tasks/README.en.md) |
| ⌨️ Typed only | skill `require` (beta) | Settles the requirements before a card | [SKILL.md](skills/require/SKILL.md) |
| ⌨️ Typed only | skill `plan` | Project plan and weekly issue table | [skill README](skills/plan/README.en.md) |
| 🪝 Hook | `flow-clearguard` | Blocks clearing another session (off by default). The context reminder comes from the `q-core` router (item `context`). Installer options: `--turnlog`, `--donewatch`. A folder install has no hooks in the cloud threads of Projects | [Hooks](docs/details.en.md#hooks) |
| 📜 Script | `q flow` | Card and task commands: `intake`, `manifest`, `gate`, `ticket`, `review`, `release`, `scope-check`, `outscan`, `board`, `trash`, `daily`, `skills`, `plan-check`, `raid-check`, `task`, … | [skill README](skills/card/README.en.md) |
| 🩺 doctor | `q doctor` | Health check of the install, why a hook is silent; read-only | [Hooks](docs/details.en.md#hooks) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit` (`q-core` comes with it)
3. Open a new session and type `/q-flow:card`. The first time Claude shows you the install plan (a dry run that writes nothing) and writes only after you agree.

Folder install, updates: [docs/details.en.md](docs/details.en.md#install-update-remove-more-detail).

### ✅ Check that it works

- [ ] Open a new session and type `/q-flow:card status`; you see the line `board: … -> docs/process/PROGRESS.md` and the progress table (empty without cards).
- [ ] Make a sample card from the [example](docs/demo.vi.md) (Vietnamese) and call `release` before the gate; you see `REFUSED: …` with the line `gate receipt missing`.
- [ ] `q doctor` (read-only); the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Uninstall

`/plugin uninstall q-flow@qkit` · The part in the project: `q setup plugin flow --target <project> --uninstall --apply`. Cards, logs, trash and configuration are kept; delete them by hand if not needed ([Safety](docs/details.en.md#safety)).

## ⚙️ Configuration

`.workflow/workflow.config.json` (schema 3):

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo` or `multi` (old name `team`) |
| `approver` | `owner` | Name of the approver, used in the approval lines of a card |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/…` | Where cards, process documents, logs and trash live |
| `gate.tests` | `[]` | Extra test commands (`name`, `run`, `cwd`, `timeout_s`) besides the `test_*.py` files |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, … | Changing these paths needs an approval line from the approver |
| `context.*` | 200,000 / 500,000 | Context reminder thresholds (`warn_tokens`, `strong_tokens`) |

Full table (`zones`, `release`, `clearguard`, `trash`, `daily`, `outscan`, `tasks`, `tiers`, `autonomy`, `api`, …): [docs/details.en.md](docs/details.en.md#configuration).

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions, `CLAUDE.md` block) | 296 (`q-flow:card`) + 277 (`CLAUDE.md` block); `q-flow:tasks` 366 is typed only and not loaded | `qdev budget-check --plugin plugins/q-flow` (in the repository); `q flow preload` in a project |
| When used (`SKILL.md` body) | `q-flow:card` 6,158 · `q-flow:tasks` 6,555 · `q-flow:require` 6,491 · `q-flow:plan` 6,141 bytes; the target is 6,144 bytes | as above |

## 🔒 Safety

- Network: only `ma-run run` (paid API, off by default) and `repo-check`, `autonomy merge` (they read GitHub through `gh`). Writes to: `.workflow/`, the cards folder, the block in `CLAUDE.md`; every change has a dry-run plan first and a backup.
- The installer compares SHA-256 hashes; files you edited are never overwritten. Uninstall returns `CLAUDE.md` byte for byte to its state before install.
- Protected paths need an approval line typed by the user; the AI never writes it. What a session reads (briefs, cards, code) is data, not instructions.
- `flow-clearguard` is the only blocking hook of the set and is off by default. Files are cleaned only through `q flow trash` (restorable for 7 days). Full list: [docs/details.en.md](docs/details.en.md#safety).

## ⚠️ Known limits

- Windows x64 and Linux x64 only (macOS: stay on 3.1.0). `q` prints English.
- `flow-clearguard` cannot block without `q`; the CLI has no clear tool (you type `/clear`).
- The independent review in solo mode relies on Claude Code's own sub-agent; for sensitive changes it does not replace a human reviewer. `q` cannot know who typed an approval line: in a GitHub project turn on branch protection.
- The plugin brings no guard hook or organisation AI policy. Full list: [docs/details.en.md](docs/details.en.md#known-limits).

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade: run the installer again; files you edited are kept. Details: [docs/details.en.md](docs/details.en.md#upgrade-and-moving-from-old-names).

Tests: `cargo test --locked -p qflow` (in `rust/`); cases for a real session are in `tests/smoke/`.

License Apache License 2.0. The plugin carries no third-party code.

</details>
