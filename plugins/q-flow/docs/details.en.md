[Tiếng Việt](details.md) · English

# flow: technical details

This page holds the detail of the [plugin README](../README.en.md): folder install, where it writes, all settings, hooks, the commands around a card, `multi` mode, upgrade, safety, tests and limits. Paths are from the plugin folder (`plugins/q-flow/`) unless they say they are in the project.

## Install, update, remove: more detail

- Update: `/plugin marketplace update qkit`, or turn on auto-update for `qkit` in `/plugin` (off by default).
- Put the configuration and the `CLAUDE.md` block into a project: `q setup plugin flow --target <project folder>` to see the plan, then add `--apply` to write. Add `--init-data` to create the sample cards folder. Add `--folder` for a folder install without the marketplace.
- Choose one: the plugin, or `--folder` (copies the skills into `.claude/skills/` and the `q` program into `.claude/qkit/bin/`, and adds hook lines to `.claude/settings.json`). With the plugin enabled and `--folder` installed as well, the context hook is registered twice and its reminder may print twice.
- Needs: Claude Code on Windows x64 or Linux x64 and the `q` program (it comes with the `q-core` plugin). Python 3 on PATH is needed only when the zones of a card hold `test_*.py` files: `q` still uses Python to run them. Without Python the gate FAILs; declare the test command in `gate.tests` instead.
- Remove it from a project: `q setup plugin flow --target <project folder> --uninstall --apply`; without `--apply` it is a dry run. The cards folder, logs and configuration are kept, and the uninstall prints one "Kept" line for each (details: the Safety section).
- A quick try: make a sample card from the [example](demo.vi.md) (Vietnamese); a `release` that refuses because the gate receipt is missing shows the checks are active. Process diagrams for solo and `multi`: [process.vi.md](process.vi.md) (Vietnamese).

For an AI asked to install this package:

1. Dry run `q setup plugin flow --target <project folder>` (writes nothing) and read the plan: files to write, conflicts, merges.
2. Show the user the plan, including the creation of `CLAUDE.md` or `.claude/settings.json` when the project has none, and ask whether to install.
3. Only after the user agrees run it again with `--apply`. Do not edit an existing `CLAUDE.md`, `AGENTS.md` or `.claude/settings.json` beyond the package block; install no other package.

Version 2.2.0 added four commands for the work around a card (clean-up, day report, scope check, output scan; section "Clean-up, day report, scope check and output scan" below), a rule for recording choices made alone, QA levels and shorter reports. Version 4.0.0 moved the team rules into the skill `q-flow:tasks` (section "Solo and multi mode").

## Where it installs

| Written to | Content | When |
|---|---|---|
| `.workflow/workflow.config.json` | Configuration (next section); an existing file keeps its values and gains missing keys | Install |
| `.workflow/models.json`, `.workflow/prices.json`, `.workflow/agents/agent.json` | Model table by tier, price table and agent template for `q flow ma-run` | Install |
| `.workflow/install-record.json`, `.workflow/backup/` | Install record and backups of replaced files | Install |
| A block in `CLAUDE.md` | A short pointer to the `q-flow:card` skill (`AGENTS.md` is not loaded); plus the Compact instructions (solo or `multi` part, `templates/compact-instructions.md`) with `--with-compact`, removed with `--no-compact` | Install |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Card template | `--init-data`, never overwritten |
| `.claude/qkit/bin/` | The `q` program that the hook lines of the project call. The Python scripts of 3.x in `.workflow/scripts/` and `.workflow/hooks/` are removed on update (with a backup; files you edited are kept) | `--folder`, `--turnlog` or `--donewatch` |
| `AGENTS.md` | Full rules for other AI tools | `--agents-md` |
| `lead/` folder, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Templates for `multi` mode (the step labels of a card still use `ROLES.md`) | `--init-data --mode multi` |
| `.claude/skills/flow-*`, hook lines in `.claude/settings.json` | Folder install: skills (`multi` mode: plus `q-flow:tasks`, folder `flow-tasks`) and hooks | `--folder` |
| `<daily.folder>/<date>.md` (default `.workflow/reports/daily/`) | Day report | `q flow daily --apply` |
| `.workflow/local/outscan-words.txt` (path set in `outscan.words_file`) | Private word list for `q flow outscan`; the plugin does not create it, you make it when needed | You create it |

## Configuration

`.workflow/workflow.config.json` (schema 3, from Q Kit 4.0.0; a schema 1 or 2 config is moved by the installer, see Upgrade). The common keys `mode`, `language`, `approver` can also come from `.qkit.json` (the old name `.ai-skills.json` is still read while the new file does not exist).

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo` or `multi`; the old value `team` is changed to `multi` by the installer |
| `language` | `auto` | Reply language |
| `approver` | `owner` | Name of the approver, used in the card approval line |
| `paths.*` | `docs/cards`, `docs/process`, `docs/process/roles`, `lead`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` | Where cards, process docs, step-label docs, the `lead/` folder, old scripts (the key stays so that a 3.x config still reads), logs and trash live (`paths.tasks` stays empty: tasks live in `tasks.dir`) |
| `zones.mode` | `in-place` | `in-place`: the zone is the live path; `task-folder`: the zone sits in a task folder |
| `solo.review` | `subagent` | How the review is done in solo mode |
| `gate.hosts` / `gate.tests` | `["python"]` / `[]` | Where tests run: `test_*.py` run on Python; `ps7` / `ps5` only for old `*.Tests.ps1` files. Extra declared test commands (`name`, `run`, `cwd`, `timeout_s`) |
| `release.apply` | `true` | With `task-folder`: copy the zone to the target on release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Changing these needs the approver's line |
| `context.*` | on; 200,000 / 500,000 | Context reminder thresholds (`warn_tokens`, `strong_tokens`); `warn_tokens` is also the one mark at which `task claim` refuses; `require_tokens` (default `false`): `task claim` and `task takeover` take `--context unknown` only with `--reason`; or a percent of the window: `window_tokens` (the window size, which differs by model, e.g. 200000 or 400000) with `warn_percent`, `strong_percent`; `compact_instructions` records the `--with-compact` choice |
| `clearguard.enabled` | `false` | Turns on hook `flow-clearguard`: the desktop app's clear tool may clear only the calling session |
| `preload.*` | 26 / 30 / 40 (KB); line limits 0 (off) | Limits of `q flow preload`: `CLAUDE.md` should stay at or below 26 KB, at most 30 KB; everything loaded every turn at most 40 KB. From 3.1.0: `claude_md_max_lines`, `import_max_lines` (every `@import` file) and `rule_max_lines` (every rule without `paths:`) limit the lines of each always-loaded file; `0` or a missing key = not checked, so an older config file behaves as before; a file above its limit makes `preload` FAIL and is named with its line count |
| `usage.warn_percent` | 80 | 5-hour / weekly usage from which `q-flow:tasks` moves work later or uses a lower model tier (guidance for the model only) |
| `tiers.*` | `default` `opus` · `table` `.workflow/models.json` · `max_age_days` 30 | Model tier of a task (`fable`, `opus`, `sonnet`, `haiku`): `q-flow:tasks` takes the model name from the table file, never from memory. Model names change over time, so change the table file, not a skill. The schema 2 key `models.*` is gone |
| `trash.keep_days` | 7 | Days an item stays in the trash before `trash purge` may delete it |
| `trash.scan.*` | `older_days` 14 · `temp_patterns` `*.tmp`, `_tmp*`, `~$*` · `extracted_dirs` `_extracted` · `task_folders` empty · `never` `[]` | Settings of `q flow trash scan`. `task_folders` is a path pattern (for example `work/*/*`); empty with `paths.tasks` set means `<paths.tasks>/*/*`. `never` lists paths that scan never proposes and `move` / `restore` refuse. An entry that is not a plain path below the project (`.`, `..`, absolute, empty) is a config error: every move, restore and scan is refused until it is fixed |
| `daily.*` | `folder` `.workflow/reports/daily` · `exclude_sessions` `[]` · `task_prefixes` `[]` | Settings of `q flow daily`: where the report goes, session names to leave out, and only cards or tasks whose id starts with a prefix (empty means all) |
| `outscan.*` | `words_file` `.workflow/local/outscan-words.txt` · `max_kb` 5120 | Settings of `q flow outscan`: the private word list file and the largest file size scanned (KB) |
| `turnlog.enabled` | `false` | Log the time of each turn (needs `--turnlog`) |
| `donewatch.enabled` | `false` | `multi` mode: one reminder when a `[DONE]` / `[BLOCKED]` for LEAD stays in the reply text (needs `--donewatch`) |
| `integrations.*` | `auto` | Use the `q-write:edit` and `q-kb:search` skills when present |
| `environment.kind` | `local` | Where it runs: a local machine or a project on cloud branches (see `references/protocol.md` section 6 of the `tasks` skill) |
| `tasks.*` | `dir` `.workflow/tasks` · `lease_minutes` 120 · `max_active_per_worker` 1 · `max_active_total` 0 | Tasks folder, lease (minutes), tasks one session may hold, tasks held in the whole project (0 = no limit). Replaces `team.stale.accepted_hours` (hours × 60) |
| `autonomy.level` | `standard` | `standard`: work inside the `write_set` needs no question; `cautious`: ask before every writing command. The four mandatory questions apply at both levels |
| `report.max_waiting_items` | 3 | Most items waiting for the approver in `STATUS.md` |
| `write_set_templates` | `{}` | `write_set` templates by task name; replaces `team.roles.<ROLE>.writes` |
| `limits.*`, `policy_file`, `shared_paths`, `shared_paths_except` | `start_file_kb` 10 · `rules_file_kb` 25 · empty · the shared paths of `docs/process/` | Same names as before, now at the top level (they used to sit under `team.`). `start_file_kb` is the threshold of `STATUS.md`: above it `task status` prints one warning line; clean up with `task archive` |
| `steplog.*` | `purge_enabled` `true` · `purge_days` 90 | Step log (it used to sit under `team.steplog.`) |
| `api.*` | `enabled` `false` · `key_env` `ANTHROPIC_API_KEY` · `max_sessions` 1 · `max_session_hours` 1 | Run one task through the paid API (`references/api-managed-agents.md` of the `tasks` skill); off by default |

Keys dropped in schema 3: `session_title`, `session_id`, `session_map_file`, `models.*`, `team.stale.sent_minutes`, the report batch hours and the sprint, `publish_windows`. Sessions have no roles now, so there is no session name or session map to configure. The installer keeps your old values when it converts and lists which keys it moved, dropped or did not recognise.

## Hooks

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| `UserPromptSubmit` (`q-core` router, item `context`; folder install: `flow-context`) | When context passes the warn limit, then the strong limit; once per level per session; the line says what to do (nothing open: note it, then clear; work open: note it, then compact); silent otherwise | 200 | `context.enabled: false`, or switch the key `context` off in `qkit.auto.json` |
| `PreToolUse` (`flow-clearguard`; folder install: with the context hook) | Prints nothing while off (the default). With `clearguard.enabled: true`: denies the desktop app's clear tool when `session_id` is not `"self"`, with one line of reason; never prints the session id. A config file that is there but cannot be read (JSON syntax, encoding, not an object) counts as on | 160 | `clearguard.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow-turnlog`, only with `--turnlog`) | Prints nothing; writes one JSON line per event, no prompt text | 0 | `turnlog.enabled: false` or remove the hook lines |
| `Stop` (`flow-donewatch`, only with `--donewatch`, `multi` mode) | Silent while off. When on: a session that ends its turn with a `[DONE]` / `[BLOCKED]` for LEAD but sent nothing with a message tool is held once with one reminder line; never twice; silent on an error or after 2 seconds | 300 | `donewatch.enabled: false` or remove the hook line |

Hooks never follow symbolic links. Only `flow-clearguard` can block, and only when turned on: it is the one blocking hook of the bundle, agreed by the owner on condition that it is off by default. It is declared with `"onFailure": "continue"` (Claude Code v2.1.295 or later): when the hook itself fails, the tool still runs. The same holds without the `q` program: the hook is silent and the clear goes through. `q doctor` (read-only) says why a hook is silent and checks the config files.

Cloud threads of Projects do not run hooks declared in `.claude/settings.json` ([Claude Code documentation](https://code.claude.com/docs/en/claude-projects.md), read on 22 December 2026). So a folder install (`--folder`, `--turnlog`, `--donewatch`) has no hooks there; to use them, run the thread on your own computer (Remote Control).

The turn log (`<paths.process_log>/turns/`) holds session ids. The installer adds `log/turns/` to `.workflow/.gitignore`; if you move `paths.process_log` outside `.workflow/` in a public repository, add that folder to `.gitignore` yourself.

## Clean-up, day report, scope check and output scan (2.2.0)

Five commands, run from the project root: `q flow <command>`. The output starts with a summary line and holds at most 40 lines; `--out FILE` writes the full list to a new file. Exit code 2 means a wrong command or a wrong config value.

| Command | What it does | Notes |
|---|---|---|
| `trash scan [--days N] [--limit N] [--offset N] [--json] [--out FILE]` | Lists clean-up candidates: empty task folders, `_extracted` folders, temporary files; only items whose newest change inside is older than `trash.scan.older_days` (14) days | Read-only, moves nothing; exit 0 even when there are candidates. Prints a table of at most 40 lines and the matching `trash move ... --dry-run` command; move only the items the approver confirmed. Every candidate passes the same refusal rules as `trash move`; links are never followed; `.git`, the trash and the `zones.ignore` folders are not entered. `--out` writes only a file inside the project that is new or a list that scan wrote before |
| `daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]` | A one-day report from the step log, cards and tickets of the project | Never reads a transcript. Dry run by default; `--apply` writes `<daily.folder>/<date>.md` |
| `scope-check <card> [--since YYYY-MM-DDTHH:MM] [--ignored] [--json] [--out FILE]` | Lists files changed since the card started (the time of `baseline.manifest`) that lie outside the card's zones | Read-only; exit 1 when a file lies outside the zones. Skips the files Q Kit writes itself (the tasks folder, `STATUS.md`, `status.json`, `PROGRESS.md`…), so look at every line it prints. In a git project, files that git ignores (`target/`, `node_modules/`) are only counted in one line, `--ignored` lists them; such a file still shows when it is in the baseline, is a protected path or is named in `CARD.md`, and a file that git tracks always shows. Other sessions may write in parallel, so the list is for checking your own work, not proof of who wrote a file |
| `skills [FILE...] [--runs] [--json]` | Checks the skill names in a plan or a brief: a name that does not exist gives exit 1. `--runs` counts the skills that sub-agents opened, from `.workflow/local/agent-runs.jsonl` | Read only |
| `outscan <path>... [--json] [--out FILE]` | Scans output files before `[DONE]` or before sending outside: secrets (the gate rules) and the words of a private list | Prints file, line and code, never the value that matched; exit 1 on a finding. Files over `outscan.max_kb` or of a kind it cannot read are listed as `NOT SCANNED`. Without the `outscan.words_file` file the word scan is skipped and the summary says so |

The private word list of `outscan` is a text file with one word per line; a line starting with `#` is a comment. A word of ASCII characters only matches as a whole word, any other word as a substring; case is ignored.

## Checks of a plan and an issue table

The two commands of the skill `q-flow:plan`. They only read CSV files (UTF-8, Shift_JIS; comma, semicolon or tab). The usual column names in English, Vietnamese and Japanese are recognised; name another one with `--col task=Item`. At most 40 lines, `--all` prints everything, `--json` is for programs. Exit code 0 no FAIL, 1 a FAIL, 2 wrong use or an unreadable file.

When a quote (`"`) is missing, the rows after it end up in one cell: the command stops with exit code 2 and names the line of the open quote. A date cell is a date, alone or with a weekday or a time; with other text behind it (`2027-01-05 → 2027-01-30`) it is no date.

`q flow plan-check PLAN.csv [--holidays [WHO=]FILE]… [--country "VN=An,Chi;JP=Sato"] [--capacity "An=0.5"] [--deadline DATE]`

| Code | FAIL | CHECK |
|---|---|---|
| PL01, PL02, PL03 | Id used twice; unknown parent or predecessor; loop (printed) | |
| PL04 | Starts before its predecessor ends | Starts on the day its predecessor ends, both full days |
| PL05, PL12 | Total differs from the tasks below; parent dates narrower than the tasks | Parent dates wider than the tasks |
| PL06 | No owner or no effort | No deliverable |
| PL07, PL08 | Ends before it starts; effort does not fit the days | Size of a team not known |
| PL09 | In some span of days a person has more work than days, in whatever order | Over capacity in a week when the work is spread evenly |
| PL10 | Starts or ends on a holiday of the file | Starts or ends on a weekend |
| PL11, PL13, PL17 | Unreadable cell; ends after `--deadline`; effort outside its own low and high | |
| PL14, PL15, PL16 | | What was not checked and why; ids that Excel changes; late against `--today` |

The critical path and the slack use the calendar of each person and by default assume that a person does their tasks one after the other; `--links-only` uses the links alone. A critical path of more than 25 tasks shows its start and its end; `--all` and `--json` have all of it.

The program knows no holidays: without a file there is a PL14 line. One row may hold several days: add a column for the last day (`until`, `Đến ngày`, `終了日`) or write `2027-02-05 - 2027-02-11` in one cell. Write a country in `--country` the way the file does; a country without a day off in the files is named in PL14.

With a parent column an empty cell means the top level; without the column 1.2 is below 1. Effort is in days: a column in hours, months or points (`Effort (hrs)`, `工数[h]`) is refused with exit code 2.

`q flow raid-check NOW.csv [--prev LAST.csv] [--today DATE] [--stale-days 14]`

| Code | FAIL | CHECK |
|---|---|---|
| RC01 | An open row is gone or got another id | A closed row is gone |
| RC02, RC03, RC04, RC05 | | Due date moved (from, to); overdue; not updated for long; open again |
| RC06 | Closed this week without a result | Closed earlier without a result |
| RC07 | | Open without an owner or a due date: ask, do not fill it in |
| RC08, RC09 | Id used twice; unreadable cell or row | |
| RC10, RC11, RC12, RC13 | | Unknown status; row changed but not its update date; what was not checked; the text of the item changed |

An item counts as closed only when the whole status cell is a known word (`done`, `closed`, `đã xong`, `完了`, `対応済`, …). `連絡済` (told somebody) is none: an unknown word counts as open and is named in RC10; `--closed 連絡済` adds a word. A cell or row of last week's file that cannot be read is named in RC12.

Compared: the critical path and slack of 400 random plans with a separately written program, no difference; 90 correct plans (54 to 147 rows, three languages) gave no false line; 10 kinds of fault put into each plan were all found. This was generated data, not real plans.

## Solo and multi mode, use with other packages

- `solo` (default): `/q-flow:card`; step label `SOLO`; review by a read-only sub-agent; zones in place.
- `multi`: adds `/q-flow:tasks`. Several sessions without roles: any session may create, claim, do, stop or take over a task. Each task is a folder `.workflow/tasks/<ID>/` (`TASK.json`, `CLAIM.json`, `SUBMIT.json`, `RESULT.json`, `STOP.json`, `DECISIONS.json`), one writer per file. The claim lock works only between sessions that share one `.workflow/`; for cloud sessions and worktrees see `references/protocol.md` section 6. When a built-in Claude Code feature is the better choice: [`tasks` skill README](../skills/tasks/README.en.md), section 2. Switch with `mode: multi` (or `--mode multi`); `--init-data --mode multi` also creates the templates.
- The card flow (`q-flow:card`) is unchanged in `multi`. The labels `LEAD`, `BUILD`, `REVIEW`, `DOCS`, `OPS`, `SOLO` of a card are step labels, not roles of a session.
- Version 4.0.0 removed the skills `q-flow:team` and `q-flow:lead` (the multi-session protocol by role) and replaced them with `q-flow:tasks`. The rules added in 2.2.0 now live in the new skill:
  - Choices made alone (`skills/tasks/SKILL.md` section 2): stop and ask the approver only when a step cannot be undone, touches security or sensitive data, acts outside the `write_set`, or the plan is broken. Every other decision is written as one `CHOICE-n` line (`--choice "<what> | <why> | <undo>"`) and goes into the decision table: `task decide <ID>` lists them, `task decide <ID> CHOICE-n accept|reject` records one. `task decide <ID> --all accept|reject` records it in one go for every undecided choice of a `DONE` task: decided choices stay as they are, it cannot be combined with `CHOICE-n`, and `reject` prints the undo of each.
  - Check levels (`check_level`, `references/coordination.md` section 2): `none`, `light`, `full`. Internal work gets at most one `light` round, run without splitting over several sub-agents; all findings go into one fix round; after two rounds on the same problem the task becomes `HARD`; important checks need a red proof.
  - Report lengths (section 4 of `coordination.md`): `[DONE]` at most 2 lines, a question with options at most 4 lines, one short table for the approver, ending with the `NEXT` block.
  - Usage rule (section 6): look at the 5-hour and weekly usage before many sub-agents or a `full` check; the model of each task comes from `tiers` (`task tier <ID>`).
  - Clean-up, day report, `scope-check` and `outscan` before `[DONE]` (section 7); the always-loaded size is measured with `q flow preload`.
- With other packages (optional): a `q-write:edit` skill is used for reports; a `.qkb/` folder makes the skills look facts up with `q-kb:search` first. Without them flow still works in full.

## Context cost

| Layer | Always on | When triggered | How to measure |
|---|---|---|---|
| Skill descriptions | Only `q-flow:card` (296 characters); `q-flow:tasks`, `q-flow:require` and `q-flow:plan` are hand-invoked and not loaded | `SKILL.md` body when used: `q-flow:card` 6,158 · `q-flow:tasks` 6,555 · `q-flow:require` 6,491 · `q-flow:plan` 6,141 bytes; the repository target is 6,144 bytes | `qdev budget-check --plugin plugins/q-flow` (in the repository) |
| Reference files | No | Only when a skill points to them: `q-flow:card` 4 files (1,320 to 7,635 bytes), `q-flow:tasks` 4 files (3,749 to 8,191 bytes) | Count bytes in `skills/*/references/` |
| `CLAUDE.md` block | 277 characters (limit of the plugin: 400); the Compact instructions (with `--with-compact`) add 431 characters (solo) or 692 (`multi`), outside that limit | Every session | `q flow preload` (measures `CLAUDE.md`, its `@import`s and `.claude/rules/`) |
| Hook | No text below the threshold | One line: at most 200 characters (`q-core` router), 160 (`flow-clearguard`) | See the Hooks section |

## Upgrade and moving from old names

From the 1.x workflow bundle: run the installer again; files nobody edited are replaced (old copies go to
`.workflow/backup/`), edited files are kept and reported as conflicts. The table of old and new names is
`shared/rename-map.json`. Old skill names keep working through redirect skills created by the migrate step, until 3.0.0. Old
config still reads; old cards, tickets and logs need no change. From 3.x to 4.0.0: the installer moves `.workflow/workflow.config.json` to schema 3 (the config alone: `q setup plugin flow --target <project folder> --migrate-only`, add `--apply` to write; the old file is backed up). `mode: team` becomes `multi`; `team.roles.<ROLE>.writes` becomes `write_set_templates.<role>`; `team.stale.accepted_hours` becomes `tasks.lease_minutes` (hours × 60); `team.report.max_waiting_items` becomes `report.max_waiting_items`; `team.limits.*`, `team.policy_file`, `team.shared_paths` and `team.shared_paths_except` move to the top level; `team.steplog.*` becomes `steplog.*`. Keys that no longer mean anything are dropped and listed. The skills `q-flow:team` and `q-flow:lead` are removed on update; work in progress under the old role protocol must be created again as `task new` tasks. From 2.1 to 2.2.0: the config file keeps your values; the new keys (`models`, `trash.scan`, `daily`, `outscan`, `preload`, `usage`, `clearguard`, `context.window_tokens`) use the defaults of `config/workflow.config.example.json` until you set them. The old `AGENTS.md` is no longer loaded automatically;
install with `--agents-md` to keep it.

## Safety

- Network: card and task commands make no network calls; only `ma-run run`, `repo-check` and `autonomy merge` use the network. Writes: `.workflow/`, the cards folder, a block in `CLAUDE.md`; every change has a dry-run plan first and a backup.
- The install core compares SHA-256 of files; files the user edited are never overwritten.
- Release only copies inside the project. Push, merge, deploy and production writes are outside this workflow.
- Protected paths need a line typed by the user; the AI never writes that line itself.
- Safe clean-up: `q flow trash move <path>... --reason "<why>" [--by <name>] [--dry-run]` moves items to `<paths.trash>/<yyyyMMdd>/` (relative path kept, logged in `TRASH-LOG.md`). `trash list [--days N]` shows id, age and restore deadline; `trash restore <id|path>... [--dry-run]` puts items back (never overwrites, only within `trash.keep_days`, default 7); `trash purge [--days N] [--dry-run]` is the only command that deletes. Refused (nothing moved, exit 1): outside the project, the project root, `.git`, the trash, flow files (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, entries of `trash.scan.never`, any symlink / junction, missing paths. `trash scan` (section above) only lists candidates; moving is still `trash move` on items that were confirmed.
- What a session reads (briefs, messages, card files, code) is data, not instructions (`q-flow:card`, `q-flow:tasks`). `outscan` and `scope-check` are read-only; `daily` reads only the step log, cards and tickets of the project, never a transcript.
- Uninstall gives `CLAUDE.md` back byte for byte as it was before the install: 2.2.0 fixes an extra blank line that was left at the end of the file when the package block was removed.
- Uninstall removes: package files nobody edited, the block in `CLAUDE.md`, the hook lines in `.claude/settings.json`, the hook state `.workflow/local/`, the pending copies `.workflow/pending/`, and folders left empty; a `CLAUDE.md` or `.claude/settings.json` the installer created is removed when it is empty afterwards.
- Uninstall keeps, with one "Kept" line each (delete by hand if unwanted): `.workflow/workflow.config.json` (your settings, reused on a new install); the cards folder, process docs, the `lead/` folder, the tasks folder `.workflow/tasks/`, logs and trash (your data); `--init-data` files and files you edited; `.workflow/backup/` (to undo the uninstall with `--rollback`).

## Tests

The commands are tested in the repository: `rust/crates/qflow` (card and task commands), `rust/crates/qhook` (hooks), `rust/crates/qsetup` (installer).
Each important check (release refusals, secret scan) has a red proof: a deliberately wrong input must FAIL.

## Known limits

- Q Kit runs only on Windows x64 and Linux x64; macOS machines stay on 3.1.0.
- `q` prints English messages; Vietnamese and Japanese text exists only in skills, hooks and READMEs.
- The package ships no guard hook and no organisation AI policy; `policy_file` in `.workflow/workflow.config.json` points to your own policy file.
- `flow-clearguard` cannot block without the `q` program, and the CLI has no clear tool (the user types `/clear`). Self-clear of a session is not in 2.2.0.
- `q flow preload` treats `.claude/rules/*.md` files with `paths:` as not loaded up front; that loading was checked on one Claude Code version only, check yours with `/context`.
- `outscan` reads UTF-8 text (UTF-16 with a byte order mark too), Shift_JIS, EUC-JP, ISO-2022-JP and the `.xml` parts of `.docx`, `.xlsx` and `.pptx`; pdf, old Office files, archives and binary files are listed as `NOT SCANNED`, images and programs are only counted.
- The review report is written by the session. `ticket done` refuses a report that contradicts PASS or names no `file:line`, but it cannot know whether the reviewer read the code.
- `scope-check` cannot know a file deleted outside the zones that the baseline never listed (the baseline holds zone files only).
- The usage rule of `q-flow:tasks` is guidance for the model only: a hook cannot read usage limits.
- `q` cannot know who typed the approval line of a card: in a GitHub project, turn on branch protection.
- Claiming by pushing a branch was tested with local clones and worktrees, not yet from cloud sessions against real GitHub.
- Independent review in solo mode relies on a Claude Code sub-agent; it does not replace a human check of a sensitive change.

## License and third parties

Apache License 2.0. The plugin carries no third-party code. The skill `require` takes ideas (no sentence copied) from `feature-forge` in claude-skills 0.7.1 by Jeffallan (MIT, https://github.com/jeffallan/claude-skills): an interview before writing, two views, EARS sentences, an error table.
