# Changelog — q-core

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Changed
- Bundle version 4.0.0.
- Router: reads the enabled plugins from `enabledPlugins` (user, project, local; the nearest scope decides) and the folder install records; session start runs 2 processes instead of 8. `PostToolUse` matcher `Skill|Read|Bash|PowerShell|Write|Edit|MultiEdit|NotebookEdit`; `PostToolUseFailure` adds `PowerShell`. `Read` is in the matcher because the design chain marks steps by reads.
- **K-7**: reminders 6 (`writing-file`) and 7 (`code-check`) come once per write or edit, no repeat in the next turn. A `pending` key left by 3.1.0 is cleared.
- **K-9**: the router reads `.writing-style/style.config.json` of the project (`enabled`, `skill_name`, `prompt_reminder.*`, `file_reminder.*`); a missing or broken file keeps the 3.1.0 behaviour. Key table: `docs/guide/auto.md` at the repository root.
- **[BREAKING]** Go router `q.exe` built again with these changes: Go 1.27.5 windows/amd64, 3,617,280 bytes, SHA-256 `ff48678178bbe3f9d54aac997d93b97089d995d4aeb4738bf619c7bbd4ad9ad4`. The 3.1.0 `q.exe` is no longer accepted (marked `.bad`, Python answers).
- `doctor`: 9 new groups (`team-old`, `schema`, `env`, `models`, `tasks`, `runtime`, `bash`, `mkt-path`, `qkb-cmd`), WARN only. D6 (K-6): one line for all folder-install reminder scripts, names the folder install version, advises `qkit_setup.py plan --way plugin|folder`.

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
