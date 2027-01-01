[Tiếng Việt](README.md) · English

# 🛠️ q-code: debugging with evidence, small checked changes, writing and judging tests, performance, Rust, Go, C++, porting

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

> Renamed in 3.0.0: `code` → `q-code`, `/code:<skill>` → `/q-code:<skill>`; the aliases for the old names were removed in 3.1.0.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Gives Claude ways of working on code, most with a check command: find the cause of a bug, make the smallest change, write tests and prove that they catch faults, measure before optimising, Rust / Go / C++ rules, port code to another language, scripts for repeated work |
| Good for | A test fails for an unknown reason; a change from a ticket; slow code; a Rust / Go / C++ project; moving a module to another language. With or without git |
| Not for | Reviewing a finished change (`q-review` or `/code-review`); simplifying code (`/simplify`); security review (`/security-review`) |
| Runs by itself when | `debug`, `change`, `rust` when the request matches their description; the `q-core` router names `/q-code:debug` when a test / build command just failed and `/q-code:change` after code was edited without a test run |
| Writes to | Only the code you ask to change; script files (`script`), timing results (`q code bench … --out`), comparison reports (`q code golden-diff --report`) are always new files |
| Needs | Claude Code; the `q` command of Q Kit for the machine checks (without `q`, the skill gives the way by hand and says what was not checked); the installed `cargo`, `go` or C++ compiler for that language; nothing is downloaded (except for `rattle`: it needs a checkout of the Rattle repository, about 1 GB) |

| Skill | Try | You get |
|---|---|---|
| 🐞 `debug` | `/q-code:debug test_total is wrong for an empty cart` | A cause with evidence, a failing test that then passes, temporary logs removed |
| ✏️ `change` | `/q-code:change add a discount code` | Smallest change, project checks pass, a done-list report |
| 🎯 `test` (beta, typed, or by itself when the request is about writing or judging tests) | `Write tests for src/price.py` | Tests for code that exists, with the list of faults they would still miss; a verdict on an old suite; a table of test cases from a specification; repair of flaky tests |
| ⏱️ `perf` (typed) | `/q-code:perf CSV import of 10,000 rows takes 4 seconds` | Before / after numbers (median), the hot spot from a profiler |
| 🦀 `rust` | `/q-code:rust add an export command` | `cargo fmt / check / clippy / test` in order, offline; rules for raw pointers and FFI |
| 🐹 `go` (typed, or by itself with a `.go` file) | `/q-code:go fix the timeout bug` | `gofmt -l`, `go vet`, `go test` in order, no module download |
| 🧷 `cpp` (typed, or by itself with a C++ file) | `/q-code:cpp fix the warnings in parser.cpp` | C++ rules by topic (lifetime, concurrency, performance); compile with warnings, clang-tidy, sanitizers |
| 🔁 `port` (typed) | `/q-code:port tools/parser.py rust` | Module by module: behaviour tests in the source language, same inputs on both sides |
| 📜 `script` (typed, or by itself when a `.sh`, `.ps1`, `.bat` or `.cmd` file is the work) | `/q-code:script count orders by status` | A script that meets the 7-point contract; separate pages for Bash and PowerShell |
| 🧪 `rattle` (beta, typed) | `/q-code:rattle prove this function` | Write and prove Rattle programs; says what a checker accepted |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-code:debug …` | Builds a repro command, lists hypotheses, writes a failing test, fixes, scans temporary logs | Logs left: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/q-code:change …` | Done-list, checks before the edit, search for every use (with a KB: `q kb brief`), smallest change, checks again, `shortcut:` scan | `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/q-code:perf …` | Baseline, one change at a time, old and new measured in turns with `q code bench pair --apply` | Median, min, max (ms); exit 1 when slower than the baseline by more than 10 % |
| `/q-code:port …` | Module inventory, golden outputs in the source language, one module at a time, `q code golden-diff --apply` | Per input: match or difference (exit code, stdout); a diff when they differ |

A command that runs or writes something only prints what it would do; `--apply` does it.

## 🔬 How it works inside

Both figures are built from the `.json` specs of the same name in `docs/img/` with `q-design`.

![The debug loop: repro command, 3–5 hypotheses, tagged temporary logs, failing test, smallest fix, logs removed, the log scan exits 0](docs/img/c1-debug-loop.en.svg)

![The checked small change: done-list, comparison base, smallest change, project checks, shortcut: scan](docs/img/c2-small-change.en.svg)

**Technology:** `SKILL.md` and the reference pages are Markdown; the `q code …` commands are a Rust program that calls the `cargo`, `go` or compiler already on the machine without a shell; most commands have `--json`.

**Key techniques** (each with its source file):

1. 🏷️ **Temporary logs tagged by hypothesis.** Each debug log line carries `[DBG-H2]` for its hypothesis; at the end `q code log-tags` scans the tree and exits 1 when any is left (`skills/debug/SKILL.md`).
2. 🔎 **Four ways to narrow a failure.** It worked before (`git bisect`), it fails sometimes, several parts in a chain, it works here and fails there (`skills/debug/references/narrowing.md`). A cause outside the code needs a line `Evidence: <command> → <output>`.
3. ✂️ **A shortcut needs a reason.** A deliberate shortcut is marked `shortcut: <what was skipped, why>`; `q code shortcuts` lists them all and exits 1 when a reason is missing (`skills/change/SKILL.md`).
4. ⏱️ **Timing in turns, by median.** `q code bench pair` runs the old and the new version in turns, so a slow phase of the machine hits both; `compare` checks two results by median with a 10 % threshold; result files are never overwritten (`skills/perf/SKILL.md`).
5. 📴 **Rust / Go checks without network.** `q code rust-check` adds `--offline` to cargo and runs `clippy -D warnings`; `q code go-check` sets `GOPROXY=off`, `GOTOOLCHAIN=local`, so nothing is downloaded. Both stop at the first failed step.
6. 📐 **Rules with codes per language.** `q code rules <language> --group <GROUP>` prints the rules with level, lowest version and check; a project rule always wins.
7. 🔁 **Golden comparison for porting.** `q code golden-diff` runs both versions on the same input folder and compares exit code and stdout (`skills/port/SKILL.md`).
8. 🧱 **The 7-point script contract.** `q code script-skeleton new` writes a skeleton that meets it; `check` tests five points by machine, the rest is read by eye (`skills/script/SKILL.md`).
9. 🎯 **Tests judged by breaking the code.** `q code mutate` changes one spot at a time (`<` to `<=`, a number by one, a call left out) in a copy of the project, runs the tests and lists what they did not notice; 12 languages, no library needed (`skills/test/SKILL.md`).

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skills `debug`, `change`, `rust` | Debug with evidence; small checked change; Rust rules and checks | [debug](skills/debug/SKILL.md) · [change](skills/change/SKILL.md) · [rust](skills/rust/SKILL.md) |
| ⚡ By file, by word | skills `go`, `cpp`, `script`, `test` (beta) | Go rules; C++ rules; scripts for repeated work: the router brings them with a file of the kind; writing and judging tests: when the request is about that | [go](skills/go/SKILL.md) · [cpp](skills/cpp/SKILL.md) · [script](skills/script/SKILL.md) · [test](skills/test/SKILL.md) |
| ⌨️ Typed only | skills `perf`, `port`, `rattle` (beta) | Measure before optimising; porting; Rattle programs | [perf](skills/perf/SKILL.md) · [port](skills/port/SKILL.md) · [rattle](skills/rattle/SKILL.md) |
| 🪝 Hook | `q-core` router | Starts nothing at session start; reminder lines come from the `q-core` router | [q-core README](../q-core/README.en.md) |
| 📜 Command | `q code log-tags`, `mutate`, `check-report`, `shortcuts`, `script-skeleton`, `bench`, `rules`, `lang-detect`, `lang-scan`, `rust-check`, `go-check`, `cpp-check`, `golden-diff` | The checks of each skill | [docs/details.en.md](docs/details.en.md) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-code@qkit`
3. Open a new session. The plugin has no folder installer yet: use it as a plugin.

### ✅ Check that it works

From the repository root, on 22/12/2026 (Linux):

- `cargo test --locked -p qcode` (in `rust/`) → `129 passed; 0 failed`.
- 6 output cases in `evals/`: `claude plugin eval` finds them all; no scored run yet.
- [ ] Your own check: open a new session and type `/q-code:`; the list shows the skills of the table above.

### Uninstall

`/plugin uninstall q-code@qkit` · The plugin writes nothing into the project except the changes you asked for and the result files you requested.

## ⚙️ Configuration

The plugin has no settings of its own. Turn reminder lines on or off with `qkit.auto.json` or say "auto status" ([q-core README](../q-core/README.en.md)).

| Key | Default | Meaning |
|---|---|---|
| `debug` | on | Names `/q-code:debug` when a test / build command just failed |
| `code-check` | on | Reminds to run tests and the `/q-code:change` checklist after code edits |

## 📏 Context cost

Measured with `qdev budget-check --plugin plugins/q-code` (in the repository, 22/12/2026).

| Layer | Measure |
|---|---|
| Always loaded (skill descriptions) | 707 characters (`rust` 264, `debug` 214, `change` 229); skills called by command are not counted; cap 1,800 per plugin, 5,200 for the set |
| When used (`SKILL.md`) | 5 to 7 KB per skill (target 6,144 bytes), `rattle` 8,329 and `test` 13,340 bytes; a reference page is at most 8,192 bytes, and only the page that fits is read |
| Hook | The plugin starts nothing at session start; reminder lines ≤ 200 characters come from the router |

## 🔒 Safety

- Network: check commands and hook make no network calls; `rust`, `go` block crate / module downloads; a new crate, module or `unsafe` needs your agreement.
- `--apply` runs project code (tests, build scripts): use it on trusted code only. `q code mutate` works in copies in the temporary folder, removes them, also when it is stopped, and edits no file of the project; tests that reach an outside service still reach the real one ([limits](docs/details.en.md)).
- Writes: the code you asked to change; result files are always new, never overwritten. `MANIFEST.json` holds the SHA-256 of every file.

## ⚠️ Known limits

- `q code script-skeleton check` reads Python scripts only. The PowerShell page follows Microsoft's documentation; its examples were not run.
- The trigger cases are format-checked only after this rewrite, not yet run again with real Claude.
- The plugin has no folder installer yet.
- `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md` are beta: text only, not verified with a tool.

## More details

<details>
<summary>Upgrade · Tests · Licence</summary>

Upgrade: the 2.x names (`/code:*`) no longer work from 3.1.0. Since 2.3.0 the skill `tool` is named `script`. Steps: `UPGRADING.en.md` at the repository root and [CHANGELOG.md](CHANGELOG.md).

Tests: `cargo test --locked -p qcode` (in `rust/`). Trigger cases: `evals/*.triggers.json`; output cases: [docs/details.en.md](docs/details.en.md).

Licence Apache-2.0 (`LICENSE` at the repository root). Copied and adapted parts: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
