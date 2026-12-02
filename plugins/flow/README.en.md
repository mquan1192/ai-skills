English · [Tiếng Việt](README.md)

# flow: a card workflow for code and scripts, one session is enough

Version 2.1.0 · Apache License 2.0 · One of 4 independent packages in this repository ([overview](../../README.md))

## Part 1. In short (for everyone)

### What this package does for you

When you ask Claude to change code or scripts you want to know exactly what changed, whether the tests ran and who looked
it over. This package sends every change through a card: capture the state before editing, edit in place, run the
tests, freeze the final version, have a read-only sub-agent review it, and only then allow release. No git needed.
By default one Claude session does every step. For a larger project you switch on team mode: a lead hands work to
several sessions and another session checks it.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/flow-card new fix-greeting` | Creates the card, takes the baseline, asks for the allowed zone and the acceptance criteria |
| `/flow-card gate 001-fix-greeting` | Runs the card tests and the secret scan, writes a PASS or FAIL receipt |
| `/flow-card release 001-fix-greeting` | Freezes, calls a review sub-agent, previews, then releases if every condition is met |
| `/flow-card status` | Shows the progress table of cards and tickets waiting too long |
| `/flow-team`, `/flow-lead` | Team mode only: rules shared by all sessions, the lead's work |

**Diagram: one card from start to release**

```mermaid
flowchart LR
    A["flow-card new"] --> B["Baseline"]
    B --> C["Edit inside<br/>the zone"]
    C --> D["gate: tests<br/>+ secret scan"]
    D -->|FAIL| C
    D -->|PASS| E["Freeze"]
    E --> F["Review: read-only<br/>sub-agent"]
    F -->|FAIL| C
    F -->|PASS| G["release"]
```

### Install in 3 steps

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.1.0.zip`; from GitHub: `<owner>/ai-skills`)
2. `/plugin install flow@ai-skills`
3. Open a new session and type `/flow-card`. The first time Claude shows you the install plan (a dry run that writes nothing) and writes only after you agree.

Folder install (without the marketplace): `python setup/install.py --target <project folder>` to see the plan, then add
`--apply` to write. Add `--init-data` to create the sample cards folder.

Choose one: the plugin, or `--folder` (copies the skills into `.claude/skills/` and adds hook lines to `.claude/settings.json`). With the plugin enabled and `--folder` installed as well, the context hook is registered twice and its reminder may print twice.

### Check that it works

Open a new session and type `/flow-card status`. You see the progress table (empty without cards). A quick try: make a
sample card from the [example](docs/demo.vi.md) (Vietnamese); a `release` that refuses because the gate receipt is missing
shows the checks are active.

### Uninstall · Requirements

`/plugin uninstall flow@ai-skills` (folder install: `python setup/install.py --target <project folder> --uninstall --apply`, without `--apply` it is a dry run; the
cards folder, logs and configuration are kept, and the uninstall prints one "Kept" line for each). You need Claude Code and Python 3.8 or later (a Windows x64 machine without Python: the portable package `ai-skills-v2.1.0-portable.zip`, see the root README).

### For an AI asked to install this package

1. Dry run `python setup/install.py --target <project folder>` (writes nothing) and read the plan: files to write, conflicts, merges.
2. Show the user the plan, including the creation of `CLAUDE.md` or `.claude/settings.json` when the project has none, and ask whether to install.
3. Only after the user agrees run it again with `--apply`. Do not edit an existing `CLAUDE.md`, `AGENTS.md` or `.claude/settings.json` beyond the package block; install no other package.

## Part 2. Details (for technical readers)

### Where it installs

| Written to | Content | When |
|---|---|---|
| `.workflow/workflow.config.json` | Configuration (next section); an existing file keeps its values and gains missing keys | Install |
| `.workflow/scripts/` | `flow.py` and the `cardflow/` package (Python) | Install |
| `.workflow/install-record.json`, `.workflow/backup/` | Install record and backups of replaced files | Install |
| A block in `CLAUDE.md` | A short pointer to the `flow-card` skill (`AGENTS.md` is not loaded) | Install |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Card template | `--init-data`, never overwritten |
| `.workflow/hooks/` | Hook copies: `flow_common.py`, `run-hook.sh`, `lib/`; plus `flow_context.py`, `i18n/` with `--folder`; plus `flow_turnlog.py` with `--turnlog` | `--folder` or `--turnlog` |
| `AGENTS.md` | Full rules for other AI tools | `--agents-md` |
| `lead/` folder, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Templates for team mode | `--init-data --mode team` |
| `.claude/skills/flow-*`, hook lines in `.claude/settings.json` | Folder install: skills (team: plus `flow-team`, `flow-lead`) and hooks | `--folder` |

### Configuration

`.workflow/workflow.config.json` (schema 2). The common keys `mode`, `language`, `approver` can also come from `.ai-skills.json`.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo` or `team` |
| `language` | `auto` | Reply language |
| `approver` | `owner` | Name of the approver, used in the card approval line |
| `paths.*` | `docs/cards`, `docs/process`, `lead`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` | Where cards, process docs, the lead folder, scripts, logs and trash live |
| `zones.mode` | `in-place` | `in-place`: the zone is the live path; `task-folder`: the zone sits in a task folder |
| `solo.review` | `subagent` | How the review is done in solo mode |
| `gate.hosts` / `gate.tests` | `["python"]` / `[]` | Where tests run: `test_*.py` run on Python; `ps7` / `ps5` only for old `*.Tests.ps1` files. Extra declared test commands (`name`, `run`, `cwd`, `timeout_s`) |
| `release.apply` | `true` | With `task-folder`: copy the zone to the target on release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Changing these needs the approver's line |
| `context.*` | on; 200,000 / 500,000 | Context reminder thresholds (`warn_tokens`, `strong_tokens`) |
| `turnlog.enabled` | `false` | Log the time of each turn (needs `--turnlog`) |
| `integrations.*` | `auto` | Use the `writing-style` and `kb-search` skills when present |
| `team.*` | absent (solo mode) | Roles, session map, reports, sprint: added only when you choose team mode (`--mode team`, or a config already in `mode: team`), from `config/workflow.config.team.json`; existing values are never overwritten |

### Hooks

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| `UserPromptSubmit` (`flow_context.py`, in the plugin) | When context passes `warn_tokens`, then `strong_tokens`; once per level per session; silent otherwise | 160 | `context.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow_turnlog.py`, only with `--turnlog`) | Prints nothing; writes one JSON line per event, no prompt text | 0 | `turnlog.enabled: false` or remove the hook lines |

Hooks always exit 0, never block a prompt and never follow symbolic links.

The turn log (`<paths.process_log>/turns/`) holds session ids. The installer adds `log/turns/` to `.workflow/.gitignore`; if you move `paths.process_log` outside `.workflow/` in a public repository, add that folder to `.gitignore` yourself.

### Solo and team mode, use with other packages

- `solo` (default): `/flow-card` only; role `SOLO`; review by a read-only sub-agent; work in place.
- `team`: adds `/flow-team` and `/flow-lead`, roles LEAD, DOCS, BUILD, REVIEW, OPS and tickets between sessions. Switch with `mode: team` and `--init-data --mode team`.
- With other packages (optional): a `writing-style` skill is used for reports; a `.qkb/` folder makes the skills look facts up with `kb-search` first. Without them flow still works in full.

**Diagram: solo and team**

```mermaid
flowchart TB
    subgraph SOLO["solo, the default"]
        direction LR
        S1["One session<br/>flow-card"] --> S2["Review<br/>sub-agent"]
    end
    subgraph TEAM["team"]
        direction LR
        AP["Approver"] --> L["LEAD"]
        L -->|"ticket"| B["BUILD"]
        B -->|"frozen ticket"| R["REVIEW"]
        R -->|"PASS / FAIL"| L
    end
```

Roles in full (DOCS, OPS, SECRETARY) and the ticket flow: the `flow-team` README.

### Context cost

| Layer | Always on | When triggered | How to measure |
|---|---|---|---|
| Skill descriptions | Only `flow-card` (about 500 characters); `flow-team` and `flow-lead` are hand-invoked and not loaded | `SKILL.md` body (at most 150 lines) when used | `python -I -B tools/budget_check.py --plugin plugins/flow` |
| Reference files | No | Only when a skill points to them | Count bytes in `skills/*/references/` |
| `CLAUDE.md` block | At most 400 characters | Every session | `wc -c` on the block between the `ai-skills:flow` markers |
| Hook | No text below the threshold | One line of at most 160 characters | See the Hooks section |

### Upgrade and moving from old names

From the 1.x workflow bundle: run the installer again; files nobody edited are replaced (old copies go to
`.workflow/backup/`), edited files are kept and reported as conflicts. The table of old and new names is
`setup/rename-map.json`. Old skill names keep working through redirect skills created by the migrate step, until 3.0.0. Old
config still reads; old cards, tickets and logs need no change. The old `AGENTS.md` is no longer loaded automatically;
install with `--agents-md` to keep it.

### Safety

- Network: the package makes no network calls. Writes: `.workflow/`, the cards folder, a block in `CLAUDE.md`; every change has a dry-run plan first and a backup.
- The install core compares SHA-256 of files; files the user edited are never overwritten.
- Release only copies inside the project. Push, merge, deploy and production writes are outside this workflow.
- Protected paths need a line typed by the user; the AI never writes that line itself.
- Safe clean-up: `python .workflow/scripts/flow.py trash move <path>... --reason "<why>" [--by <name>] [--dry-run]` moves items to `<paths.trash>/<yyyyMMdd>/` (relative path kept, logged in `TRASH-LOG.md`). `trash list [--days N]` shows id, age and restore deadline; `trash restore <id|path>... [--dry-run]` puts items back (never overwrites, only within `trash.keep_days`, default 7); `trash purge [--days N] [--dry-run]` is the only command that deletes. Refused (nothing moved, exit 1): outside the project, the project root, `.git`, the trash, flow files (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, any symlink / junction, missing paths.
- Uninstall removes: package files nobody edited, the block in `CLAUDE.md`, the hook lines in `.claude/settings.json`, the hook state `.workflow/local/`, the pending copies `.workflow/pending/`, and folders left empty; a `CLAUDE.md` or `.claude/settings.json` the installer created is removed when it is empty afterwards.
- Uninstall keeps, with one "Kept" line each (delete by hand if unwanted): `.workflow/workflow.config.json` and the session map (your settings, reused on a new install); the cards folder, process docs, lead folder, logs and trash (your data); `--init-data` files and files you edited; `.workflow/backup/` (to undo the uninstall with `--rollback`).

### Tests

`python -I -B tests/run_tests.py` (hooks, installer, string tables, card commands) and `python -I -B tests/red_proof.py`.
Each important check (release refusals, secret scan) has a red proof: a deliberately wrong input must FAIL.

### Known limits

- From 2.1 the card commands run on Python 3.8 or later; PowerShell is not needed. Tested on Windows; macOS and Linux not tested yet.
- Script messages are in English; Vietnamese and Japanese text exists only in skills, hooks and READMEs.
- The package ships no guard hook and no organisation AI policy; `team.policy_file` in `.workflow/workflow.config.json` points to your own policy file.
- Independent review in solo mode relies on a Claude Code sub-agent; it does not replace a human check of a sensitive change.

### License and third parties

Apache License 2.0. Only the Python standard library is used; there are no third-party components.
