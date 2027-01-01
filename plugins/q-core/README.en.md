[Tiếng Việt](README.md) · English

# ⚙️ q-core: the base plugin of Q Kit, one router that names the right command for every plugin

Version 4.3.0 · Apache License 2.0 · The base plugin of the Q Kit set. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Brings the program `q` that the skills of the other plugins call. Takes every Claude Code hook event in **one** process, then tells Claude the right `/q-plugin:skill` command (at most one line per turn) for the Q Kit plugins that are on, and hands it the text of the skill made for the files at hand. Adds 5 typed commands, see the table below |
| Good for | You use a Q Kit plugin that has `q` commands (checks, measurements, file building); you want automatic reminder lines; you want to know why a reminder line did not show |
| Not for | You use no other Q Kit plugin. Every other plugin declares that it needs `q-core`: Claude Code installs it with the first one, and it cannot be left out |
| Runs by itself when | Every event: session start, prompt, after a tool, a failed shell command, a finished sub-agent. The 5 skills run only when typed |
| Writes to | `bin/` in the plugin's own folder (the program `q`). State files in `<claude home>/qkit/state/` (item keys, times, turn counters; never the prompt). In a project only when you run `q setup`: the block in `CLAUDE.md` and `.qkit/`. Skills: only `learn`, after you agree to each line |
| Needs | Claude Code on Windows x64 or Linux x64; no Python. **Windows needs Git for Windows**. macOS and Linux arm64: stay on Q Kit 3.1.0 |

| Skill | Try | You get |
|---|---|---|
| 📋 `help` | `/q-core:help I want to translate a file` | At most 5 skills that fit, one line each; without a task, the whole list by plugin |
| 📡 `status` | `/q-core:status` | Router, plugins on, reminder switches, selftest result |
| 🩺 `doctor` | `/q-core:doctor` | Read-only check; each `WARN` with its fix command; last line `doctor: OK` |
| 🧰 `setup` | `/q-core:setup` | Install and removal plan step by step with the commands; Claude runs a step only after you agree |
| `learn` | `/q-core:learn history` | What you had to say more than once in old sessions, and where it belongs; only the lines you pick are written |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| "translate this mail into Japanese" (no command) | The router matches the translation group | Claude receives one reminder line naming `/q-write:translate` |
| `/q-core:status` | Runs `q core status` | `router: q-core enabled; selftest OK 3 ms (register ok, line ok, once ok, turn ok)` |
| "turn off the figure reminder" | Runs `q auto off figure` | Item `figure` off in the user scope; other items unchanged |
| `/q-core:learn export`, on the other machine `/q-core:learn merge <file>` | Carries your habits to another machine as a file, without a network | The whole text before it is written; contradictions are asked |

## 🔬 How it works inside

![The q-core router: a Claude Code event, one router process reads state and rules, prints one reminder line or the whole skill on a match, stays silent otherwise or on error](../../docs/img/h11-router.en.svg)

```mermaid
---
title: "A session with q-core"
---
sequenceDiagram
    participant cc as Claude Code
    participant bo as boot/q-boot
    participant rt as q hook (router)
    participant st as State file
    cc->>bo: SessionStart
    bo->>bo: q missing: download, check SHA-256
    bo->>rt: run the router
    cc->>rt: prompt, after a tool
    rt->>rt: take the event lock
    rt->>st: read plugins on, items already said
    rt-->>cc: at most 1 line /q-plugin:skill, a skill for a new kind of file
    Note over rt: error, over 2 seconds: silent, exit 0
```

**Technology:** one Rust program named `q`; no Python and no outside library. The repository holds only `boot/` (the download script and the SHA-256 table), not the program file.

**Key techniques:**

1. 📥 **Download once, check, then run.** At session start `boot/q-boot.sh` (Windows without Git Bash: `boot/q-boot.ps1`) downloads the file for this machine from the GitHub release, compares its SHA-256 with the table in the plugin, and only then puts it into `bin/`. A wrong hash drops the file. Later sessions download nothing. A failed download: one line, a new try after an hour.
2. 🔀 **One process per event.** The router reads which plugins are on from `enabledPlugins` (user, project, local; the nearest scope wins) and decides one line for the whole set. Measured on 22/12/2026 on Linux, 20 runs, median: about 14 ms per reminder ([measurements](../../docs/guide/internals.en.md)).
3. 🔒 **Event lock.** The router creates a lock file per session and event: q-core on in two scopes still prints one line.
4. 🎯 **13 items, smallest number wins.** [The items](../../docs/guide/auto.en.md#auto); an item runs only when its plugin is on. `kb-first` and `review` are off until you switch them on.
5. 🧭 **Ten-step design chain.** A request to write a design document opens the chain: each turn names the next step not done yet; a step is done when its skill is called or its file is written; the chain closes after `/clear` or when design work stops.
6. 🙋 **Only for what you type yourself.** Reports of background tasks, automatic messages and sub-agents get no reminder line. Of a message handed on from another chat, only the words it quotes from you count.
7. 📚 **The right skill arrives with the file.** `skill-hint` hands Claude the whole text of a skill of `q-lang`, `q-stack`, `/q-code:go`, `/q-code:cpp`, `/q-code:script`, `/q-video:subtitle` or `/q-motion:gsap` when a file of its kind is at hand: one per event, at most five per context, in sub-agents too ([details](../../docs/guide/auto.en.md)).
8. 🎚️ **"Off wins" switches.** Two `qkit.auto.json` files (user, project); one scope saying `false` turns an item off; with a missing or broken file every item keeps its default.
9. 🛡️ **Never spoils a turn.** The router blocks no tool, calls no network or model and stores no prompt. State is keyed by a hash of the project path and keeps the last 50 sessions. Only with q-flow on, the guard against clearing an unfinished session (`flow-clearguard`) can refuse such a call.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| 🪝 Hook | `hooks/hooks.json` | One `q hook …` command per event; session start runs `boot/q-boot` first | [hooks.json](hooks/hooks.json) |
| ⌨️ Typed only | skills `help`, `status`, `doctor`, `setup`, `learn` | Find a skill; status; diagnosis; install and removal plan; remember habits | [skills/](skills/) |
| 📜 Command | `q core help`, `q core status`, `q core setup`, `q doctor` | Read-only, print to the screen; `--json` for programs | `q core --help` |
| 📜 Command | `q auto status`, `q auto on`, `q auto off` | Show and change the reminder switches | section Configuration below |
| 📜 Command | `q setup env`, `q setup plugin design`, `flow`, `kb` | Show the machine and the program; folder install (dry run first) | `q setup --help` |
| 📜 Command | `q setup plugin core` | The block in `CLAUDE.md`, for `q-code` and `q-design`; `--uninstall` takes it out | section Install below |
| 📜 Command | `q setup plan`, `apply`, `rollback` | Install, upgrade, roll back the whole set in one project | [install.en.md](../../docs/guide/install.en.md) |
| 📥 Download | `boot/` | Downloads and checks the program `q` | section Install below |

## 📦 Install, check, uninstall

1. `claude plugin marketplace add mquan1192/ai-skills` (or the folder where the bundle zip was unpacked)
2. `claude plugin install <plugin>@qkit` for each plugin you need; `q-core` is installed with the first one. Add `--scope project` to share them with the team
3. Open a new session: the first one downloads the program `q`. Type `/q-core:doctor`.
4. In each project: `q setup plugin core --target <project>` (dry run; add `--apply`) writes one paragraph into `CLAUDE.md`: open the Q Kit skill that fits, also after a process skill of another set. Your own text stays.

A machine that cannot reach GitHub, cloud sessions: [install.en.md](../../docs/guide/install.en.md).

### ✅ Check that it works

On 22/12/2026, on Linux x64, with the program `q` built from source:

- `q core status` → `router: q-core enabled; selftest OK 3 ms (register ok, line ok, once ok, turn ok)`.
- `q doctor` → `doctor: OK`, the rows `program` (SHA-256) and `router` included.
- Session start and the prompt "dịch mail này sang tiếng Nhật" sent to `q hook --plugin q-core` → one line naming `/q-write:translate`.
- On GitHub's Windows and Linux machines: the start program, a new install, the upgrade from 3.1.0 and the way back, with the built program.
- Claude Code 2.1.355, marketplace from a folder: installing `q-write` also installs `q-core`; after removing only `q-core`, `q-write` shows `failed to load`.
- [ ] Not tried yet: a real download from the Release page, and Claude Code on a user's Windows machine.
- [ ] Your own check: open a new session, type `/q-core:status`; you see `router: q-core enabled`.

### Uninstall

Remove the other plugins first, then `claude plugin uninstall q-core@qkit` (with the `--scope` used at install). Claude Code does not load a Q Kit plugin that is left without `q-core`. What stays in `<claude home>`: `qkit/state/`, `qkit.auto.json` and the two files of `learn` in `rules/` (still loaded every session); you can delete them by hand.

## ⚙️ Configuration

| Where | What |
|---|---|
| `~/.claude/qkit.auto.json`, `<project>/.claude/qkit.auto.json` | Turn each item on or off; off in one scope means off. Commands: `q auto off <item>`, `q auto on kb-first` (`all` means every item, the two sleeping ones too), add `--scope project` for the project scope |
| `<project>/.qkit.json` | `"plugin_hint": {"enabled": false}`: no more hints to turn on a plugin (item 10). `"auto_enable": true`: the router turns on the plugin that fits the project, in `.claude/settings.local.json` |
| `AI_SKILLS_STATE_DIR` | Moves the state folder |
| `QKIT_BIN_SOURCE` | Another place to download `q` from: an address or a folder; the SHA-256 is still checked |
| `QKIT_BOOT=off` | Downloads nothing at session start |

## 📏 Context cost

| Layer | Measure | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 0 characters; the `CLAUDE.md` block: 339 | `q lab skill-lint plugins/q-core` |
| When typed (`SKILL.md`) | 1.8 to 7.2 KB per skill | `wc -c plugins/q-core/skills/*/SKILL.md` |
| Hook | at most one line (≤ 200 characters) per turn; `skill-hint` at most five skill texts per context (the session, each sub-agent), about 1,500 to 2,000 tokens each | `q auto status` |

## 🔒 Safety

- Only `boot/` and the command `q setup fetch` (when you type it) use the network, and only to download the program `q` from the release; a file with a wrong SHA-256 is never run. The router calls no network and no model and stores no prompt.
- The router never blocks a tool (except `flow-clearguard`); an error, more than 2 seconds or a missing `q`: exit 0, silent.
- `setup` prints a plan; every install or removal command runs only after you agree to that step.
- `learn` writes habits to `<claude home>/rules/`, outside your projects, and project conventions to `CLAUDE.md`. The skill forbids passwords, keys and private matters, but no program checks that: read the table before you agree. See, change, delete: [learn.en.md](../../docs/guide/learn.en.md).

## ⚠️ Known limits

- While the program `q` is not downloaded there are no reminder lines; the skills still run. A folder install has its own copy of `q` in the project.
- Q Kit runs only on Windows x64 and Linux x64. Other machines stay on 3.1.0: [UPGRADING.en.md](../../UPGRADING.en.md).
- To the router, a scheduled task or a forwarded message in plain text looks like your own typing.
- `help` sees only plugins next to q-core (same marketplace). Timings come from one test machine.

## More details

History: [CHANGELOG.md](CHANGELOG.md). Licence Apache-2.0 (`LICENSE` at the repository root).
