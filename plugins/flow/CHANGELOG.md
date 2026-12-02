# Changelog — flow

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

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
