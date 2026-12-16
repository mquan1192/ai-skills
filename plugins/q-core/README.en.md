[Tiếng Việt](README.md) · English

# ⚙️ q-core: the base plugin of Q Kit, one router that names the right command for every plugin

Version 3.1.0 · Apache License 2.0 · The base plugin of the Q Kit set (new in 3.0.0). Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Takes every Claude Code hook event in **one** process, then tells Claude the right `/q-plugin:skill` command (at most one line per turn) for the Q Kit plugins that are on. Adds 4 typed commands: list plugins, show status, diagnose, plan the install |
| Good for | You use two or more Q Kit plugins; you want to know why a reminder line did not show |
| Not for | You do not want automatic reminder lines: skip this plugin, the others still run their skills |
| Runs by itself when | Every event: session start, prompt, after a tool, a failed Bash command. The 4 skills run only when typed |
| Writes to | State files in `<claude home>/qkit/state/` (item keys, times, turn counters; never the prompt). Skills: nothing |
| Needs | Claude Code, Python 3.8 or later (standard library only), `bash` (Windows: Git Bash) |

| Skill | Try | You get |
|---|---|---|
| 📋 `help` | `/q-core:help` | `Q Kit (qkit): 11 plugin(s)`, then each plugin and skill, `[typed]` = typed only |
| 📡 `status` | `/q-core:status` | Router, plugins on, reminder switches, selftest result |
| 🩺 `doctor` | `/q-core:doctor` | Read-only check; each `WARN` with its fix command; last line `doctor: OK` |
| 🧰 `setup` | `/q-core:setup` | Install plan step by step with the commands; writes nothing |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| "translate this mail into Japanese" (no command) | The router matches the translation group | One reminder line naming `/q-write:translate` |
| `/q-core:status` | Runs `qcore.py status` | `router: q-core enabled; selftest OK 20 ms (register ok, line ok, once ok, turn ok)` |
| `/q-core:doctor` | Checks the install, router included | `OK   router    auto.py selftest passed in 16 ms (…)`, then `doctor: OK` |
| "turn off the review reminder" | Runs `auto.py off review` | Item `review` off in the user scope; other items unchanged |
| `/q-core:setup` | Plans the install | `1. [todo] check Python and the installs` … `setup: plan only, nothing written` |

## 🔬 How it works inside

![The q-core router: a Claude Code event, one router process reads state and rules, prints one reminder line on a match, stays silent otherwise or on error](../../docs/img/h11-router.en.svg)

```mermaid
---
title: "A session with q-core"
---
sequenceDiagram
    participant cc as Claude Code
    participant pk as Plugins (q-write, q-kb…)
    participant rt as q-core router
    participant st as State file
    cc->>pk: SessionStart
    pk->>st: --register: record the plugin, print nothing
    cc->>rt: SessionStart, prompt, after a tool
    rt->>rt: take the event lock (O_EXCL)
    rt->>st: read plugins on, items already said
    rt-->>cc: at most 1 line /q-plugin:skill
    Note over rt: error, over 2 seconds, sub-agent: silent, exit 0
```

**Technology:** Python 3.8 standard library; reminder rules are JSON data (`lib/aiskills/auto.rules.json`); hooks go through `hooks/run-hook.sh` (bash). Go router (`go/bin/q.exe`, 3.0.1): **Go runs first (experimental; red proof 24/24), Python is the fallback**. `q.exe` is not in the repository source; the `q-core` zip of the release ships it (Go 1.27.5, SHA-256 `4b9d22b81f2a…` in `SHA256SUMS.txt` and `lib/aiskills/gorouter.py`). On Windows `hooks/run-hook.sh` checks the SHA-256 and `q.exe --selftest` at the first hook (writes `go/bin/q.exe.ok`), then lets `q.exe` answer; a missing `q.exe`, an unknown SHA-256, a failing selftest or a failing run lets Python answer and blocks nothing. With Go installed, rebuild it with `go/build.ps1`. On the test machine (under heavy load) Go was 1.3–2.1 s faster per event than Python called directly; use the figure only for comparison.

**Key techniques** (each with its source file):

1. 🔀 **One process instead of six.** In 2.x every plugin ran its own hook on every event. From 3.0.0 the plugins only `--register` at session start; the router runs once per event. Measured on a test machine (14/12/2026, 20 runs, median): 6 parallel processes about 1,000–1,400 ms, one process about 215–330 ms (`hooks/hooks.json`, `lib/aiskills/auto.py`).
2. 🔒 **Event lock.** The router creates a lock file per session and event with `O_CREAT | O_EXCL`: with q-core on in two scopes, or a 2.x plugin installed next to it, the second process exits silently and there is still one line (`auto.py`).
3. 🎯 **Nine items, smallest number wins.** `kb-first` 1, `debug` 2, `writing-prompt` 3, `figure` 4, `review` 5, `writing-file` 6, `code-check` 7, `kb-fresh` 8, `context` 9. When several match, the smallest number wins; an item runs only when its plugin has registered; an item already said in this turn is not repeated (`auto.py` `ITEMS`).
4. 🧭 **Ten-step design chain.** A prompt with a design word opens the chain: each turn names the next step not done yet (`[thiết kế k/10]`); a step is done when its skill is called or its file is written; the chain closes after `/clear` or when design work stops (`auto_chain.py`, `auto.chain.json`).
5. 🎚️ **"Off wins" switches.** Two `qkit.auto.json` files (user, project); one scope saying `false` turns an item off; a missing or broken file counts as on. A chat request to see or change the switches always gets its line (`auto.py on|off`).
6. 🛡️ **Never spoils a turn.** No tool is blocked, no network or model call, the prompt is never printed or stored. Error, over 2 seconds, sub-agent, plugin missing: exit 0, silent. State is keyed by a hash of the project path and keeps the last 50 sessions.
7. 🧪 **In-process selftest.** `auto.py selftest` runs one router round in a temporary folder (register, one line, repeat stays silent, turn counter) and prints the ms; `status` and `doctor` call it. Run on 14/12/2026: `selftest: OK 32.3 ms`.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| 🪝 Hook | `hooks/hooks.json` | Router: 4 events, one `auto.py hook --plugin q-core` command each | [hooks.json](hooks/hooks.json) |
| ⌨️ Typed only | skills `help`, `status`, `doctor`, `setup` | Plugin list; status; diagnosis; install plan | [skills/](skills/) |
| 📜 Script | `scripts/qcore.py` | `help`, `status`, `setup`; read-only | [qcore.py](scripts/qcore.py) |
| 📜 Script | `lib/aiskills/` | Router (`auto.py`, `auto_chain.py`), rules, `doctor.py`, shared installer | [auto.py](lib/aiskills/auto.py) |
| 📜 Script | `go/` | Go router (`q.exe`, experimental; built with `build.ps1`, checked with `--selftest`) | [BUILD.md](go/BUILD.md) |
| 📜 Script | `lib/aiskills/gorouter.py` | Checks `q.exe` before Go answers (SHA-256 + selftest); the Go line of `doctor` | — |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-core@qkit`, then the plugins you need
3. Open a new session (hooks load only at session start) and type `/q-core:doctor`.

### ✅ Check that it works

From the repository root, on 14/12/2026:

- `python -I -B plugins/q-core/tests/test_q_core.py` → `Ran 19 tests` · `OK` (help, status, setup, the router line of doctor; with red-proof cases).
- `python -I -B plugins/q-core/tests/test_go_first.py` (3.0.1, 2026-12-15, with `QKIT_TEST_QEXE`) → `Ran 10 tests` · `OK`: Go answers with no Python, missing `q.exe`, broken `q.exe`, failing run, `QKIT_ROUTER=python`, `q.exe.off`.
- `python -I -B plugins/q-core/lib/aiskills/auto.py selftest` → `selftest: OK 32.3 ms (register ok, line ok, once ok, turn ok)`.
- `python -I -B -m unittest discover -s tools/tests -p test_auto.py`: router, `--register`, event lock, translate / mail / glossary groups, with red proof.
- [ ] Your own check: open a new session, type `/q-core:status`; you see `router: q-core enabled`.

### Uninstall

`/plugin uninstall q-core@qkit`. The other plugins still run their skills, only the reminder lines go; `doctor` reports WARN "q-core is not enabled".

## ⚙️ Configuration

| Where | What |
|---|---|
| `~/.claude/qkit.auto.json`, `<project>/.claude/qkit.auto.json` | Turn each item on or off; off in one scope means off. Commands: `auto.py off <item>`, `auto.py on all`, add `--scope project` for the project scope |
| `AI_SKILLS_STATE_DIR` | Moves the state folder |
| `QKIT_ROUTER=python`, or a file `go/bin/q.exe.off` | Turns the Go router off; Python only |

From 3.1.0 the state names are `qkit.auto.json` and `qkit/state/` (and `.qkit.json`, the `[qkit]` line). The old names (`ai-skills.auto.json`, `ai-skills/state/`) are still read while the new file does not exist; the install script renames the files in the project, files in the user folder are not renamed.

## 📏 Context cost

| Layer | Measure | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 0 characters (all 4 skills are typed only) | `python -I -B tools/budget_check.py --plugin plugins/q-core` |
| When typed (`SKILL.md` body) | `help` 1,295 · `status` 1,438 · `setup` 1,760 · `doctor` 1,957 bytes | as above |
| Hook | at most one line (≤ 200 characters) per turn | `auto.py status` |

## 🔒 Safety

- No network, no model call, no stored prompt; the state file keeps only item keys, times and turn counters.
- The hook never blocks a tool; an error, more than 2 seconds or a missing Python means silence.
- `setup` only prints a plan; you type the `/plugin …` commands.

## ⚠️ Known limits

- Without q-core the other plugins have no reminder lines (on purpose in 3.0.0).
- The Go router is experimental (red proof 24/24); Windows only. A `q.exe` replaced by a file with an older modified time than `q.exe.ok` is not checked again: delete `go/bin/q.exe.ok` (`doctor` warns on an unknown SHA-256).
- At session start, a plugin that registers later than 0.2 seconds may be missing from the first status line; from the first prompt on the router sees all of them.
- `help` sees only plugins next to q-core (same marketplace). Timings come from one test machine; a re-measurement on a busy machine was noisy and is not used.

## More details

History: [CHANGELOG.md](CHANGELOG.md). Licence Apache-2.0 (`LICENSE` at the repository root).
