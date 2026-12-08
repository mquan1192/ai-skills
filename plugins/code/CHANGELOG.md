# Changelog — code

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [2.2.0] - 2026-12-09

### Added
- First version of the plugin `code`, three skills for any language and any project, with or without git. It does not repeat the built-in commands for code review, simplification and security review.
- Skill `debug` (`/code:debug`): a command that reproduces the failure comes before any hypothesis; 3 to 5 hypotheses that a test can reject; temporary logs tagged `[DBG-<label>]`; a failing test before the fix; tagged logs removed before reporting. Script `skills/debug/scripts/log_tags.py` finds tagged log lines left behind (exit 1 when any is left).
- Skill `change` (`/code:change`): the smallest change that does the job, nothing outside the request, the project's own checks run with their result shown before "done", and a final report of what changed, what was not checked and the risks. Deliberate shortcuts are marked `shortcut: <what and why>`; script `skills/change/scripts/shortcuts.py` lists them and fails on a shortcut without a reason.
- Skill `tool` (`/code:tool`, called by hand only): turn a repeated task into a script under the script contract (summary first, `--json`, exit codes, errors with a fix, output cap, dry run for writers). Script `skills/tool/scripts/script_skeleton.py`: `new` writes a skeleton that already follows the contract (dry run unless `--apply`), `check` tests a Python script against the contract.
- Tests `tests/test_code_scripts.py` with red proof `tests/red_proof_code_scripts.py`; trigger cases in `evals/`, including requests that belong to the built-in commands and must not call these skills.
- `README.md` and `README.en.md` of the plugin.

### Changed
- `change` description names rename, ticket and specification requests (it missed them before).
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

