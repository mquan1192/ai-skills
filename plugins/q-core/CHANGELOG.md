# Changelog — q-core

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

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
