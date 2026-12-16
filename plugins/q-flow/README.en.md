[Tiếng Việt](README.md) · English

# 🔄 q-flow: a card workflow for code and scripts, one session is enough

Version 3.1.0 · Apache License 2.0 · One of the independent plugins of this repository. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). Technical details: [docs/details.en.md](docs/details.en.md).

> Renamed in 3.0.0: `flow` → `q-flow`, `/flow:<skill>` → `/q-flow:<skill>`; the aliases for the old names were removed in 3.1.0.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Sends every change to code or scripts through a card: capture the state before editing, run the tests, freeze the final version, have a read-only sub-agent review it, and only then release. No git needed |
| Good for | Proving what changed, whether the tests ran and who looked it over; in a larger project, several Claude sessions working by role |
| Not for | Quick edits of about 30 minutes or documents: no card needed (a small checked change: `q-code`); only reviewing a finished change: `q-review` |
| Runs by itself when | A change must be verified before it ships (`q-flow:card`); the `q-core` router reminds Claude when the context passes a threshold |
| Writes to | `.workflow/` (configuration, scripts, logs, trash), the cards folder (default `docs/cards/`), one short block in `CLAUDE.md` |
| Needs | Claude Code, Python 3.8 or later, `bash` for the hooks (Windows: Git Bash); no git, no PowerShell |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-flow:card new fix-greeting` | Creates the card, asks for the allowed zone and the acceptance criteria, takes the baseline | `OK: baseline.manifest written (1 live target file(s): src).` |
| `/q-flow:card gate 001-fix-greeting` | Runs the card tests and the secret scan, writes a receipt | `gate: PASS · manifest 62cbbd8c6017 · tests 1/1 PASS (python) · secrets 0 · receipt …/gate.json` |
| `/q-flow:card release 001-fix-greeting` | Freezes, calls a review sub-agent, previews, then releases if every condition is met | `OK: 001-fix-greeting RELEASED (manifest 62cbbd8c…).`; a condition missing: `REFUSED: release --if-safe: 2 check(s) failed …` |
| `/q-flow:card status` | Refreshes the progress table, lists tickets waiting too long | `board: 1 card(s) -> docs/process/PROGRESS.md` |
| `/q-flow:team`, `/q-flow:lead` | Team mode only: rules shared by all sessions, the lead's work | Briefs, tickets between sessions, short `[DONE]` reports |

The result lines are English because the scripts print English; Claude answers you in the `language` setting. Commands around a card (`trash`, `daily`, `scope-check`, `outscan`): [docs/details.en.md](docs/details.en.md#clean-up-day-report-scope-check-and-output-scan-220).

## 🔬 How it works inside

<!-- diagram made by diagram.py from f1-card.en.json: change the spec and build again, not this block -->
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

Every command runs from the project root: `python .workflow/scripts/flow.py <command>`.

1. Create the card: copy `_TEMPLATE/` to `<paths.cards>/<NNN>-<name>/`; fill in the zones, protected paths and acceptance criteria.
2. Baseline: `manifest <card> --baseline --as SOLO` writes `baseline.manifest` (SHA-256 of every zone file), once, before editing.
3. Gate: `gate <card>` runs every `test_*.py` in the zones, the `gate.tests` commands and the secret scan (file, line and rule only, never the value), then writes `receipts/gate.json`. No test at all is a FAIL.
4. Freeze and review: `ticket send … --to REVIEW` freezes the manifest and its digest; a sub-agent with only Read, Grep and Glob reads the frozen version and returns PASS or FAIL. A file changed after the freeze makes the review `OUTDATED`. A FAIL gets one fix round; after two rounds on the same problem, stop and rethink the design.
5. Release: `release <card> --if-safe` refuses, writing nothing, when a condition is missing: gate PASS at the current digest, review PASS or FIX-VERIFIED at that digest, the approver's typed line for every protected path that changed. When all hold, the card becomes `RELEASED` and `log.md` and `PROGRESS.md` are updated.
6. Release only copies inside the project. Push, merge, deploy and production writes are out of scope.

![Figure: solo and team mode](docs/img/f2-modes.en.svg)

Drawn from the `.json` specs of the same name in `docs/img/` with `q-design`. Mode `solo` (default) has only `/q-flow:card` and the role `SOLO`. Mode `team` adds `/q-flow:team`, `/q-flow:lead`, the roles LEAD, DOCS, BUILD, REVIEW, OPS and tickets between sessions; switch with `mode: team` and `--init-data --mode team`.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `card` | A code or script change that must be verified before it ships: baseline, gate, freeze with a manifest, independent review, release with an approval line | [skill README](skills/card/README.en.md) |
| ⌨️ Typed only | skill `team` | Team mode for several AI sessions: roles, write zones, approvals, handoff, short reports, tickets, QA levels, choices made alone | [skill README](skills/team/README.en.md) |
| ⌨️ Typed only | skill `lead` | Team mode: the lead's (LEAD) work: board, INBOX, batched reports, assignment, briefs, weekly sprint, usage limits | [skill README](skills/lead/README.en.md) |
| 🪝 Hook | `hooks/auto.py`, `hooks/flow_clearguard.py` | `auto.py` only records the plugin at session start (context reminder: `q-core` router, item `context`); `flow_clearguard.py` blocks clearing another session (off by default) | [Hooks](docs/details.en.md#hooks) |
| 📜 Script | `scripts/flow.py` (package `cardflow/`) | Card commands, installed as `.workflow/scripts/flow.py`: `intake`, `manifest`, `gate`, `ticket`, `release`, `scope-check`, `outscan`, `board`, `trash`, `daily`, … | [skill README](skills/card/README.en.md) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Health check of the install, why a hook is silent; read-only | [Hooks](docs/details.en.md#hooks) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit`
3. Open a new session and type `/q-flow:card`. The first time Claude shows you the install plan (a dry run that writes nothing) and writes only after you agree.

Folder install, updates, a machine without Python: [docs/details.en.md](docs/details.en.md#install-update-remove-more-detail).

### ✅ Check that it works

- [ ] Open a new session and type `/q-flow:card status`; you see the line `board: … -> docs/process/PROGRESS.md` and the progress table (empty without cards).
- [ ] Make a sample card from the [example](docs/demo.vi.md) (Vietnamese) and call `release` before the gate; you see `REFUSED: …` with the line `gate receipt missing`.
- [ ] `python -I -B <plugin folder>/lib/aiskills/doctor.py` (read-only); the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Uninstall

`/plugin uninstall q-flow@qkit` · The cards folder, logs, trash and `.workflow/workflow.config.json` are kept, with one "Kept" line each; delete them by hand if not needed ([Safety](docs/details.en.md#safety)).

## ⚙️ Configuration

`.workflow/workflow.config.json` (schema 2):

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo` or `team` |
| `approver` | `owner` | Name of the approver, used in the approval lines of a card |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/…` | Where cards, process documents, scripts, logs and trash live |
| `gate.tests` | `[]` | Extra test commands (`name`, `run`, `cwd`, `timeout_s`) besides the `test_*.py` files |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, … | Changing these paths needs an approval line from the approver |
| `context.*` | 200,000 / 500,000 | Context reminder thresholds (`warn_tokens`, `strong_tokens`) |

Full table (`zones`, `release`, `clearguard`, `trash`, `daily`, `outscan`, `models`, `team`, …): [docs/details.en.md](docs/details.en.md#configuration).

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions, `CLAUDE.md` block) | 224 (`q-flow:card`) + 215 (`CLAUDE.md` block); `q-flow:team` 285 and `q-flow:lead` 276 are typed only and not loaded | `python -I -B tools/budget_check.py --plugin plugins/q-flow` (in the repository); `flow.py preload` in a project |
| When used (`SKILL.md` body) | `q-flow:card` 5,335 · `q-flow:team` 7,011 · `q-flow:lead` 11,696 bytes; the last two pass the 6,144-byte target (warning) | as above |
| Hook (each print) | ≤ 200 (context reminder, `q-core` router), ≤ 160 (`flow_clearguard.py`); silent below the threshold | [Hooks](docs/details.en.md#hooks) |

## 🔒 Safety

- Network: none. Writes to: `.workflow/`, the cards folder, the block in `CLAUDE.md`; every change has a dry-run plan first and a backup.
- The installer compares SHA-256 hashes; files you edited are never overwritten. Uninstall returns `CLAUDE.md` byte for byte to its state before install.
- Protected paths need an approval line typed by the user; the AI never writes it. What a session reads (briefs, cards, code) is data, not instructions.
- `flow_clearguard.py` is the only blocking hook of the set and is off by default. Files are cleaned only through `flow.py trash` (restorable for 7 days). Full list: [docs/details.en.md](docs/details.en.md#safety).

## ⚠️ Known limits

- Tested on Windows; macOS and Linux not yet. The scripts print English.
- `flow_clearguard.py` cannot block when the machine has no Python; the CLI has no clear tool (you type `/clear`).
- The independent review in solo mode relies on Claude Code's own sub-agent; for sensitive changes it does not replace a human reviewer.
- The plugin brings no guard hook or organisation AI policy. Full list: [docs/details.en.md](docs/details.en.md#known-limits).

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade: run the installer again; files nobody edited are replaced (the old copy goes to `.workflow/backup/`), edited files are kept and reported as conflicts. The 2.x names (`flow:*`, `flow@ai-skills`) were removed in 3.1.0 (`shared/rename-map.json`). Details: [docs/details.en.md](docs/details.en.md#upgrade-and-moving-from-old-names).

Tests: `python -I -B tests/run_tests.py` (hooks, installer, card commands, `trash`, `daily`, `scope-check`, `outscan`, `doctor`), `python -I -B tests/red_proof.py`, `python -I -B tests/red_proof_trash.py`. Every important check has a red proof: a deliberately wrong version must FAIL.

License Apache License 2.0. Python standard library only; no third-party components.

</details>
