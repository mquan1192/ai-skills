# Changelog — code

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.3.0] - 2026-12-31

### Added
- New beta skill `test`: tests for code that exists, a verdict on an old suite, a table of test cases from a specification, repair of flaky or slow tests. The expected value comes from the requirement, a fault found in the product stands first in the report, and the tests are proved by breaking the code. The router brings it by the words of the request (Vietnamese, English, Japanese).
- `script` also comes by itself when a `.sh`, `.bash`, `.ps1`, `.psm1`, `.bat` or `.cmd` file is named in the prompt or edited (not when it is only read or run). A new section says how to change a script that exists without rebuilding it.
- `q code mutate --files F --apply -- <test command>`: one change at a time (`<` to `<=`, a number by one, a call left out) in copies of the project in the temporary folder. Exit 0 = every change noticed, 1 = the list of those that were not, 2 = no result (the tests fail before any change, are flaky, leave something behind outside the project folder or do not read the file). A failure counts only while the unchanged code still passes; changes that do not compile are counted apart. A stopped run ends its tests and removes its copies. `--patch` takes only the lines of a change, `--max 0` tries all of them. Python, TypeScript, JavaScript, C#, Java, Kotlin, Swift, PHP, Zig, Rust, Go and C++.

### Changed
- `change`: the page on test mistakes names `q code mutate --patch` for logic where a wrong limit is costly.
- `change`, `debug`, `rust` and `port` use `q kb brief` when the project has a `.qkb/` folder: before the first edit to tell you which modules, tests and decisions the change touches, after the last one to check every user. The report names the KB pages that cite the changed lines.
- The README names the rules of the `rust` skill for raw pointers and FFI.
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Added
- `rust`: 13 rules for raw pointers and FFI (`RUST-UNSAFE-15` to `-27`) and `RUST-ASYNC-14` (lock order); the Rust pack has 107 rules, all 15 packs 472. Two new topic files, `rust-unsafe-ptr.md` and `rust-ffi.md`, hold the examples from `RUST-UNSAFE-07` on. Ideas only, rewritten; the sources are in `THIRD-PARTY-NOTICES.md`.
- `rust`: notes on retries, error replies, money, the order of settings, the end of a channel, and the error codes `E0506` and `E0793`.

### Changed
- Bundle version 4.2.0.

### Not checked
- The examples of the new `unsafe` rules were run on Linux only. Under Miri the call to the C function `abs` in the example of `RUST-UNSAFE-09` was left out, because Miri cannot run it.
- The new rules were not measured before and after with a model.

## [4.1.0] - 2026-12-24

### Added
- `go` and `cpp` come in by themselves: with the first file of the language, `q-core` puts the text of the skill in front of Claude (reminder item 12, `skill-hint`). Typing the command still works.
- `port`: `references/live-switch.md`, how to switch a live system over step by step.
- `change`: `references/test-mistakes.md`, mistakes that make a test pass without checking anything.
- `script`: rules for a tool that others use (normal and error output, terminal, options, exit codes).
- `q code rules` and `q code lang-scan` know HTML, CSS and JavaScript: 15 languages, 458 rules.

### Changed
- **JavaScript is a language of its own.** `lang_rules.languages: ["typescript"]` no longer scans `.js`, `.jsx`, `.mjs` and `.cjs`; add `"javascript"`. The names `javascript`, `js` and `jsx` no longer cover `.ts` and `.tsx`; add `"typescript"`. The key is in `.review/review.config.json`.
- Language detection: a `package.json` without TypeScript means JavaScript.
- `port` and `rust`: one table says when to open each reference file.
- Bundle version 4.1.0.

### Not checked
- The new rules in `port`, `change` and `script` were not measured before and after.

## [4.0.0] - 2026-12-22

### Added
- Rule packs for Rust (93 rules), Go (35) and C++ (39), read with `q code rules <language>`. A rule has a code (`RUST-ERR-01`), a level, the lowest language version it needs, a status (`stable` or `beta`) and a machine check or `read`. A project rule wins over a pack rule.
- `q code lang-detect` names the languages of a project. `q code lang-scan` finds candidates: `unsafe` with no `// SAFETY:` line and `unwrap()` outside tests (Rust), a `go` statement with no owner in sight (Go), bare `new` / `delete` (C++).
- New typed skill `cpp`: topic files for core rules, lifetime, concurrency, performance and build (sanitizers, clang-tidy, CMake).
- New typed skill `rattle` (beta): machine check, pinned commit, a route that needs AnTT only, a table of what was proved and what was not.
- Skill `rust`: one topic file per subject (ownership, errors, async, unsafe, API, Cargo, performance, tests, WebAssembly, embedded and others), lint settings in `assets/`, five digests of public Rust guides in `references/guides/`.
- Skill `go`: topic files `go-core.md`, `go-concurrency.md`, `go-perf.md`, `go-project.md`.
- Skill `perf`: `references/perf-lowlevel.md`; a noise baseline and runs in turns (`q code bench pair`); a section on time that is not CPU time.
- Skill `debug`: `references/narrowing.md` (`git bisect`, a failure that comes and goes, several parts in a chain, two machines).
- Skill `script`: pages for Bash and PowerShell.
- Beta topic files `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md`: suggestions only.
- Six output cases for `claude plugin eval`.

### Changed
- **[BREAKING]** The Python scripts of the skills are now `q code …` commands. Python is not needed. `q` comes with `q-core`; without it the skills say what to do by hand. Old and new names: `UPGRADING.en.md` at the repository root.
- Claude may open the skill `rust` by itself; it was typed only in 3.x. Its checks cover the whole workspace and download nothing.
- `change` and `debug` name the rule pack for Rust, Go and C++ files.
- `change`: a baseline before the first edit, a search for every use of what changes, results only from a run after the last edit, hand-over to `q-review`, `q-flow` and `debug`.
- `debug`: a cause outside the code cites `Evidence: <command> → <output>`; three fixes in a row that did not hold stop the work.
- `script`: the finished script runs twice; the second run changes nothing.
- `port`: works from any source language, with its own checklist.
- `go`: steps for CRLF files, `go.work`, an old toolchain, `-race` without cgo and staticcheck.
- `THIRD-PARTY-NOTICES.md`: the notice of the copied and adapted third-party text (BeautifulRust, MIT).
- Bundle version 4.0.0.

### Removed
- `skills/go/references/go-patterns.md` and `skills/rust/references/rust-patterns.md`: their content moved into the topic files.
- The hook of the plugin and its `hooks/` folder; the router of `q-core` speaks for it.

### Not checked
- The beta topic files were not verified with a tool. The PowerShell examples were not run.
- The trigger cases and the output cases were not run with a model after the rewrite.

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

