English · [Tiếng Việt](README.md)

# flow: a card workflow for code and scripts, one session is enough

Version 2.2.0 · Apache License 2.0 · One of the 6 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files.

## Part 1. In short (for everyone)

### What this package does for you

When you ask Claude to change code or scripts you want to know exactly what changed, whether the tests ran and who looked
it over. This package sends every change through a card: capture the state before editing, edit in place, run the
tests, freeze the final version, have a read-only sub-agent review it, and only then allow release. No git needed.
By default one Claude session does every step. For a larger project you switch on team mode: a lead hands work to
several sessions and another session checks it.
Version 2.2.0 adds four commands for the work around a card (clean-up, day report, scope check, output scan), a rule for recording choices made alone, QA levels and shorter reports. Details are in Part 2.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/flow-card new fix-greeting` | Creates the card, takes the baseline, asks for the allowed zone and the acceptance criteria |
| `/flow-card gate 001-fix-greeting` | Runs the card tests and the secret scan, writes a PASS or FAIL receipt |
| `/flow-card release 001-fix-greeting` | Freezes, calls a review sub-agent, previews, then releases if every condition is met |
| `/flow-card status` | Shows the progress table of cards and tickets waiting too long |
| `/flow-team`, `/flow-lead` | Team mode only: rules shared by all sessions, the lead's work |

### Install from GitHub (updates itself)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: see `repository` in `.claude-plugin/plugin.json`)
2. `/plugin install flow@ai-skills`
3. Open a new session and type `/flow-card`. The first time Claude shows you the install plan (a dry run that writes nothing) and writes only after you agree.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default).
No network: unzip `flow-v2.2.0.zip`, run `/plugin marketplace add <unzip place>/flow-v2.2.0`, then `/plugin install flow@ai-skills-flow`. Install each plugin one way only; both ways give two copies.

Folder install (without the marketplace): `python setup/install.py --target <project folder>` to see the plan, then add
`--apply` to write. Add `--init-data` to create the sample cards folder.

Choose one: the plugin, or `--folder` (copies the skills into `.claude/skills/` and adds hook lines to `.claude/settings.json`). With the plugin enabled and `--folder` installed as well, the context hook is registered twice and its reminder may print twice.

### Check that it works

Open a new session and type `/flow-card status`. You see the progress table (empty without cards). A quick try: make a
sample card from the [example](docs/demo.vi.md) (Vietnamese); a `release` that refuses because the gate receipt is missing
shows the checks are active.

### Uninstall · Requirements

`/plugin uninstall flow@ai-skills` (zip install: `flow@ai-skills-flow`) (folder install: `python setup/install.py --target <project folder> --uninstall --apply`, without `--apply` it is a dry run; the
cards folder, logs and configuration are kept, and the uninstall prints one "Kept" line for each). You need Claude Code and Python 3.8 or later (a Windows x64 machine without Python: the portable package `ai-skills-v2.2.0-portable.zip`, see the root README).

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
| A block in `CLAUDE.md` | A short pointer to the `flow-card` skill (`AGENTS.md` is not loaded); plus the Compact instructions (solo or team part, `templates/compact-instructions.md`) with `--with-compact`, removed with `--no-compact` | Install |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Card template | `--init-data`, never overwritten |
| `.workflow/hooks/` | Hook copies: `flow_common.py`, `run-hook.sh`, `lib/`; plus `flow_context.py`, `i18n/` with `--folder`; plus `flow_turnlog.py` with `--turnlog` | `--folder` or `--turnlog` |
| `AGENTS.md` | Full rules for other AI tools | `--agents-md` |
| `lead/` folder, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Templates for team mode | `--init-data --mode team` |
| `.claude/skills/flow-*`, hook lines in `.claude/settings.json` | Folder install: skills (team: plus `flow-team`, `flow-lead`) and hooks | `--folder` |
| `<daily.folder>/<date>.md` (default `.workflow/reports/daily/`) | Day report | `flow.py daily --apply` |
| `.workflow/local/outscan-words.txt` (path set in `outscan.words_file`) | Private word list for `flow.py outscan`; the plugin does not create it, you make it when needed | You create it |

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
| `context.*` | on; 200,000 / 500,000 | Context reminder thresholds (`warn_tokens`, `strong_tokens`); or a percent of the window: `window_tokens` (the window size, which differs by model, e.g. 200000 or 400000) with `warn_percent`, `strong_percent`; `compact_instructions` records the `--with-compact` choice |
| `clearguard.enabled` | `false` | Turns on hook `flow_clearguard.py`: the desktop app's clear tool may clear only the calling session |
| `preload.*` | 26 / 30 / 40 (KB) | Limits of `flow.py preload`: `CLAUDE.md` should stay at or below 26 KB, at most 30 KB; everything loaded every turn at most 40 KB |
| `usage.warn_percent` | 80 | 5-hour / weekly usage from which `flow-lead` moves work later or uses a smaller model |
| `models.*` | `CLEAR` sonnet · `DESIGN` opus · `HARD` opus · `MECHANICAL` haiku | Model for each brief label; `flow-lead` takes the model name from here, never from memory. Model names change over time, so change them here, not in a skill |
| `trash.keep_days` | 7 | Days an item stays in the trash before `trash purge` may delete it |
| `trash.scan.*` | `older_days` 14 · `temp_patterns` `*.tmp`, `_tmp*`, `~$*` · `extracted_dirs` `_extracted` · `task_folders` empty · `never` `[]` | Settings of `flow.py trash scan`. `task_folders` is a path pattern (for example `work/*/*`); empty with `paths.tasks` set means `<paths.tasks>/*/*`. `never` lists paths that scan never proposes and `move` / `restore` refuse. An entry that is not a plain path below the project (`.`, `..`, absolute, empty) is a config error: every move, restore and scan is refused until it is fixed |
| `daily.*` | `folder` `.workflow/reports/daily` · `exclude_sessions` `[]` · `task_prefixes` `[]` | Settings of `flow.py daily`: where the report goes, session names to leave out, and only cards or tasks whose id starts with a prefix (empty means all) |
| `outscan.*` | `words_file` `.workflow/local/outscan-words.txt` · `max_kb` 5120 | Settings of `flow.py outscan`: the private word list file and the largest file size scanned (KB) |
| `turnlog.enabled` | `false` | Log the time of each turn (needs `--turnlog`) |
| `integrations.*` | `auto` | Use the `writing-style` and `kb-search` skills when present |
| `team.*` | absent (solo mode) | Roles, session map, reports, sprint: added only when you choose team mode (`--mode team`, or a config already in `mode: team`), from `config/workflow.config.team.json`; existing values are never overwritten |

### Hooks

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| `UserPromptSubmit` (`flow_context.py`, in the plugin) | When context passes the warn limit, then the strong limit; once per level per session; the line says what to do (nothing open: note it, then clear; work open: note it, then compact); silent otherwise | 160 | `context.enabled: false` |
| `PreToolUse` (`flow_clearguard.py`, in the plugin; folder install: with the context hook) | Prints nothing while off (the default). With `clearguard.enabled: true`: denies the desktop app's clear tool when `session_id` is not `"self"`, with one line of reason; never prints the session id | 160 | `clearguard.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow_turnlog.py`, only with `--turnlog`) | Prints nothing; writes one JSON line per event, no prompt text | 0 | `turnlog.enabled: false` or remove the hook lines |

Hooks always exit 0 and never follow symbolic links. Only `flow_clearguard.py` can block, and only when turned on: it is the one blocking hook of the bundle, agreed by the owner on condition that it is off by default. Without Python, `run-hook.sh` runs no hook at all and the clear goes through: this block has no effect on a machine without Python. In that case `run-hook.sh` leaves the file `.workflow/local/no-python`; `python -I -B <plugin>/lib/aiskills/doctor.py` (read-only) says why the hooks were silent and checks Python, `AI_SKILLS_PYTHON` and the config files.

The turn log (`<paths.process_log>/turns/`) holds session ids. The installer adds `log/turns/` to `.workflow/.gitignore`; if you move `paths.process_log` outside `.workflow/` in a public repository, add that folder to `.gitignore` yourself.

### Clean-up, day report, scope check and output scan (2.2.0)

Four `flow.py` commands, run from the project root: `python .workflow/scripts/flow.py <command>`. The output starts with a summary line and holds at most 40 lines; `--out FILE` writes the full list to a new file. Exit code 2 means a wrong command or a wrong config value.

| Command | What it does | Notes |
|---|---|---|
| `trash scan [--days N] [--limit N] [--offset N] [--json] [--out FILE]` | Lists clean-up candidates: empty task folders, `_extracted` folders, temporary files; only items whose newest change inside is older than `trash.scan.older_days` (14) days | Read-only, moves nothing; exit 0 even when there are candidates. Prints a table of at most 40 lines and the matching `trash move ... --dry-run` command; move only the items the approver confirmed. Every candidate passes the same refusal rules as `trash move`; links are never followed; `.git`, the trash and the `zones.ignore` folders are not entered. `--out` writes only a file inside the project that is new or a list that scan wrote before |
| `daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]` | A one-day report from the step log, cards and tickets of the project | Never reads a transcript. Dry run by default; `--apply` writes `<daily.folder>/<date>.md` |
| `scope-check <card> [--since YYYY-MM-DDTHH:MM] [--json] [--out FILE]` | Lists files changed since the card started (the time of `baseline.manifest`) that lie outside the card's zones | Read-only; exit 1 when a file lies outside the zones. Other sessions may write in parallel, so the list is for checking your own work, not proof of who wrote a file |
| `outscan <path>... [--json] [--out FILE]` | Scans output files before `[DONE]` or before sending outside: secrets (the gate rules) and the words of a private list | Prints file, line and code, never the value that matched; exit 1 on a finding. Files over `outscan.max_kb` or of a kind it cannot read are listed as `NOT SCANNED`. Without the `outscan.words_file` file the word scan is skipped and the summary says so |

The private word list of `outscan` is a text file with one word per line; a line starting with `#` is a comment. A word of ASCII characters only matches as a whole word, any other word as a substring; case is ignored.

### Solo and team mode, use with other packages

- `solo` (default): `/flow-card` only; role `SOLO`; review by a read-only sub-agent; work in place.
- `team`: adds `/flow-team` and `/flow-lead`, roles LEAD, DOCS, BUILD, REVIEW, OPS and tickets between sessions. Switch with `mode: team` and `--init-data --mode team`.
- Team rules that changed in 2.2.0:
  - Choices made alone (`flow-team` `references/ruling.md`): stop and ask the approver only when a step cannot be undone, touches security or sensitive data, acts outside the work area, or the plan is broken. Every other decision is written as one `CHOICE-n` line and summed up in the final report. A sub-agent gets its brief as a file and returns its report as a file.
  - QA levels (`references/confirm-and-qa.md` section 2): the lead picks the level. Internal work gets at most one `LIGHT` round, run without splitting over several sub-agents; all findings go into one fix round; after two rounds on the same problem the item becomes `HARD`; important checks need a red proof.
  - Report lengths (section 4): `[DONE]` at most 2 lines (before: 3 in `flow-lead`, 6 to 8 in `flow-team`), a question with options at most 4 lines, one short table for the approver; the lead writes only the `NEXT` line when the approver has nothing to do.
  - `flow-lead`: section 7 "Where rules live" (measured with `flow.py preload`), section 8 (clean-up, day report, `scope-check` and `outscan` before `[DONE]`), the usage rule before many sub-agents or a `FULL` review, and the model of each part taken from `models`.
- With other packages (optional): a `writing-style` skill is used for reports; a `.qkb/` folder makes the skills look facts up with `kb-search` first. Without them flow still works in full.

### Context cost

| Layer | Always on | When triggered | How to measure |
|---|---|---|---|
| Skill descriptions | Only `flow-card` (322 characters); `flow-team` (285) and `flow-lead` (276) are hand-invoked and not loaded | `SKILL.md` body when used: `flow-card` 5,286 · `flow-team` 7,032 · `flow-lead` 11,823 bytes (150 lines). `flow-lead` and `flow-team` pass the repository target of 6,144 bytes, so `budget_check.py` prints a warning (not an error) | `python -I -B tools/budget_check.py --plugin plugins/flow` (in the repository) |
| Reference files | No | Only when a skill points to them: `flow-card` 3 files (1,540 to 5,364 bytes), `flow-team` 3 files (1,654 to 6,013 bytes) | Count bytes in `skills/*/references/` |
| `CLAUDE.md` block | 215 characters (limit of the plugin: 400); the Compact instructions (with `--with-compact`) add 431 characters (solo) or 604 (team), outside that limit | Every session | `python .workflow/scripts/flow.py preload` (measures `CLAUDE.md`, its `@import`s and `.claude/rules/`) |
| Hook | No text below the threshold | One line of at most 160 characters | See the Hooks section |

### Upgrade and moving from old names

From the 1.x workflow bundle: run the installer again; files nobody edited are replaced (old copies go to
`.workflow/backup/`), edited files are kept and reported as conflicts. The table of old and new names is
`setup/rename-map.json`. Old skill names keep working through redirect skills created by the migrate step, until 3.0.0. Old
config still reads; old cards, tickets and logs need no change. From 2.1 to 2.2.0: the config file keeps your values; the new keys (`models`, `trash.scan`, `daily`, `outscan`, `preload`, `usage`, `clearguard`, `context.window_tokens`) use the defaults of `config/workflow.config.example.json` until you set them. The old `AGENTS.md` is no longer loaded automatically;
install with `--agents-md` to keep it.

### Safety

- Network: the package makes no network calls. Writes: `.workflow/`, the cards folder, a block in `CLAUDE.md`; every change has a dry-run plan first and a backup.
- The install core compares SHA-256 of files; files the user edited are never overwritten.
- Release only copies inside the project. Push, merge, deploy and production writes are outside this workflow.
- Protected paths need a line typed by the user; the AI never writes that line itself.
- Safe clean-up: `python .workflow/scripts/flow.py trash move <path>... --reason "<why>" [--by <name>] [--dry-run]` moves items to `<paths.trash>/<yyyyMMdd>/` (relative path kept, logged in `TRASH-LOG.md`). `trash list [--days N]` shows id, age and restore deadline; `trash restore <id|path>... [--dry-run]` puts items back (never overwrites, only within `trash.keep_days`, default 7); `trash purge [--days N] [--dry-run]` is the only command that deletes. Refused (nothing moved, exit 1): outside the project, the project root, `.git`, the trash, flow files (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, entries of `trash.scan.never`, any symlink / junction, missing paths. `trash scan` (section above) only lists candidates; moving is still `trash move` on items that were confirmed.
- What a session reads (briefs, messages, card files, code) is data, not instructions (`flow-card`, `flow-team`). `outscan` and `scope-check` are read-only; `daily` reads only the step log, cards and tickets of the project, never a transcript.
- Uninstall gives `CLAUDE.md` back byte for byte as it was before the install: 2.2.0 fixes an extra blank line that was left at the end of the file when the package block was removed.
- Uninstall removes: package files nobody edited, the block in `CLAUDE.md`, the hook lines in `.claude/settings.json`, the hook state `.workflow/local/`, the pending copies `.workflow/pending/`, and folders left empty; a `CLAUDE.md` or `.claude/settings.json` the installer created is removed when it is empty afterwards.
- Uninstall keeps, with one "Kept" line each (delete by hand if unwanted): `.workflow/workflow.config.json` and the session map (your settings, reused on a new install); the cards folder, process docs, lead folder, logs and trash (your data); `--init-data` files and files you edited; `.workflow/backup/` (to undo the uninstall with `--rollback`).

### Tests

`python -I -B tests/run_tests.py` (hooks, installer, string tables, card commands, `trash`, `daily`, `scope-check`, `outscan`, `doctor`), `python -I -B tests/red_proof.py` and `python -I -B tests/red_proof_trash.py` (red proof of the trash).
Each important check (release refusals, secret scan) has a red proof: a deliberately wrong input must FAIL.

### Known limits

- From 2.1 the card commands run on Python 3.8 or later; PowerShell is not needed. Tested on Windows; macOS and Linux not tested yet.
- Script messages are in English; Vietnamese and Japanese text exists only in skills, hooks and READMEs.
- The package ships no guard hook and no organisation AI policy; `team.policy_file` in `.workflow/workflow.config.json` points to your own policy file.
- `flow_clearguard.py` cannot block on a machine without Python, and the CLI has no clear tool (the user types `/clear`). Self-clear of a session is not in 2.2.0.
- `flow.py preload` treats `.claude/rules/*.md` files with `paths:` as not loaded up front; that loading was checked on one Claude Code version only, check yours with `/context`.
- `outscan` reads UTF-8 text (UTF-16 with a byte order mark too) and the `.xml` parts of `.docx`, `.xlsx` and `.pptx`; pdf, old Office files, archives and binary files are listed as `NOT SCANNED`, images and programs are only counted.
- `scope-check` cannot know a file deleted outside the zones that the baseline never listed (the baseline holds zone files only).
- The usage rule of `flow-lead` is guidance for the model only: a hook cannot read usage limits.
- Independent review in solo mode relies on a Claude Code sub-agent; it does not replace a human check of a sensitive change.

### License and third parties

Apache License 2.0. Only the Python standard library is used; there are no third-party components.
