# Changelog — code

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- Rule packs for Rust, Go and C++ in `shared/rules/` of the repository: `rust.rules.tsv` (93 rules), `go.rules.tsv` (35), `cpp.rules.tsv` (39). One rule has a code (`RUST-ERR-01`, `GO-CONC-02`, `CPP-LIFE-05`), a level (`critical`, `high`, `medium`), the lowest language version it needs, a status (`stable` or `beta`), one sentence and a machine check (a clippy, rustc, `go vet` or clang-tidy name, a scan pattern, or `read`). A project rule wins over a pack rule.
- Scan patterns with a bad and a good sample each: `unsafe` with no `// SAFETY:` line and `unwrap()` outside tests (Rust), a `go` statement with no owner in sight (Go), bare `new` / `delete` (C++).
- New skill `rattle` (beta, typed): machine check, pinned commit, a route that needs AnTT only, and a table of what was proved and what was not.
- Skill `rust`: a topic file per subject (ownership, errors, async, unsafe, API, Cargo, performance, tests, WebAssembly, embedded and others), lint settings in `assets/`, and five digests of public Rust guides in `references/guides/`. The skill `port` works from any source language and has its own checklist.
- New typed skill `cpp` with the topic files `cpp-core.md`, `cpp-lifetime.md`, `cpp-concurrency.md`, `cpp-perf.md`, `cpp-build.md` (sanitizers, clang-tidy, CMake), and 24 trigger cases (`evals/cpp.triggers.json`). The skill count of the plugin rises by one; `cpp` is called by command, so the always-loaded descriptions do not grow.
- Skill `go`: four topic files (`go-core.md`, `go-concurrency.md`, `go-perf.md`, `go-project.md`) and a table "task → group → topic file".
- Skill `rust`: topic files (`rust-ownership.md`, `rust-api.md`, `rust-errors.md`, `rust-async.md`, `rust-unsafe.md`, `rust-perf.md` and more), digests of public Rust guides in `references/guides/`, two lint files in `assets/`.
- New skill `rattle` (beta, typed): machine check, pinned commit, a route with AnTT alone, a table of claims.
- Skill `perf`: `references/perf-lowlevel.md`; a noise baseline and runs in turns (`q code bench pair`); a section on time that is not CPU time.
- Skill `debug`: `references/narrowing.md` (`git bisect`, a failure that comes and goes, several parts in a chain, two machines).
- Skill `script`: pages for Bash and PowerShell.
- Six output cases for `claude plugin eval`.
- Beta topic files, text only and not verified: `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md`. Each starts with its beta line; a beta rule gives suggestions only.

### Changed
- Bundle version 4.0.0.
- Claude may open the skill `rust` by itself; it was typed only in 3.x. The limit on always-loaded descriptions of the whole set rises from 5,000 to 5,200 characters.
- Skills `change` and `debug`: a three-row routing table (`.rs`, `.go`, C++ file → `q code lang-detect`, then `q code rules <lang> --group …`).
- `change`: a baseline before the first edit, a search for every use of what changes, results only from a run after the last edit, hand-over to `q-review`, `q-flow` and `debug`.
- `debug`: a cause outside the code cites `Evidence: <command> → <output>`; three fixes in a row that did not hold stop the work.
- `script`: the finished script runs twice; the second run changes nothing.
- `rust`: opened by Claude itself (it was typed only); its checks cover the whole workspace and download nothing.
- `port`: works with `q code golden-diff`, without Python.
- `go`: steps for CRLF files, `go.work`, an old toolchain, `-race` without cgo and staticcheck.
- `change`, `debug`, `script`, `perf`, `go` and `cpp` call `q` and say what to do by hand when it is missing.
- `THIRD-PARTY-NOTICES.md`: the plugin now holds copied and adapted third-party text (BeautifulRust, MIT); its notice is reproduced.
- `hooks/hooks.json`: the `SessionStart` command `--register` is gone; the `q-core` router reads the enabled plugins itself.
- Shared copies (`lib/aiskills/`): router reads the enabled plugins itself (no `--register` at session start), reminders 6 and 7 come once per write or edit (K-7), the project's `.writing-style/style.config.json` is read (K-9), 9 new doctor groups.

### Removed
- `skills/go/references/go-patterns.md` and `skills/rust/references/rust-patterns.md`: their content moved into the topic files.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.
- Shared copies (`lib/aiskills/`): new state names (`qkit.auto.json`, `.qkit.json`, state folder `qkit/state/`, line prefix `[qkit]`; an old name is read while the new file does not exist) and the doctor check for plugins enabled under both `@ai-skills` and `@qkit`.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).

## [3.0.0] - not released (ships as 3.0.1)

### Changed
- Bundle version 3.0.0. The set is now Q Kit (marketplace `qkit`); this plugin is `q-code` (2.x: `code`), its skills are `q-code:<skill>`; old → new names are listed in `shared/rename-map.json` (rows kept until 3.1.0), upgrade steps in `UPGRADING.md` at the repository root.
- Hooks: at SessionStart the plugin only registers itself (`auto.py hook --plugin q-code --register`); prompts and tool events are handled by the `q-core` router.
- New typed skills `perf` (`bench.py`), `rust` (`rust_check.py`), `go` (`go_check.py`) and `port` (`golden_diff.py`); every script prints a plan and runs only with `--apply`.

## [2.4.0] - 2026-12-11

### Added
- `code:debug`: new `scripts/check_report.py` (D01–D03: cited cause, "Not reviewed, with reason" section).

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).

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
- Skill `tool` renamed to `script` (`/code:script`, see Migration). Descriptions rewritten inside the 4,000-character budget.
- `change` uses the standard sentences of `COMMON-RULES.md`; `debug` and `script` keep their own `$ARGUMENTS` sentence.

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

### Changed
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- No change in the skills or scripts.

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

