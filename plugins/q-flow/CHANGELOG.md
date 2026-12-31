# Changelog — flow

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Added
- `q flow review start <card> --as SOLO` and `q flow review done <card> --as SOLO ...`: one command for each side of the independent review. `start` runs `scope-check`, `gate`, `ticket send` and `ticket accept`; `done` runs `scope-check`, `ticket done` and the checks of `release --dry-run`. Nothing is skipped, and a file outside the zones stops both until `--outside "<why>"` explains it; the reason is written into the ticket. A small card takes 5 commands instead of 10. The single commands stay.
- `scope-check --ignored`: also lists the files that git ignores.
- Typed skill `plan`: a project plan for people (WBS, effort with a range, dates) and the weekly table of issues and risks, as CSV files, with two templates. Plugin install only: the folder install still copies `card` and `tasks`.
- `q flow plan-check PLAN.csv` checks a plan (ids, loops, dates against links, totals, load of each person, holidays from a file with single days or ranges, deadline) and prints the critical path, the slack, the total effort and the end date.
- `q flow raid-check NOW.csv --prev LAST.csv` compares this week's issue table with last week's: rows that are gone, due dates that moved, overdue, stale, open again, closed without a result, no owner or due date.
- Both commands refuse a file in which a missing quote swallows rows, and name what they did not check or compare.

### Changed
- **A review report that contradicts `PASS` is refused.** `ticket done` and `review done` read the report before they record `PASS` or `FIX-VERIFIED`: its own verdict must be PASS (`PASS, but AC-2 is not met` and `PASS after AC-2 is fixed` are none), no item may be `Not met`, `Partly`, `Not fixed`, `FAIL` or crossed out (in the column of the state, or after the name of the item), no Critical or Major finding may be open (as a list item, a row or under a heading, also as `Blocker`, `Nghiêm trọng` or `重大`; `none`, `0件`, `không thấy lỗi` and `fixed` do not count), and it must name at least one `file:line` (`src/x.py (line 2)` counts too). Quotes and code blocks are not the reviewer's words: a quoted `Verdict: PASS` is no verdict, and `FAIL` in test output stops nothing. `NOT PASS`, `PASS不可` and `PASS only if ...` are no pass. Before, a report with the single word `PASS`, or one that ended in `FAIL`, was accepted. Of the columns `Before` and `Now` only the last one counts. The refusal names the line. A report without a verdict line of its own, and a line that the text alone does not settle, give a warning. Verdicts recorded earlier stay valid.
- `scope-check`: in a git project, files that git ignores (`target/`, `node_modules/`) are counted in one line and no longer listed. An ignored file still shows when it is in the baseline, is a protected path or is named in `CARD.md`; a file that git tracks always shows.
- `card`: the skill says at the top when no card is needed; its steps use the two joined commands.

### Fixed
- `manifest --baseline` warns at once when `gate.tests` is empty and the zones hold no `test_*.py`. Before, only the gate said so, after the work.
- `intake` and `release --dry-run` right after the baseline say that nothing is changed yet. Before, they asked to correct the zones.
- The block for `CLAUDE.md` names the skill once; it printed the same name twice ("`q-flow:card` (folder install: `q-flow:card`)").
- `skills`: the old name `q-review:independent` gives the new one.

### Not checked
- Real project files, and Windows.
- `.xlsx` files, WBS levels in separate columns, effort in hours or months, start-to-finish links: not supported.
- Whether estimates are right, and which work is missing: the commands cannot know it.

## [4.3.0] - 2026-12-31

### Changed
- The docs describe `q flow task decide --all`.
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Added
- Task state `SUBMITTED`: handed in, waiting for a check. `q flow task submit` writes `SUBMIT.json`, keeps the write set, stops the lease and frees the worker for the next task. `q flow task resume` goes on with the task; `done --check` or `close` ends it.
- `q flow task token <ID> --worker <label>` prints the `TOKEN` again for the worker that holds the task. It only reads, and it is in `allowed-tools` of the skill `tasks`.
- `q flow task edit <ID> --write-set <path> ... --reason <t>` replaces the write set of a task that is not finished. The old `TASK.json` stays in `history/` and `edits[]` names the change. A held task needs the `--token` of its holder.
- `q flow task close <ID> --reason <t>`: the coordinating session ends a released task as `DONE` (`closed_by` in `RESULT.json`), instead of `cancel`.
- `q flow task done --verdict fail` ends a check task that found faults: its receipt has `"result": "FAIL"`, `RESULT.json` gets `"verdict": "fail"`, the task is `DONE`.
- `q flow task decide <ID> --all accept|reject` gives one verdict to every choice that has none yet; choices with a verdict keep it.
- Config key `context.require_tokens` (default `false`): when `true`, `task claim` and `task takeover` take `--context unknown` only with `--reason`.
- Skill `tasks`: new page `references/task-end.md`, how a task ends.

### Changed
- **`TASK.json` is no longer written only once.** Its SHA-256 in `STATUS.md` changes with every `task edit`; a tool that compares it must expect that.
- **`status.json` and `STATUS.md` can hold the new state value `SUBMITTED`.** Sessions that share one `.workflow/` should all have 4.2.0 before one of them uses `task submit`: 4.1.0 shows such a task as `CLAIMED`.
- `--worker` and `--by` of `q flow task` accept `/` in a label (for example `review/A`).
- Bundle version 4.2.0.

### Not checked
- The `task` commands with several real sessions at the same time; Windows only on GitHub's machines.
- The new texts of the skill `tasks` with a real model.

## [4.1.0] - 2026-12-24

### Added
- Typed skill `require` (beta): questions that turn a rough wish into requirements.
- `q flow skills <file>` checks the skill names in a plan, a brief or a card; `--runs` counts the skills that the recorded sub-agents opened; without a file it lists the skills of Q Kit.
- `q flow task new --skill <plugin:skill>`: the skills that a task needs. `claim` and `takeover` show them.
- The log of sub-agents (`.workflow/local/agent-runs.jsonl`) records the skills that each one opened, and `ticket done` shows them. It is a log, not proof of a review.

### Changed
- **`api.key_env` must name a variable that starts with `ANTHROPIC_` or `CLAUDE_`.** `q flow ma-run` refuses any other name, so that a wrong entry cannot send another secret.
- A brief for a sub-agent asks for a last line "Skills opened: …".
- Bundle version 4.1.0.

### Not checked
- The skill `require` on a real project; its trigger cases (24) were not scored with a model.
- A paid Managed Agents run.

## [4.0.0] - 2026-12-22

### Added
- Skill `tasks` (typed, `/q-flow:tasks`; folder install `flow-tasks`) for mode `multi`, several sessions without roles. Each task has a folder `.workflow/tasks/<ID>/` and one writer per file. Claims are atomic, overlapping write sets are refused, a lease ends a forgotten claim. Commands: `q flow task new|list|claim|renew|note|done|release|stop|cancel|takeover|status|decide|tier|archive`.
- Autonomy levels `standard` (default) and `cautious`: `q flow autonomy level|write|command|merge|env`. Decision table: `q flow task decide <ID> [CHOICE-n accept|reject]`.
- Tier picker with the model table `.workflow/models.json`; model log `.workflow/log/models.jsonl`.
- CI: `templates/ci/qkit-check.yml.example`, `q flow ci-check`, `q flow repo-check`. The example downloads `q` and compares its SHA-256 before the first run.
- Optional, paid: `q flow ma-run plan|estimate|run` sends one task to one Managed Agents session (beta API), with an approved amount and masked output. Off by default.
- `card`: four tiers (`none`, `low`, `medium`, `critical`) say when no card is needed, who reviews and when to split; a `## Rollback` section in the card template; `references/after-release.md`.
- Installer: `--env local|cloud` writes `environment.kind`; `--migrate-only` converts the configuration only.
- `q flow` warns when it runs in a linked worktree but uses the `.workflow/` of another checkout.

### Changed
- **[BREAKING]** Configuration schema 3: mode `team` becomes `multi`; `team.*` keys move up or are dropped; `models.*` is replaced by `tiers.*`; `team.stale.accepted_hours` becomes `tasks.lease_minutes`. `q setup apply`, `q setup config` or `q setup plugin flow` converts the file and names the dropped keys. `q flow` still reads schema 2 and prints a `NOTE`. Key table: `UPGRADING.en.md` at the repository root.
- **[BREAKING]** `flow.py` and `setup/install.py` are now `q flow …` and `q setup plugin flow`. Python is not needed. `q` comes with `q-core`; without it the skills say what to do by hand. Change your own scripts and CI files.
- `context.warn_tokens` is the only clear threshold.
- Hooks: the plugin registers none; `flow-clearguard` runs from `q-core` and stays off by default. When the hook itself fails, the tool still runs. `--donewatch` with schema 3 knows only the role name `LEAD`. A folder install does not write the context hook when `q-core` is enabled.
- `card`: the checks of the gate are fixed at the baseline; a baseline taken too late and an empty manifest stop the card; the approval line names the digest; `PASS` and `FIX-VERIFIED` need a report file (`ticket done --report`). In mode `multi`, LEAD, BUILD, REVIEW … are step labels.
- The installer also copies `models.json`, `prices.json` and `agents/agent.json` into `.workflow/`.
- Templates: `AGENTS.md` follows the order gate, freeze, review, release; `ROLES.md` describes `mode: multi`.
- Bundle version 4.0.0.

### Fixed
- Installer: when the only change was a file the user had edited, the new copy announced in `.workflow/pending/` was not written; now it is.

### Removed
- **[BREAKING]** Skills `team` and `lead`; no redirect skill. Use `/q-flow:tasks`.
- The `hooks/` folder and the Python scripts, also the copies in `.workflow/scripts/`: the upgrade moves them into the backup.

### Not checked
- A real run of `q flow ma-run run`: every test uses a fake transport.
- The CI template on real GitHub Actions; claiming by pushing a branch from cloud sessions against real GitHub.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.
- Shared copies (`lib/aiskills/`): new state names (`qkit.auto.json`, `.qkit.json`, state folder `qkit/state/`, line prefix `[qkit]`; an old name is read while the new file does not exist).
- A folder install of 2.1.0 to 2.4.0 or 3.0.1 is upgraded directly. **[BREAKING]** 2.0.x, 3.0.0 and version 1 are refused: upgrade to 3.0.1 first.
- Folder upgrade from 2.x: the `CLAUDE.md` block written as `ai-skills:flow` is replaced by the `qkit:q-flow` block (3.0.1 added a second block next to it).
- `flow.py preload`: the optional line limits below are checked per file; a missing key keeps the 3.0.1 behaviour (bytes only).

### Added
- `flow.py preload` line limits per always-loaded file: `preload.claude_md_max_lines` (`CLAUDE.md`), `preload.import_max_lines` (every `@import` file), `preload.rule_max_lines` (every rule without `paths:`). `0` or a missing key = not checked; a file above its limit is named with its line count and the result is FAIL (exit 1). A value that is not a whole number of 0 or more is REFUSED.

### Fixed
- `setup/install.py --rollback`: a file you changed after the install is first copied to `backup/<stamp>/changed-after/`, then restored. Before, the change was lost without a message.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- `lead` and `team` (`references/confirm-and-qa.md`): the NEXT block is the line `**NEXT**` and one bullet per waiting item, one session per bullet.
- `lead`: on a turn started by another session's message with nothing for the approver, the lead updates the board and stays silent; one check round at minute 00 only when a session is `doing` / `blocked`; before the machine is turned off, list sessions waiting for a permission prompt.
- `ticket done` / `checkpoint` refusal "no open ticket" now names the command to send the first ticket; `card` skill: dummy secret-like test data is built from parts.
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).
- `setup/rename-map.json`: 3.0 skill rows carry `folder` (the real folder-install folder); `setup/migrate.py`: version 1 redirects name the 3.0 skill (plugin route `/q-<plugin>:<skill>`, folder route the real folder).

### Added
- Optional hook `hooks/flow_donewatch.py` (`setup/install.py --donewatch`, off by default, key `donewatch.enabled`): in team mode a turn that ends with `[DONE]` / `[BLOCKED]` for the LEAD without a successful message-tool call to the LEAD is held back once.
- `flow.py board part <task> <PART> --session --state [--result] [--next]`: one PART table per task in `<process_docs>/PARTS.md`.

## [3.0.0] - not released (ships as 3.0.1)

### Changed
- Bundle version 3.0.0. The set is now Q Kit (marketplace `qkit`); this plugin is `q-flow` (2.x: `flow`), its skills are `q-flow:<skill>`; old → new names are listed in `shared/rename-map.json` (rows kept until 3.1.0), upgrade steps in `UPGRADING.md` at the repository root.
- Hooks: at SessionStart the plugin only registers itself (`auto.py hook --plugin q-flow --register`); prompts and tool events are handled by the `q-core` router.

## [2.4.0] - 2026-12-11

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).
- README and docs name the 2.4.0 zip files. No change in the skills, scripts or hooks.

## [2.3.1] - 2026-12-10

### Changed
- Version 2.3.1, the bundle version (`.claude-plugin/marketplace.json`).
- README (VI / EN) rewritten to the plugin template `tools/templates/readme/`: plugin card, examples, how it works inside, parts, install / check / uninstall. Text that did not fit in 12 KB moved, unchanged in meaning, to `docs/details.md` / `docs/details.en.md`; figures in `docs/img/` (spec `.json` next to each SVG). Links to the automatic reminders point to `docs/guide/auto.md` of the repository.
- No change in the skills, scripts or hooks.

## [2.3.0] - 2026-12-09

### Added
- Hook `auto.py` (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): at most one short reminder line per turn that names the right `/<plugin>:<skill>`. Nine items, one switch each; the smallest number wins. Silent for sub-agents, when the plugin or file an item needs is missing, on any error, and after 2 seconds. Never blocks, never uses the network, never stores a prompt. Switch files `ai-skills.auto.json` (user and project; "off" wins); state under `AI_SKILLS_STATE_DIR` or `~/.claude/ai-skills/state`. A chat request such as "auto status" shows or changes the switches; `lib/aiskills/auto.py status|on|off` does the same.
- Design chain (`auto_chain.py`, `auto.chain.json`): a design request opens a 10-step chain; the reminder line names the next step whose plugin is installed and skips the rest. Compact keeps the chain, `/clear` ends it.
- `doctor.py`: checks D5 and D6 and group `auto` (the switch files, the hook entries of `hooks.json`); group `rename` prints old → new skill names.
- `docs/maintainers/COMMON-RULES.md` and `tools/rules_check.py` (run by `check.py`; `--strict` with `--release`): one standard sentence for each common rule of the skills.

### Changed
- Version 2.3.0, the bundle version.
- Skills renamed: `flow-card` → `card`, `flow-lead` → `lead`, `flow-team` → `team` (see Migration). Descriptions rewritten inside the 4,000-character budget.
- `flow:lead` and `flow:team` use the standard sentences of `COMMON-RULES.md`.
- `hooks/hooks.json` registers `auto.py`; `flow_context.py` is no longer registered (the file stays). `flow_clearguard.py` and `flow_turnlog.py` are unchanged.
- The folder installer (`setup/install.py`) does not yet install `auto.py`; it still registers `flow_context.py` as in 2.2.

### Migration
- Nine skills have new names; the old names stop working at once (no redirect skill). Plugin install: `claude plugin marketplace update ai-skills`, then `claude plugin update <plugin>@ai-skills`, then open a new session. Folder install: run `python setup/install.py --target <project> --apply` again. `UPGRADING.md` § 4 and § 3 give the steps; `doctor.py` prints the old → new table (group `rename`) while a project still uses an old name.

| Old name | New name |
|---|---|
| `kb:kb-search` | `kb:search` |
| `kb:kb-update` | `kb:update` |
| `kb:kb-request` | `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card` | `flow:card` |
| `flow:flow-lead` | `flow:lead` |
| `flow:flow-team` | `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

### Added
- `lib/aiskills/doctor.py` (shared): new check group `dup` reports one thing at work twice. D1: an old version 1 skill that is not a redirect (redirect skills give one INFO line that suggests `migrate.py --drop-redirects`); D2: the plugin is enabled and its skill folders are also copied into the project; D3: an old hook in `.claude/hooks/` or in a command of `.claude/settings.json`; D4: a hook script of an enabled plugin also called from `.claude/settings.json`. `lib/aiskills/couplings.json` lists the hook scripts of each plugin for this check.

### Changed
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- Line endings: every text file now uses LF (9 files: `lib/aiskills/installer_core.py`, `setup/install.py`, `scripts/cardflow/outscan.py`, `scripts/cardflow/scope.py`, `skills/flow-lead/SKILL.md`, `skills/flow-team/SKILL.md`, `skills/flow-team/references/confirm-and-qa.md`, `tests/test_outscan.py`, `tests/test_skills.py` had CRLF); `MANIFEST.json` rebuilt.
- Upgrade routes from version 1, 2.0.0, 2.1.0 and 2.2.0 are tested (`tools/tests/test_upgrade_paths.py`) and described in `UPGRADING.md` at the repository root.

### Fixed
- `hooks/flow_clearguard.py`: a `.workflow/workflow.config.json` that exists but cannot be read, or is not a JSON object, now counts as `clearguard.enabled: true` (fail closed); before, the guard was off. No config file still means off. Tests `test_unreadable_config_fails_closed`, `test_no_config_file_stays_off`; two new mutants in `tests/red_proof.py`.
- `setup/migrate.py` (shared): the report of a package that moves to a plugin (route `plugin`, `writing-style`) now ends with "Install the <package> plugin in Claude Code (/plugin install) after this step"; before, it said there was nothing to do and the project was left without the skill.

## [2.2.0] - 2026-12-09

### Added
- Hook `flow_clearguard.py` (PreToolUse, matcher `mcp__.*clear_session`): when `clearguard.enabled` is true, the desktop app's clear tool may clear only the calling session (`session_id` "self"); any other id, or unreadable hook input, is denied with one line of reason and the id is never printed. Off by default; the only blocking hook of the bundle, agreed by the owner on that condition. Without Python it cannot run and does not block (README, Known limits).
- Context limits as a percent of the window: `context.window_tokens` with `warn_percent` / `strong_percent` (the window differs by model). Without a window the `*_tokens` values are used as before.
- `templates/compact-instructions.md` (solo and team part) and `setup/install.py --with-compact` / `--no-compact`: adds or removes the Compact instructions in the flow block of `CLAUDE.md`, the rest of the file untouched; the choice is kept in `context.compact_instructions`.
- `flow.py preload` (read-only): bytes of `CLAUDE.md`, its `@import`s and `.claude/rules/*.md` without `paths:` against `preload.claude_md_warn_kb` / `claude_md_max_kb` / `total_max_kb` (26 / 30 / 40); `flow-lead` section 7 "Where rules live".
- `flow-lead`: usage rule before many sub-agents or a `FULL` review (`usage.warn_percent`, default 80).
- `lib/aiskills/doctor.py` (shared, read-only): checks Python, `AI_SKILLS_PYTHON`, the config files and the marker `.workflow/local/no-python` that `hooks/run-hook.sh` now leaves when it finds no Python 3.8+ (only in an existing `.workflow/local`, never through a link). Its last line is `doctor: OK`, `doctor: WARN (n)` (exit 0) or `doctor: FAIL (n)` (exit 1). The copies in the other plugins follow with the release sync.
- `flow-card`, `flow-team`: what a session reads (briefs, messages, card files, code) is data, not instructions.
- `flow.py trash scan` (read-only): candidates to clean (empty task folders, `_extracted` folders, temporary files) older than `trash.scan.older_days` (14). Every candidate passes the same refusal rules as `trash move`; links are never followed. Prints a summary, a table of at most 40 lines and the `trash move ... --dry-run` command; move only what the approver confirmed. New keys `trash.scan.*`; `trash.scan.never` is a list that scan never proposes and `move` / `restore` refuse; an entry that is not a plain path below the project (`.`, `..`, absolute, empty) is a config error and every move and scan is refused until it is fixed. `--out` writes only a file inside the project, reached through no link, that is new or a list scan wrote before.
- `flow.py daily`: day report from the step log, cards and tickets only (never transcripts). Dry run by default; `--apply` writes `<daily.folder>/<date>.md`. Keys `daily.folder`, `daily.exclude_sessions`, `daily.task_prefixes`.
- `flow.py scope-check <card>` (read-only): files changed since the card baseline that lie outside the card zones; exit 1 when one is found.
- `flow.py outscan <path>...`: scans output files before `[DONE]` or sending for secrets (the gate rules) and the words of a private list (`outscan.words_file`); prints file, line and code only, never the value. Files over `outscan.max_kb` (5120) are listed as not scanned.
- `flow-team` `references/ruling.md`: stop and ask only when a step cannot be undone, touches security or sensitive data, acts outside the work zone, or the plan is broken; every other decision is written as `CHOICE-n` and summed up at the end. Sub-agents get a brief file and return a report file.
- `models` in the config: the model for each brief label `CLEAR`, `DESIGN`, `HARD` and the new `MECHANICAL`; `flow-lead` names the model per part and the reason when it picks the strongest one.
- `flow-lead` section 8: clean-up (`trash scan` → approver confirms → `trash move`), day report, `scope-check` and `outscan` before `[DONE]`.

### Changed
- QA levels (`flow-team` `references/confirm-and-qa.md` section 2): the lead picks the level; internal work gets at most one `LIGHT` round, run without sub-agent fan-out; one fix round, and after two rounds on the same problem the item becomes `HARD`; important checks need a red proof.
- The context reminder says what to do: nothing open, note it and clear; work open, note it and compact.
- Report lengths (`flow-team` `references/confirm-and-qa.md` section 4): `[DONE]` at most 2 lines (was 3 in `flow-lead`, 6 to 8 in `flow-team`), a question with options at most 4 lines, one short table for the approver, and the lead writes only the `NEXT` line when the approver has nothing to do.
- The installer uses the shared core (`lib/aiskills/installer_core.py`) for the blank-line fix of the uninstall; the result is the same.
- README (VI / EN) rewritten for 2.2.0.
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

### Fixed
- Uninstall gives `CLAUDE.md` back byte for byte: removing the flow block no longer leaves an extra blank line at the end.

## [2.1.0] - unreleased

### Changed
- `context.warn_tokens` defaults to 200,000 (was 250,000). Existing configs keep their value.
- `flow-lead` reports to the approver as one table `Task | Work | Progress | To do` (the NEXT block is gone); `[DONE]` is at most 3 lines, a brief at most 8 lines; errors go in one table `# | Where | Now | Wrong because | To do`.
- Breaking: the card-flow scripts are Python (3.8+, standard library only); PowerShell 7 is no longer needed. One command replaces the nine PowerShell scripts: `python .workflow/scripts/flow.py <command>` with `manifest`, `checkpoint`, `gate`, `ticket`, `intake`, `release`, `board`, `stale`, `steplog` and `trash`. Options use the long form: `--as`, `--to`, `--phase`, `--note`, `--agent`, `--session`, `--freeze`, `--baseline`, `--if-safe`, `--dry-run`, `--hosts`; `flow.py <command> --help` lists them.
- File formats stay as in 2.0 (`baseline.manifest` and the digest rule, `handoff/H-NN.json`, `receipts/gate.json` with `tests_sha256` and `policy_sha256`, `receipts/release.json`, `log.md`, the steps `.jsonl`, `PROGRESS.md`): cards made with 2.0 keep working, and their gate receipts stay valid while the config is unchanged.
- Gate: runs every `test_*.py` file in the zones with the same Python (`-I -B <file>`, from the project root; exit 0 is PASS; a file without a `__main__` block fails because it runs nothing). `gate.tests` commands run through the platform shell (`cmd.exe` on Windows, `/bin/sh` elsewhere) instead of PowerShell; a command written in PowerShell syntax needs `pwsh -NoProfile -Command "..."` in front.
- `gate.hosts` defaults to `["python"]`. Old `*.Tests.ps1` files still run when PowerShell is installed (hosts `ps7`, `ps5`); without it they fail the gate. The test-only host `current` is gone.
- `steplog purge` writes its rows into the table of the trash command (`TRASH-LOG.md`: Time, Action, Id, Original path, Trash path, Size in bytes, Reason, By; paths relative to the project).
- Human-readable lines that name options (State log, `log.md`, ticket notes, hints) use the new option names, for example `release --if-safe (--as SOLO)`.
- `hooks/run-hook.sh` starts faster: only bash built-ins run before Python, and the version check runs in the same Python process (one bash and one Python process per hook). `$AI_SKILLS_PYTHON` may now be a Windows path (drive letter and backslashes).
- The installer also tries `$AI_SKILLS_PYTHON` (an absolute path to an existing file) after the command the project already uses, before `python`, `python3` and `py -3`.

### Added
- `flow-team` section 6 and `flow-card`: when to propose a new session to the user and how to title it (`team.roles.<ROLE>.session_title`, or `[<project_name>] <short task>`); the user creates it.
- `flow.py trash`: move files to `<paths.trash>/<yyyyMMdd>/`, list, restore, purge (see `flow.py trash --help`).
- The tests of the card flow are Python `unittest` files (`tests/test_cards_*.py`) and run with `tests/run_tests.py`; `tests/red_proof.py` holds mutants for the release, gate, ticket and secret-scan checks.
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd` (all plugins or some, dry run first); nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Removed
- `scripts/*.ps1`, `scripts/CardFlow.psm1` and `scripts/tests/*.Tests.ps1`. An update from 2.0 removes the installed `.workflow/scripts/*.ps1` and `CardFlow.psm1` when they are unchanged (an edited one is kept and listed); `--rollback` undoes it.
- The installer warning about a missing `pwsh`.

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `workflow-skill-bundle` becomes the plugin `flow` of the `ai-skills` marketplace. Skill, hook and document names follow the v2 naming rules.
- Solo is the default mode (`mode: solo`): one session runs the whole card flow. The team flow (lead, secretary, builders, reviewers) is the optional `mode: team`.
- Zones work in place by default (`zones.mode: in-place`): the zone is the live path in the project and release copies nothing. The v1 task-folder layout remains as `zones.mode: task-folder`.
- `AGENTS.md` is no longer loaded by `CLAUDE.md`. `CLAUDE.md` gets a short pointer block only; the card rules moved into `skills/flow-card/references/`. The full `AGENTS.md` is installed only with `--agents-md`.
- Hooks are quieter: the plugin ships one hook (`UserPromptSubmit`) that prints one short line at the warning and strong context levels, once per level and session, and nothing in solo mode about roles or queues. The turn log is opt-in (`--turnlog`).
- Both READMEs have two parts: a quick read for everyone and a details part for technical readers.
- Config schema 2: `approver` replaces `owner_name` and `approval_name`; `integrations` holds the soft links to other packages; v1 keys are still read.
- The config example holds the solo keys only; the `team` keys live in `config/workflow.config.team.json` and are merged by the installer only in team mode.
- Uninstall also removes the state the package made (`.workflow/local/`, `.workflow/pending/`, an empty `CLAUDE.md` or `.claude/settings.json` it created, folders left empty) and prints one "Kept" line for each kept item (config, session map, cards, process docs, lead folder, logs, trash, backups).

### Added
- Role `SOLO` (`-As SOLO`) and independent review by a read-only sub-agent (`ticket ... -To REVIEW -As SOLO -Agent "subagent:<model>"`); in solo, release needs that review at the current digest or the approver's waiver line.
- Declared gate tests: `gate.tests` in the config runs any command (exit 0 is PASS); the receipt lists each run and the hash of the list.
- Release dry run (`release ... -IfSafe -As SOLO -DryRun`).
- The gate receipt also holds `policy_sha256`, the hash of the release rules in the config (`mode`, `approver`, `solo`, `zones`, `gate.hosts`, `protected_paths`, `release`, `team.shared_paths`, `team.shared_paths_except`). Release refuses when they changed since the gate, or when the receipt has no such hash; the first release line and `release.json` show it. `.workflow/workflow.config.json` is a protected path by default.
- `.workflow/.gitignore` also leaves out `log/turns/` (the turn log holds session ids).
- Skills `flow-card` (model and user), `flow-team` and `flow-lead` (team mode, invoked by hand only).
- Soft links: with a `writing-style` skill installed it is used for reports; with a `.qkb/` folder the skills look facts up with `kb-search` first.
- Docs `docs/process.vi.md` and `docs/demo.vi.md`; install through `/plugin install flow@ai-skills` or `setup/install.py`.

### Removed
- Hard-coded names for the owner and for sessions; roles and names come from the config.
- The automatic loading of `AGENTS.md`, and the turn log being on by default.
- Windows PowerShell 5.1 and non-Windows systems are not supported in 2.0 (PowerShell 7 on Windows only).

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `flow` or `*`).
- Old skill names keep working through redirect skills created by the migrate step, until 3.0.0.
