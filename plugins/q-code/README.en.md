[Tiếng Việt](README.md) · English

# 🛠️ q-code: debugging with evidence, small checked changes, performance, Rust, Go, C++, porting

Version 4.0.0 · Apache License 2.0 · One of the independent plugins of this repository; it runs on its own, no other plugin needed. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

> Renamed in 3.0.0: `code` → `q-code`, `/code:<skill>` → `/q-code:<skill>`; the aliases for the old names were removed in 3.1.0.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Gives Claude nine ways of working on code, most with a checker: find the cause of a bug, make the smallest change, measure before optimising, Rust / Go / C++ working rules, port code to another language, scripts for repeated work |
| Good for | A test fails for an unknown reason; a change from a ticket; slow code; a Rust / Go / C++ project; moving a module to another language. With or without git |
| Not for | Reviewing a finished change (`q-review` or `/code-review`); simplifying code (`/simplify`); security review (`/security-review`) |
| Runs by itself when | `debug`, `change`, `rust` when the request matches their description; the `q-core` router names `/q-code:debug` when a test / build command just failed and `/q-code:change` after code was edited without a test run |
| Writes to | Only the code you ask to change; script files (`script`), timing results (`bench.py --out`), comparison reports (`golden_diff.py --report`) are always new files |
| Needs | Claude Code, Python 3.8 or later (standard library only); `cargo` for `rust`, `go` for `go` (the installed one; nothing is downloaded) |

| Skill | Try | You get |
|---|---|---|
| 🐞 `debug` | `/q-code:debug test_total is wrong for an empty cart` | A cause with evidence, a failing test that then passes, temporary logs removed |
| ✏️ `change` | `/q-code:change add a discount code` | Smallest change, project checks pass, a done-list report |
| ⏱️ `perf` (new) | `/q-code:perf CSV import of 10,000 rows takes 4 seconds` | Before / after numbers (median), the hot spot from a profiler |
| 🦀 `rust` (new) | `/q-code:rust add an export command` | `cargo fmt / check / clippy / test` in order, offline |
| 🐹 `go` (new, typed) | `/q-code:go fix the timeout bug` | `gofmt -l`, `go vet`, `go test` in order, no module download |
| 🧷 `cpp` (new, typed) | `/q-code:cpp fix the warnings in parser.cpp` | C++ rules by topic (lifetime, concurrency, performance); no check command yet |
| 🔁 `port` (new, typed) | `/q-code:port tools/parser.py rust` | Module by module: behaviour tests in the source language, same inputs on both sides |
| 🧪 `rattle` (beta, typed) | `/q-code:rattle prove push in stack.rt` | Writes and proves Rattle programs; says what a checker accepted |
| 📜 `script` (typed) | `/q-code:script count orders by status` | A script that meets the 7-point contract, machine-checked |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-code:debug …` | Builds a repro command, lists hypotheses, writes a failing test, fixes, scans temporary logs | Logs left: `log_tags: FAIL; 1 tagged line(s) in 1 file(s); labels H2; …` |
| `/q-code:change …` | Done-list, smallest change, project checks, `shortcut:` scan | `shortcuts: 1 found in 1 file(s); 0 without a reason; …` |
| `/q-code:perf …` | Baseline with `bench.py run --apply`, one change at a time, measure again, `bench.py compare` | Median, min, max (ms); exit 1 when slower than the baseline by more than 10 % |
| `/q-code:port …` | Module inventory, golden outputs in the source language, one module at a time, `golden_diff.py --apply` | Per input: match or difference (exit code, stdout); a diff when they differ |

Every script is a dry run by default (prints the commands); only `--apply` runs them.

## 🔬 How it works inside

Both figures are built from the `.json` specs of the same name in `docs/img/` with `q-design`.

![The debug loop: repro command, 3–5 hypotheses, tagged temporary logs, failing test, smallest fix, logs removed, log_tags.py exits 0](docs/img/c1-debug-loop.en.svg)

![The checked small change: done-list, comparison base, smallest change, project checks, shortcut: scan](docs/img/c2-small-change.en.svg)

**Technology:** Python 3.8 standard library; `git`, `cargo`, `go` and profilers already on the machine are called through `subprocess` without a shell; results in JSON.

**Key techniques** (each with its source file):

1. 🏷️ **Temporary logs tagged by hypothesis.** Each debug log line carries `[DBG-H2]` for its hypothesis; at the end `log_tags.py` scans the tree and exits 1 when any is left (`skills/debug/scripts/log_tags.py`).
2. ✂️ **A shortcut needs a reason.** A deliberate shortcut is marked `shortcut: <what was skipped, why>`; `shortcuts.py` lists them all and exits 1 when a reason is missing (`skills/change/scripts/shortcuts.py`).
3. ⏱️ **Median timing.** `bench.py run` runs the command without a shell, W warm-ups then N timed runs, and prints median / min / max; `compare` checks two results by median with a 10 % threshold; results are opened in mode `x`, so nothing is overwritten (`skills/perf/scripts/bench.py`).
4. 📴 **Rust / Go checks without network.** `rust_check.py` adds `--offline` to every cargo call and runs `clippy -D warnings`; `go_check.py` sets `GOPROXY=off`, `GOFLAGS=-mod=readonly`, `GOTOOLCHAIN=local`, so nothing is downloaded and `go.mod` is not changed. Both stop at the first failed step (`skills/rust/scripts/rust_check.py`, `skills/go/scripts/go_check.py`).
5. 🔁 **Golden comparison for porting.** `golden_diff.py` runs two commands (old, new) on the same input folder, passing each file as an argument or on stdin, and compares exit code and stdout; `--trim` ignores trailing whitespace (`skills/port/scripts/golden_diff.py`).
6. 🧱 **The 7-point script contract.** `script_skeleton.py new` writes a skeleton that meets it (30,000-character output cap, `--json`, a non-zero exit on failure, a `Fix:` hint, `--apply` when writing files…); `check` prints `FAIL C<n>` for each missing point (`skills/script/scripts/script_skeleton.py`).
7. 🧬 **Red proof by mutation.** Every script has deliberately broken copies that must turn the tests red: the 4 new scripts have 26 mutants, all 26 caught (`tests/red_proof_part13.py`); the 3 older scripts: `tests/red_proof_code_scripts.py`.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skills `debug`, `change`, `rust` | Debug with evidence; small checked change; Rust rules | [debug](skills/debug/SKILL.md) · [change](skills/change/SKILL.md) · [rust](skills/rust/SKILL.md) |
| ⌨️ Typed only | skills `perf`, `go`, `cpp`, `port`, `rattle`, `script` | Measure before optimising; Go rules; C++ rules; porting; Rattle (beta); scripts for repeated work | [perf](skills/perf/SKILL.md) · [go](skills/go/SKILL.md) · [cpp](skills/cpp/SKILL.md) · [port](skills/port/SKILL.md) · [rattle](skills/rattle/SKILL.md) · [script](skills/script/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | Starts nothing at session start; reminder lines come from the `q-core` router | [q-core README](../q-core/README.en.md) |
| 📜 Script | `log_tags.py`, `shortcuts.py`, `script_skeleton.py`, `check_report.py`, `bench.py`, `rust_check.py`, `go_check.py`, `golden_diff.py` | The checker of each skill; standard library only | [docs/details.en.md](docs/details.en.md) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-code@qkit`
3. Open a new session. The plugin has no folder installer yet: use it as a plugin.

### ✅ Check that it works

From the repository root, on 14/12/2026:

- `python -I -B plugins/q-code/tests/test_part13_skills.py` → 39 tests OK (bench 10, rust 6, go 6, golden 10, skill files 7).
- `python -I -B plugins/q-code/tests/red_proof_part13.py` → `red proof part13: OK (26 mutants)`.
- One real run each: `go_check.py --apply` (Go 1.27.5) PASS fmt / vet / test; `rust_check.py --apply` (cargo 1.100.1) PASS fmt / check / clippy / test.
- [ ] Your own check: open a new session and type `/q-code:`; the list shows 8 skills.

### Uninstall

`/plugin uninstall q-code@qkit` · The plugin writes nothing into the project except the changes you asked for and the result files you requested.

## ⚙️ Configuration

The plugin has no settings of its own. Turn reminder lines on or off with `qkit.auto.json` or say "auto status" ([q-core README](../q-core/README.en.md)).

| Key | Default | Meaning |
|---|---|---|
| `debug` | on | Names `/q-code:debug` when a test / build command just failed |
| `code-check` | on | Reminds to run tests and the `/q-code:change` checklist after code edits |

## 📏 Context cost

Measured with `python -I -B tools/budget_check.py --plugin plugins/q-code` (in the repository, 22/12/2026).

| Layer | Measure |
|---|---|
| Always loaded (skill descriptions) | 726 characters (`rust` 271, `debug` 247, `change` 208); the 6 typed-only skills (1,638 characters) are not counted; cap 1,800 per plugin, 5,200 for the set |
| When used (`SKILL.md` body) | `rattle` 8,305 · `cpp` 6,677 · `rust` 5,808 · `debug` 5,582 · `port` 5,370 · `go` 5,058 · `change` 4,861 · `perf` 3,851 · `script` 3,798 bytes |
| Hook | The plugin starts nothing at session start; reminder lines ≤ 200 characters come from the router |

## 🔒 Safety

- Network: scripts and hook make no network calls; `rust`, `go` block crate / module downloads; a new crate, module or `unsafe` needs your agreement.
- `--apply` runs project code (tests, build scripts): use it on trusted code only.
- Writes: the code you asked to change; result files are always new, never overwritten. `MANIFEST.json` holds the SHA-256 of every file.

## ⚠️ Known limits

- `script_skeleton.py check` reads Python scripts only.
- `perf` trigger cases are format-checked only, not yet blind-tested with real Claude. The tests of the 4 new skills take about 160 seconds on Windows.
- The plugin has no folder installer yet.
- `cpp-qt.md`, `cpp-embedded.md`, `cpp-gpu.md` are beta: text only, not verified with a tool.

## More details

<details>
<summary>Upgrade · Tests · Licence</summary>

Upgrade: the 2.x names (`/code:*`) no longer work from 3.1.0. Since 2.3.0 the skill `tool` is named `script`. Steps: `UPGRADING.en.md` at the repository root and [CHANGELOG.md](CHANGELOG.md).

Tests, from the repository root: `python -I -B -m unittest discover -s plugins/q-code/tests`; red proof: `tests/red_proof_code_scripts.py`, `tests/red_proof_part13.py`. Trigger cases are in `evals/`.

Licence Apache-2.0 (`LICENSE` at the repository root). Copied and adapted parts: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
