# Changelog — q-core

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- The program `q` (Rust) replaces the Python scripts of the whole kit. `boot/q-boot` downloads it at session start from the GitHub release and runs it only when its SHA-256 matches; `--from <URL|folder>` installs it from another place. Later sessions download nothing.
- Commands: `q core help|status|setup`, `q doctor`, `q auto status|on|off`, `q setup`.
- Reminder items `plugin-hint` (10), `lang-rules` (11) and `skill-hint` (12): name the plugin or the language and stack skill that fits the edited file.
- `setup`: the commands are `claude plugin install … --scope project`, run one by one after your yes; a cloud branch; how to remove the kit and what data stays.
- `doctor`: rows for the program (`program`, `path`), Git Bash (`bash`), old names and settings (`team-old`, `schema`, `env`, `models`, `tasks`, `mkt-path`, `qkb-cmd`).

### Changed
- **[BREAKING]** Windows x64 and Linux x64 only; macOS and Linux arm64 stay on 3.1.0. Python is not needed any more. Windows needs Git for Windows.
- **[BREAKING]** The Go router `q.exe` of 3.x and its switches (`QKIT_ROUTER`, `go/bin/q.exe.off`) are gone.
- `help`: a question about a task gets at most five fitting skills; the full list comes on request.
- The four skills run their read-only commands without a permission prompt, and say what to check by hand when `q` is missing.
- Router: reads the enabled plugins from the settings files (user, project, local; the nearest scope decides) and the folder install records; stays silent for turns you did not type and in sub-agents.
- Reminders 6 (`writing-file`) and 7 (`code-check`) come once per write or edit, no repeat in the next turn.
- The router reads `.writing-style/style.config.json` of the project (`enabled`, `skill_name`, `prompt_reminder.*`, `file_reminder.*`); a missing or broken file keeps the defaults. Key table: `docs/guide/auto.md` at the repository root.
- Bundle version 4.0.0.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.
- **[BREAKING]** New state names: `qkit.auto.json`, `.qkit.json`, state folder `qkit/state/`, line prefix `[qkit]` (3.0.1: `ai-skills.auto.json`, `.ai-skills.json`, `ai-skills/state/`, `[ai-skills]`). An old name is read while the new file does not exist.
- Go router (experimental; red proof 24/24) built again for the new names: Go 1.27.5, SHA-256 `4b9d22b81f2a…`.
- `doctor`: warns when plugins are enabled under both `@ai-skills` and `@qkit`, names each old key with its settings file. `tools/install/upgrade.ps1` does not settle this case by itself when the project is already on 3.1.0 or holds two versions: set the named keys to `false`. The line warns against removing a marketplace by hand, which deletes plugin options and data.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- Go router runs first (experimental; red proof 24/24), Python is the fallback: the release zip ships `go/bin/q.exe` (Go 1.27.5, SHA-256 `642f40b649e1…`); `hooks/run-hook.sh` checks it once (`auto.py go-verify`: SHA-256 in `lib/aiskills/gorouter.py` + `q.exe --selftest`, file `go/bin/q.exe.ok`), then lets it answer; any problem or a non-zero exit lets Python answer. Off: `QKIT_ROUTER=python` or `go/bin/q.exe.off`. `hooks/hooks.json` unchanged.
- `doctor` step `router`: one more line, which router answers and why.
- Tests: `tests/test_go_first.py` (Go answers, missing / broken `q.exe`, failing run, switches, selftest failure).

## [3.0.0] - not released (ships as 3.0.1)

### Added
- New plugin `q-core`, the Q Kit base. Its `hooks/hooks.json` runs `auto.py hook --plugin q-core` once per event (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): one Python process decides the reminder line of every plugin present. Before 3.0 each of the 6 plugins started its own process per event.
- `auto.py hook --register` (the other plugins, SessionStart only): records the plugin as present and exits without output.
- `auto.py selftest [--json]`: one router round in a temporary state folder; used by `status` and `doctor`.
- `doctor.py` check `router`: q-core not enabled next to reminder plugins, a q-core `hooks.json` without the router for an event, a plugin still in the 2.x layout (WARN); selftest failure (FAIL).
- Four typed skills (`disable-model-invocation: true`, no always-on cost): `help`, `status`, `doctor`, `setup`, with `scripts/qcore.py`.
- Reminder groups: a translation prompt names `/q-write:translate`, a mail prompt `/q-write:mail`, a glossary prompt `/q-write:glossary` (no longer `kb-first`).
- Tests: `tests/test_q_core.py`; router tests and red proofs in `tools/tests/test_auto.py`.
