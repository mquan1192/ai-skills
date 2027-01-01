# Changelog — q-core

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Fixed
- A time limit for a program that `q` starts holds for everything that program starts, too: the whole process group is ended, and `q` no longer waits for a program left behind with an open pipe.

## [4.3.0] - 2027-01-01

### Added
- Reminder item 13, `kb-code`: after Claude opens or writes a code file that a KB decision, a risk or many files depend on, one line names `q kb brief`. Once per file, at most three files per context; `q auto off kb-code` switches it off.
- `q setup` upgrades a project that it installed with 4.2.0.
- `q setup plugin core`: a block of at most 400 characters in the project's `CLAUDE.md`. It tells Claude to open the Q Kit skill that fits the task, also after a process skill of another set, and to do small, clear work at once. It names `change`, `debug`, `web` and `deck`, only of plugins that are on, in Vietnamese, English or Japanese. A dry run without `--apply`; `--uninstall` takes it out; your own text stays. `q setup apply` writes it too (`--no-claude-md` leaves it out), and `q core setup` lists the step until the block is there.
- `learn`, a typed skill: finds what you had to say more than once (this session, or the old ones with `history`), shows each line with its evidence and its place, and writes only the lines you agree to. Habits go to `rules/about-me.md` of your Claude folder, so every project on the machine has them; what belongs to an employer goes to `rules/this-machine.md`, and what concerns one client stays in that client's project. `export` and `merge` carry the first file to a machine without a shared account or network; `show` and `forget` list and delete. Guide: `docs/guide/learn.en.md`.
- `skill-hint` brings three more skills: `/q-code:script` when a shell or batch file is named in the prompt or edited, `/q-video:subtitle` with a `.srt` or `.vtt` file, `/q-motion:gsap` with a file that uses GSAP or by the word.

### Changed
- The reminder for writing requests stays silent when you ask for tests of a file such as `humanize.py`.
- `q-lang` and `q-stack` are no longer off by default: a new install turns them on. One that is installed and off stays off (older versions installed it off): `claude plugin enable q-lang@qkit`, or `--enable q-lang,q-stack` with `q setup`.
- `q core doctor`: the check for renamed skills also covers a skill that became a part of another one (`q-review:independent` → `q-review:code light`, `q-research:docs` → `q-research:web docs`, `q-research:brief` → `q-research:compare brief`).
- Reminder item `writing-prompt`: the usual ways to ask for an oral report, the opening or closing of a talk, or the questions an audience will ask name `/q-write:present`; those for a short passage name `/q-write:edit`. Other wordings get no line; Claude still sees the descriptions of both skills.
- `writing-prompt`: a request for one paragraph ("tóm tắt trong một đoạn", "in one paragraph", 「一段落で」) names `/q-write:edit` or `/q-write:digest`, and the line for any short passage adds that three or more items of one kind go one per bullet. It leaves that out when the user wants running text.
- Bundle version 4.3.0.

### Fixed
- `writing-prompt`: a Japanese request that ends in "チャットで回答して" no longer gets the line for mails, a summary paragraph from data no longer the one for `digest`, and "what I say on each slide" no longer the one for `report`.
- Git Bash on Windows: sessions that start together no longer say "cannot write to …/bin" when one of them is refused a file for a moment; the step is tried again for two seconds, as the PowerShell script already does.
- The router was silent for every message that Claude Code hands on from another chat. It now reads the words of yours that the message quotes, and nothing else of it; it stays silent when such a message is itself quoted in another one.
- `q core help` showed only "Beta" for six skills and cut others in the middle of a thought. It leaves the word out and keeps whole sentences.
- A call such as `db.sql(query)` in a prompt no longer counts as a file name; `schema.sql(users table)` still does.
- An address such as `bun.sh` in a prompt is not taken for a shell script: without a folder in front, a `.sh` name counts when the project has the file or you ask to write or change it. "Add a link to bun.sh", "add bun.sh to the list" and 「bun.sh の更新情報」 are about the address.
- When several messages wake a session of a project, the router reads yours only. The attributes of the message are read one by one, so a message of an agent that quotes such a tag no longer counts as yours.
- The Q Kit block keeps the form of `CLAUDE.md`: Windows line endings and a byte order mark stay, also after `--uninstall`. When `CLAUDE.md` is a folder, `q setup plan` warns and installs the rest.
- `q setup apply` ended with exit code 3 and undid itself when a file in `.claude/` was another name of `CLAUDE.md` (symbolic link). `CLAUDE.md`, `AGENTS.md` and `.claude/CLAUDE.md` can now be one file; a change of any other file during the run still stops it.
- `q setup rollback` and `--rollback` of each package lost what you had written in `CLAUDE.md` after the install; it stayed only in the backup. They now undo only the block of the package. If you changed the text inside the block, a copy is kept, and the output and `rollback.log` of `q setup` name it.
- The text of a skill that the router brings names the folder of the skill instead of `${CLAUDE_SKILL_DIR}`, and says where `assets/` is too.

### Not checked
- Windows only on GitHub's machines; macOS: nothing.
- `learn`: tried with Claude Code 2.1.358 on Linux with synthetic sessions only; not with real sessions of a user, not on Windows.

## [4.2.0] - 2026-12-28

### Added
- `q setup plan` and `q setup apply` take `--manager-folder <folder>` and hand it to the installer of `q-kb` (team mode: the project folder that gets the skill `kb-update`).
- `q setup` upgrades a project that it installed with 4.1.0.

### Changed
- `q doctor` counts a submitted task from the time it was handed in when it lists tasks waiting over 7 days.
- `q doctor`: when `q` is not on the PATH of a plain shell, the row `qkb-cmd` is an INFO line, no longer a warning.
- The log of `q setup plan` holds every line of the dry run of each package. Before, it kept the last 15.
- Bundle version 4.2.0.

### Fixed
- `q setup` with `--way plugin`: the skill folders of a package whose plugin is not on stay in the project, and a warning names the package and `--enable`. Before, they went to the backup and the project had no copy of the skill. The recorded hooks of that package are still removed.
- `q setup plan` also looks in `scripts/` and `tools/` for lines that still call an old Python script, and the log names the folders it has read.
- `q setup` no longer lists the marks of the start program (`bin/.q-boot.checked`, `bin/.q-boot.failed`) as files you added to the previous version.
- `q doctor`, row D3: a file in `.claude/hooks/` that has the name of a version 1 hook but other content is the project's own hook: an INFO line, no longer a warning with the advice to run the installer.
- The line for unsupported machines no longer names version 4.0.
- The router no longer spends about 11 ms on the file names in a shell command with a long run without spaces (now about 0.3 ms for 1,000 characters). It now also sees a file named after such a run.

### Not checked
- Windows only on GitHub's machines; macOS: nothing.

## [4.1.0] - 2026-12-24

### Added
- Reminder item 12 (`skill-hint`) puts the whole text of a skill in front of Claude with the first file of its kind, read or edited. Before, it named the skill and you had to type it. It works for the skills of `q-lang` and `q-stack` and for `go` and `cpp` of `q-code`, when their plugin is on. `q-review:challenge` comes by the words of the request.
- Limits: one skill at each event, five in one context, each once. The count starts again after a clear or a compaction. A sub-agent has its own count. A skill you typed yourself is not brought again.
- Order when several fit: words of the request, then the files in the order they are named; a framework comes before its language. A Blade page brings the rules for HTML, not those for PHP.
- A slide file or paper page of `/q-design:deck` or `/q-design:print` does not bring `q-lang:html`: those are rules for web pages.
- Turn it off: `q auto off skill-hint`, or `"skill-hint": false` under `items` in `qkit.auto.json`. Details: `docs/guide/auto.en.md` at the repository root.
- Measured on 14 coding tasks, one run with it and one without: 58 of 58 criteria met with it, 51 of 58 without. The criteria come from the rules of the same skills. All numbers: `docs/guide/internals.en.md` at the repository root.

### Changed
- **`kb-first` (1) and `review` (5) are off by default**: when measured, fewer than 90 % of their lines named the right skill. `q auto on kb-first`, `q auto on review`. A `qkit.auto.json` that already says `true` keeps them on; a missing key or a broken file means the default. `q auto on all` turns them on too.
- The line at session start about switched-off items appears only for items that you turned off.
- Item 6 (`writing-file`) says nothing after an `.html` file, unless the project lists `.html` in `file_reminder.extensions` of its style settings.
- Item 11 (`lang-rules`) names the rule pack for Rust only; Go, C++ and the other languages come with item 12.
- Items 3 to 5 (writing, translation, design) stay silent on requests about code unless you ask for the text or the screen outright. The chain for design documents opens only when you ask to write one.
- Item 7 (`code-check`) also counts `.mjs`, `.cjs`, `.mts`, `.cts` and `.vue` files.
- The log of sub-agents records the skills that each one opened.
- Bundle version 4.1.0.

### Fixed
- Windows, Git Bash: several sessions that started at once during an update could put the previous `q` back. The fault was in 4.0.0.
- A damaged `q` is found (at every run by hand, once a day at session start) and downloaded again. `QKIT_BOOT=off` stops this check too.
- A plugin folder that cannot be written, or that does not let programs run (`noexec`), gives one line an hour.
- Windows without `curl.exe`: a stalled download ends after 10 seconds without data at session start, after 60 seconds by hand.
- `q setup` upgrades a project that it installed with 4.0.0.
- `q setup`: `.claude/qkit/` goes into `.gitignore` for an install on your own machine; the plan says when `settings.json` holds a path of this machine; logs and backups can be read by you only (Linux); `q setup all` refuses a zip that unpacks to more than 200 MB.
- A React Native or Expo project no longer counts as a web interface.
- Requests for "e-mails" or a "Slack message", and requests that go on with "regarding", "reminding" or "letting", are recognised.

### Not checked
- A user's Windows machine, a company proxy, a virus scanner; hook time on Windows.
- Whether five skills in one context give better code than three: no gain was measured.

## [4.0.0] - 2026-12-22

### Added
- The program `q` (Rust) replaces the Python scripts and the Go router of the whole kit. `boot/q-boot` downloads it at session start from the GitHub release and installs it only when its SHA-256 matches. Later sessions download nothing. `--from <URL|folder>` or `QKIT_BIN_SOURCE` takes it from another place; `QKIT_BOOT=off` stops the download.
- Commands: `q core help|status|setup`, `q doctor`, `q auto status|on|off`, `q setup`.
- Reminder items `plugin-hint` (10), `lang-rules` (11) and `skill-hint` (12): a plugin that is off and would fit the project, the rule pack of its language, the typed skill for the edited file.
- `.qkit.json`: `plugin_hint.enabled: false` stops item 10; `auto_enable: true` lets the router turn the plugin on.
- `setup`: the commands are `claude plugin install … --scope project`, run one by one after your yes; a cloud branch; how to remove the kit and what data stays.
- `doctor`: rows for the program (`program`, `path`), Git Bash (`bash`), old names and settings (`team-old`, `schema`, `env`, `models`, `tasks`, `mkt-path`, `qkb-cmd`).

### Changed
- **[BREAKING]** Windows x64 and Linux x64 only; macOS and Linux arm64 stay on 3.1.0. Python is not needed any more. Windows needs Git for Windows for the commands of the skills.
- **[BREAKING]** The first session needs `github.com` and `release-assets.githubusercontent.com`. Offline steps: `docs/guide/install.en.md` at the repository root.
- Only this plugin registers hooks: session start is one command for the whole set instead of eight. The guard `flow-clearguard` of `q-flow` and the KB status line moved here.
- `PostToolUse` runs only for the tools the router handles; `PostToolUseFailure` also runs for `PowerShell`.
- Router: reads the enabled plugins from the settings files (user, project, local; the nearest scope decides) and the folder install records; stays silent on turns you did not type.
- Reminders 6 (`writing-file`) and 7 (`code-check`) come once per write or edit, with no repeat in the next turn.
- The router reads `.writing-style/style.config.json` of the project; a missing or broken file keeps the defaults. Key table: `docs/guide/auto.en.md` at the repository root.
- `help`: a question about a task gets at most five fitting skills; the full list comes on request.
- The four skills run their read-only commands without a permission prompt, and say what to check by hand when `q` is missing.
- Bundle version 4.0.0.

### Removed
- **[BREAKING]** The Go router `q.exe` of 3.x with its source and its switches (`QKIT_ROUTER`, `go/bin/q.exe.off`).
- `lib/aiskills/`, `scripts/qcore.py`, the hook starter `run-hook.sh` and the doctor group `python`.

### Not checked
- A real download from the Release page, and Claude Code on a user's Windows machine.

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
