# Changelog — kb

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [2.1.0] - unreleased

### Changed
- `status` is faster: it re-hashes only files whose size or modification time changed (`status --deep` hashes every file; `verify` always does), and checks each folder for links once per scan.
- `qkb.py` puts its own folder on the import path, so it runs under `python -I` and the Windows embeddable Python.
- `hooks/run-hook.sh` starts faster: only bash built-ins run before Python, and the version check runs in the same Python process. `$AI_SKILLS_PYTHON` may now be a Windows path (drive letter and backslashes).
- The installer also tries `$AI_SKILLS_PYTHON` (an absolute path to an existing file) after the command the project already uses, before `python`, `python3` and `py -3`.

### Added
- `scripts/codemap.py`: generated code map of a source tree (index pages of classes and functions, `path:line`, flat `symbols.json`, `lookup` / `resolve` / `check`). Standard library only; links point at heading anchors as the engine computes them. Targets come from the command line or from `kb.config.json` (key `codemap`); no folder or project name is built in. Mode `codemap` of `kb-update`; details in `skills/kb-update/references/codemap.md`.
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd` (all plugins or some, dry run first); nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `kb-skill-bundle` becomes the plugin `kb` of the `ai-skills` marketplace. Skill, hook and document names follow the v2 naming rules.
- One writing skill: `kb-update` with the modes `ingest`, `add` and `publish` replaces the four v1 writing skills and their alias. It is manual-only (`disable-model-invocation`), because it publishes.
- `mode: solo` is the default: no manager folder, no manager session. `mode: team` keeps one writer: the KB manager's checkout is marked in `.qkb/local/`, everyone else uses `kb-request` (manual-only; a folder install copies it only in team mode).
- The engine (`qkb.py`, Q-KnowledgeBase 2.1.0-e3) moves from `.claude/skills/` to `.qkb/engine/`; the skill that runs it is `kb-engine`. Skills that call it declare `allowed-tools`.
- Hooks print fixed text from string tables (`i18n/vi.json`, `en.json`, `ja.json`; fallback vi → en → ja) and stay within a budget: session start one line of at most 200 characters and only when there is something to do; other notes at most 160 characters, once per session. The tool-use reminders (`kb_guard.py`) are off by default.
- No always-loaded rule file any more (v1 had one in `.claude/rules/`).
- README in two parts, Vietnamese (`README.md`) and English (`README.en.md`).
- Default config: replies follow the user's language (`language: auto`); the engine's search log is off.

### Added
- `setup/install.py` on the shared installer core: dry run first, backup, rollback, three-way check of edited files; `--init-data` for plugin users, `--mode team`, `--manager`, `--guard` / `--no-guard` (the choice is kept), `--allow` (read commands only).
- `scripts/kb_scaffold.py`: creates the empty KB of a new project part (never overwrites, never edits `kb.config.json`).

### Removed
- `hook_reminder.py` and its optional hook entry (it printed on every turn).
- The data-pack tool (`kbpack.py`) and the model download tools are not part of 2.0.

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `kb` or `*`).
- Old config keys are still read: `manager.solo` → `mode`, `languages.reply` → `language`.
- Redirect skills for the old skill names are made by the migration script (`setup/migrate.py`) and stay until 3.0.0.
- `setup/install.py` converts a v1 `kb.config.json` when it adopts it: `manager.solo` → `mode`, `languages.reply` → `language` (each change is printed). Uninstall keeps `kb.config.json` and `.qkb/config.json`.
