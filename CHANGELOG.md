# Changelog — Q Kit

Q Kit is the name of the set from 3.0.0; up to 2.4.0 it was called ai-skills. One section per release of the whole set, newest first; dates in ISO form (YYYY-MM-DD). The details of each plugin are in its own CHANGELOG: [`q-kb`](plugins/q-kb/CHANGELOG.md) · [`q-flow`](plugins/q-flow/CHANGELOG.md) · [`q-write`](plugins/q-write/CHANGELOG.md) · [`q-design`](plugins/q-design/CHANGELOG.md) · [`q-review`](plugins/q-review/CHANGELOG.md) · [`q-code`](plugins/q-code/CHANGELOG.md) · [`q-core`](plugins/q-core/CHANGELOG.md) · [`q-lab`](plugins/q-lab/CHANGELOG.md) · [`q-motion`](plugins/q-motion/CHANGELOG.md) · [`q-video`](plugins/q-video/CHANGELOG.md) · [`q-research`](plugins/q-research/CHANGELOG.md). Every plugin carries the bundle version (`.claude-plugin/marketplace.json`); `tools/version_check.py` checks that this file starts with it too. Sections up to 2.4.0 keep the names of their time.

## [4.0.0] - 2026-12-18

One Python installer for Windows and Linux; the `q-flow` skills `team` and `lead` replaced by one skill `tasks` (mode `multi`, configuration schema 3); fewer hook processes; rule packs for Rust, Go and C++; two new beta plugins `q-lang`, `q-stack`; optional API Managed Agents runner and CI template. Breaking changes first.

### Breaking

| Where | What changed · who is affected · what to do |
|---|---|
| `q-flow` `[BREAKING]` | **Skills `team` and `lead` removed**; one manual skill `/q-flow:tasks` replaces them (folder install: `flow-tasks`), with no redirect skill. Mode `team` is now `multi`: sessions take tasks from `.workflow/tasks/<ID>/` instead of playing roles. Affects anyone who used the team mode. The `card` flow is unchanged |
| `q-flow` `[BREAKING]` | **Configuration schema 3**: `team.*` keys move up or are dropped, `models.*` is replaced by `tiers.*`, `team.stale.accepted_hours` becomes `tasks.lease_minutes`. The installer converts the file (`setup/install.py --migrate-only`) and logs every dropped key; the old file stays in the backup. `flow.py` still reads schema 2 and prints a `NOTE`. Key table: [UPGRADING.md](UPGRADING.md), section "Lên 4.0.0" |
| Install `[BREAKING]` | **`upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1`, `i3-lib.ps1` removed**; `tools/install/qkit_setup.py` (Python 3.8+, standard library) does their work on Windows and Linux. Scripts or documents that call the old files must change. `install-cli.ps1` stays for installs made with `claude plugin`, followed by `qkit_setup.py config` |
| `q-core` `[BREAKING]` | **The Go router `q.exe` of 3.1.0 is no longer accepted** (its SHA-256 left the allow list): it is marked `.bad` and Python answers instead. The 4.0.0 `q.exe` comes with the package |

### Added

| Where | Main points |
|---|---|
| Install | `tools/install/qkit_setup.py` `plan` / `apply` / `rollback` / `backups` / `config`: installs or upgrades from ai-skills 2.1.0–2.4.0 and Q Kit 3.0.1, 3.1.0 with one command; dry run first, backup in `<project>/.qkit-backup/<stamp>/` (added to `.gitignore` when the project has `.git`), `apply --expect <digest>` refuses when the disk changed after `plan`, rollback byte for byte. Exit codes 0 / 1 / 2 / 3 / 5. Version 1, 2.0.x and 3.0.0 are still refused |
| Install | `--env local\|cloud` writes `environment.kind`; without it the installer asks once and writes `local`. `--env cloud` installs by folder copy with paths relative to the project. `--way plugin\|folder` settles a project that has both a folder install and the `q-core` plugin (each reminder came twice). `--enable` also adds a plugin that had no key in a 2.x project (K-2). A child project that shares the parent's plugin folder is recognised (K-3) |
| `q-flow` | Task protocol: `flow.py task new`, `list`, `claim`, `renew`, `note`, `done`, `release`, `stop`, `cancel`, `takeover`, `status`, `decide`, `tier`. One writer per file (`TASK.json`, `CLAIM.json`, `RESULT.json`, `STOP.json`), atomic claim, write sets that overlap are refused, lease with claim token, stop and cancel orders read at the next `renew` / `note` / `done` |
| `q-flow` | Tier picker (`fable`, `opus`, `sonnet`, `haiku`) from five task fields, model table `config/models.json` with `checked_at`; model log `.workflow/log/models.jsonl`. Autonomy levels `standard` (default) and `cautious`, command `flow.py autonomy level\|write\|command\|merge\|env`; decision table `flow.py task decide <ID> [CHOICE-n accept\|reject]` |
| `q-flow` | Optional, paid: `scripts/agents/ma_run.py` `plan` / `estimate` / `run` sends one task to one Claude Managed Agents session (beta API). `run` refuses without `api.enabled`, the key variable, an approved amount at least the estimate, and within `api.max_sessions` / `api.max_session_hours`; the session gets a spending limit equal to the approved amount; every output is masked. No real run yet. Guide: [docs/guide/api-managed-agents.md](docs/guide/api-managed-agents.md) |
| `q-flow` | CI template `templates/ci/qkit-check.yml.example` (copying it into `.github/workflows/` is the repository owner's step), `flow.py ci-check` (secret scan + `gate.tests`, writes nothing), `flow.py repo-check` (read-only `gh api` GET: auto-merge, branch deletion, rulesets, required checks). Guide: [docs/guide/ci.md](docs/guide/ci.md) |
| `q-core` | Doctor: 9 new groups `team-old`, `schema`, `env`, `models`, `tasks`, `runtime`, `bash`, `mkt-path`, `qkb-cmd` (WARN only). The router reads the project's `.writing-style/style.config.json` (K-9) |
| `q-code` | New typed skills `cpp` and `rattle` (beta); `rust` rewritten with topic files, and Claude may open it by itself; topic files for `go`, `cpp`, `perf`; rule packs `shared/rules/` for Rust (93 rules), Go (35) and C++ (39) with scan patterns and samples; `change` and `debug` name the pack for the file type. Details: [`q-code`](plugins/q-code/CHANGELOG.md) |
| `q-review` | `code`: third axis L, language rules for Rust, Go and C++; settings key `lang_rules`. Until the `q code` commands ship, the report says "axis L: not reviewed" |
| `q-lang`, `q-stack` | Two new optional plugins, **beta: not verified**, off by default, typed only: nine languages ([`q-lang`](plugins/q-lang/README.en.md)) and six families of frameworks and platforms ([`q-stack`](plugins/q-stack/README.en.md)) |
| Tools | `tools/sample-project/`: a sample project with fake data, schema 3 configuration, task `SAMPLE-1` and one real check for `ci-check`. `tools/strings_check.py`: every `.t("<key>")` a script asks for exists in the vi and en tables (K-10, repository side) |

### Changed

| Where | Main points |
|---|---|
| Hooks | Session start: 2 processes instead of 8 (the router reads the enabled plugins from `enabledPlugins` and the install records; the six `--register` commands are gone, a 3.x `--register` is still accepted; the 0.2 s wait is gone). `PostToolUse` runs only for `Skill`, `Read`, `Bash`, `PowerShell`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit`; `PostToolUseFailure` adds `PowerShell`. The folder installers of `q-kb` and `q-flow` no longer write `kb_route.py`, `flow_context.py` when `q-core` is enabled |
| `q-core` | Reminders 6 and 7 come once per write or edit, no repeat in the next turn (K-7). Go router built again with these changes: Go 1.27.5 windows/amd64, 3,617,280 bytes, SHA-256 `ff48678178bbe3f9d54aac997d93b97089d995d4aeb4738bf619c7bbd4ad9ad4`. Doctor line D6 names the folder install version and advises `qkit_setup.py plan --way plugin\|folder` (K-6) |
| `q-kb` | An install without `--manager` keeps `.qkb/local/kb-manager.json` (K-1; `--no-manager` drops it). Multi mode copies `kb-update` only into the KB manager's folder (`--manager-folder`, K-4) and only that session is told to run it (K-5). `qkb_command` is `python3` on Linux and with `--env cloud` |
| `q-design` | `print`, `deck`: rule P08 measures text that runs out of the page or of its clip box on the PDF itself; five scripts name a missing parameter on stdout and stderr. Limits: P08 sees where a text run starts, not its width; lines that Edge does not write into the PDF cannot be seen (D20 on the HTML stays). `SKILL.md` unchanged |
| `q-review` | `design`, `doc`: checklist part "Checked against the source"; `check_report.py` rules R11 / DC11 for a wording finding without the replacement sentence |
| Tools | `tools/check.py` writes the full log to a file and prints the verdict with the name of every failing case |
| Budget | `tools/budget.json`: at most 14 plugins and 70 skills (3.x: 12 and 50; owner decision). Always-loaded descriptions: at most 5,200 characters for the whole set (3.x: 5,000; owner approval), 1,800 per plugin as before |
| Whole set | 13 plugins, 65 skills (3.1.0: 11 and 49) |

### Fixed

| Where | Main points |
|---|---|
| `q-flow` | Installer: when the only change was a file the user had edited, the message said the new copy was in `.workflow/pending/` but nothing was written; now it is written. The installer also copies `prices.json` and `agents/agent.json` into `.workflow/` |

### Removed

| Where | Main points |
|---|---|
| `q-flow` | Skills `team`, `lead` and their trigger cases; configuration keys of the role protocol (session map, report batch, sprint, publish windows, per-role models) |
| Install | `upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1`, `i3-lib.ps1` |

### Not checked

Cloud session calling a Haiku sub-agent; plugin skills shown in a cloud session (so `--env cloud --way plugin` is refused); Go on Linux (Linux uses Python); runs on Linux; a real run of `install-cli.ps1` and of `ma_run.py run`; the ten GitHub claims G1–G10. Details: [UPGRADING.md](UPGRADING.md), section "Lên 4.0.0", "Chưa kiểm".

### Migration

From 2.1.0–2.4.0, 3.0.1, 3.1.0 or a new install: [UPGRADING.md](UPGRADING.md) (English: [UPGRADING.en.md](UPGRADING.en.md), section "To 4.0.0"). Run `qkit_setup.py plan` first; it writes nothing and logs what it will change.

## [3.1.0] - 2026-12-16

Straight upgrade from ai-skills 2.1.0–2.4.0 and from 3.0.1, also with one git link given to Claude; the end of the 2.x names; new zip and state names. Breaking changes first.

### Breaking

| Where | What changed · who is affected · what to do |
|---|---|
| Packaging `[BREAKING]` | **New zip names**: `qkit-v3.1.0.zip`, `qkit-v3.1.0-portable.zip`, plugin zips `q-<plugin>-v3.1.0.zip` (3.0.1: `ai-skills-v3.0.1.zip`). Affects scripts and documents that use the old name; change them |
| State `[BREAKING]` | **New state names**: `ai-skills.auto.json`, the state folder `ai-skills/state/`, the `ai-skills:` block markers in `CLAUDE.md` and the prefix `[ai-skills]` become `qkit`; full list in [UPGRADING.md](UPGRADING.md). The installer renames the files of the project and rollback renames them back; files in the user folder stay, and 3.1.0 reads an old name while the new file does not exist. Affects own tools that read the old names |
| Whole set `[BREAKING]` | **The 2.x names are gone.** The marketplace alias `ai-skills`, the alias skills under the 2.x names (`/kb:search`, `/writing-style:check` …) and the `<plugin>@ai-skills` keys no longer work; the upgrade changes each key `<plugin>@ai-skills` to `q-<plugin>@qkit` and keeps it on or off as it was. Affects anyone who still types a 2.x name. Use the 3.0 names: [UPGRADING.md](UPGRADING.md), section "To 3.1.0" |
| `q-kb` `[BREAKING]` | **New exit codes** for `related`, `path`, `impact`, `read` and `export --node`: 3 = the name fits several nodes, 4 = no node has it (both were 2); the answer lists up to 10 candidates. Invalid arguments and stale sources stay 2. Affects scripts that test for exactly 2 in these cases: accept 3 and 4 too. A test for "not 0" needs no change |

### Added

| Where | Main points |
|---|---|
| Install | **Straight upgrade to 3.1.0** from 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 and 3.0.1, with no 3.0.1 install in between. Version 1, 2.0.x and 3.0.0 are still refused (exit 1, nothing written): move to 3.0.1 first. The version 1 migrate code stays in the packages and goes in 3.2.0 (the 3.0.1 notes said 3.1.0) |
| Install | `tools/install/upgrade.ps1 -Target <project>`: finds the version and the kind of install, then calls the right install script. Dry run by default, `-Apply` writes, `-Rollback` goes back; exit 0 done, 1 a condition is not met and nothing was written, 3 failure half-way with the rollback command printed |
| Install | `UPGRADE-WITH-CLAUDE.md` (and `.en.md`) at the root of the repository: give Claude the link and one sentence; it does the dry run, says what will change and installs after your yes |
| Install | `tools/install/install-i3.ps1 -From 3.0.1` (also found by `-From auto`): installs 3.1.0 in `.claude/qkit/v3.1.0` and leaves the 3.0.1 folder in place, renames the state files, keeps the enabled plugins and the router choice (a `go/bin/q.exe.off` stays), warns about files you changed in the 3.0.1 folder and never writes into it. Dry run first, backup before writing, `rollback-i3.ps1 -Apply` gives back every byte. `tools/install/install-cli.ps1`: the same upgrade for `@qkit` 3.0.1 or `@ai-skills` 2.x plugins installed with `claude plugin marketplace add` (folder or git marketplace); it runs `claude plugin` commands after a backup of the Claude Code configuration, and without the `claude` command it stops with the steps by hand |
| `q-core` | Doctor warns when `<plugin>@ai-skills` and `q-<plugin>@qkit` are enabled together (every command and reminder line would come twice), names each old key with its settings file. `tools/install/upgrade.ps1` does not settle this case by itself when the project is already on 3.1.0 or holds two versions: set the named keys to `false`. The line warns against removing a marketplace by hand, which deletes plugin options and data |
| `q-kb` | `qkb hubs`: hub pages and orphan pages. `search`, `query`, `explore`: one sentence quoted from the section with each result (chosen at search time; the index schema is unchanged, no `qkb migrate`). `verify`: warnings for a page its folder README does not name, an ID defined in several files, an undeclared ID prefix and missing front matter keys; the exit code stays. `semantic` proposals: optional `confidence` (0.95 / 0.85 / 0.75 / 0.65 / 0.55) |
| `q-design` | New skill `q-design:liquid-glass`, used only when the user asks for liquid glass by name (`q-design:web` may suggest it once, in one sentence). Default: plain CSS / SVG for any stack. Experimental, not compiled or run: four bundled React 19 + Tailwind CSS 4 components of Liquid Glass UI (11 source files, unchanged; MIT, Bilal Abdullah Gürşen), with the MIT notices of the works inside them (Distortion Waves, glimm, Glisse, Glass HQ liquid-glass, Liquid Glass Studio); solid look for reduced transparency, more contrast, forced colours and missing `backdrop-filter`; installs no package without the user's yes. Not affiliated with Apple. Skills in the set: 48 → 49; always-on descriptions 4,758 → 4,908 characters (limit 5,000) |
| `q-flow` | `flow.py preload`: optional line limits for the always-loaded files, `preload.claude_md_max_lines`, `import_max_lines`, `rule_max_lines`; off by default (0 or no key), a file above its limit gives exit code 1. Folder upgrade from 2.x: the `CLAUDE.md` block of `flow` is replaced by the one of `q-flow` (3.0.1 added a second block) |
| `q-write` | `lint_text.py --steps`: four warning-level rules, `STEP001` to `STEP004`, for step-by-step guides (two actions in one step, condition after the action, vague link text, screen-only directions); off without `--steps`. `q-write:report` types `release` (release notes) and `migration` (migration guide), `references/frames.md` § 7–8 |

### Changed

| Where | Main points |
|---|---|
| Whole set | Bundle version 3.1.0 |
| `q-core` | The Go router `q.exe` (experimental; red proof 24/24) is built again for the new state names: Go 1.27.5, SHA-256 `4b9d22b81f2a59ed1e40dd981370eba671485d346b5c181807d13c1ae1ee50c3` |
| `q-design` | Shorter description of skill `deck`, same meaning |
| `q-kb` | `skills/index/references/commands.md` lists the commands and options that 3.0.1 left out: `embed`, `export`, `benchmark`, `semantic`, `--version`, `explore --semantic`, `related --top`, `impact --top` |

### Removed

| Where | Main points |
|---|---|
| Install | Alias marketplace `ai-skills` (`v<version>-alias` folder) and alias skills: the installer no longer makes them. An upgrade from 3.0.1 moves the old `v3.0.1-alias` folder into the backup folder |

### Migration

From 2.1.0–2.4.0, from 3.0.1 or a new install: [UPGRADING.md](UPGRADING.md), section "To 3.1.0". From version 1, 2.0.x or 3.0.0: section "To 3.0.1" first. Run the script dry first; it prints what it will change.

## [3.0.1] - 2026-12-15

First release of Q Kit; 3.0.0 was not released, its changes below ship with 3.0.1.

| Where | Main points |
|---|---|
| `q-core` | **Go router runs first (experimental; red proof 24/24), Python is the fallback.** The `q-core` zip ships `go/bin/q.exe` (Go 1.27.5, SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957`, also in `SHA256SUMS.txt`); it is not in the repository source. On Windows `hooks/run-hook.sh` lets `q.exe` answer `auto.py hook` once `auto.py go-verify` has checked its SHA-256 (`lib/aiskills/gorouter.py`) and `q.exe --selftest` (file `go/bin/q.exe.ok`). A missing `q.exe`, an unknown SHA-256, a failing selftest or a non-zero exit lets Python answer the same input; `QKIT_ROUTER=python` or a file `go/bin/q.exe.off` keep Python. `hooks/hooks.json` is unchanged. Doctor's `router` step says which router answers. Tests: `plugins/q-core/tests/test_go_first.py` |
| Install | `tools/install/` (new): `install-i3.ps1` / `rollback-i3.ps1` install 3.0.x into a project folder: a machine without ai-skills, or an upgrade from 2.3.1 or 2.4.0 (zip folder declared in `settings.json`). Dry run first, backup before writing, rollback to the exact bytes. With router `python` the installer writes `go/bin/q.exe.off` and leaves `hooks.json` as it is |
| Tools | `package.py --qexe <q.exe>`: puts the Go build into the q-core zip (and the `--all` zip) after checking its SHA-256 against `gorouter.py`; `SHA256SUMS.txt` gets the line `<sha256>  q-core-v<version>/go/bin/q.exe` |
| `shared/rename-map.json` | The 3.0 skill rows carry `folder`, the folder a folder install really writes (`kb-search`, `flow-card`, `design-print`, `writing-style-check`), and their notes say so. `setup/migrate.py`: a version 1 redirect now names the 3.0 skill (`/q-kb:search` in the plugin route, `/kb-search` in the folder route), no longer the 2.3 name `kb:search` |
| `q-flow` | The NEXT block of the lead is the line `**NEXT**` and one bullet per waiting item, one session per bullet (`- Waiting: <session> - <work>`). On a turn started by another session's message with nothing for the approver, the lead stays silent; one check round at minute 00. Optional hook `flow_donewatch.py` (`setup/install.py --donewatch`, off by default) holds back once a `[DONE]` / `[BLOCKED]` not sent with the message tool. `flow.py board part`: one PART table per task. The "no open ticket" refusal names the command to send the first ticket |
| `q-design` / `q-review` / `q-lab` | Eye tests (greyscale, blur) and a named review pass in web / deck / print; heading spacing, two-of-three hierarchy rule, overlay for text on images, red / green never the only difference in charts. `q-review:doc`: first pass, outsider test, vague-amount check, new reference `tech-docs.md` (CC BY 4.0 attribution in `THIRD-PARTY-NOTICES.md`). `q-lab:new`: reference pointer at the step that needs it |
| Docs | Zip names in `q-kb` / `q-flow` details: `q-kb-v3.0.1.zip`, `q-flow-v3.0.1.zip` |

### Migration

Use the 3.0.0 steps below (the names are the same) or the installer script: [UPGRADING.md](UPGRADING.md) section "To 3.0.1".

## [3.0.0] - not released (ships as 3.0.1)

The set is now called **Q Kit**: marketplace `qkit`, 11 plugins. The six 2.x plugins keep their content under new names; five plugins are new. Four optional plugins (`q-lab`, `q-motion`, `q-video`, `q-research`) are off by default.

### Added

| Where | Main points |
|---|---|
| `q-design` | New skill `deck`: 16:9 slides as one HTML file, printed to PDF one slide per page with the installed Edge / Chrome; `deck_check.py` (HTML and PDF rules) and `deck_pdf.py` (overflow measured per slide in the browser, offline print, PDF page count and 16:9 check). Reads the storyline file of `q-write:present` |
| `q-design` | New typed skill `extract`: reads the design language of a web page (colours, type, spacing) into three files, with a grade over eight dimensions; needs Node and playwright-cli |
| `q-write` | New skill `present`: storyline of a talk, slide headlines, speaker notes; `storyline_check.py` (rules S01–S14) |
| `q-write` | New skill `report`: wording and part order of a report in Vietnamese, Japanese and English; `report_lint.py` (rules R01–R10) |
| `q-write` | New skill `mail`: mail and chat messages; `mail_lint.py` (rules M01–M12). New skill `glossary`: term tables as Markdown or CSV / TSV; `glossary_check.py` with `lint`, `apply`, `extract` (rules G01–G07, A01–A02) |
| `q-review` | New skill `doc`: read-only document review from eight angles (purpose and reader, structure, numbers, completeness, wording, format, slides, data); findings `DR-NN` by severity; `doc_scan.py` (hints for Markdown, text, Word, PowerPoint) and `check_report.py` (rules DC01–DC10) |
| `q-core` (new plugin) | One hook router for the whole set: each event starts one process where 2.4.0 started six. Typed skills `help`, `setup`, `doctor`, `status`. `auto.py selftest` runs one router round in a temporary folder; `doctor` has a new step `router` |
| `q-core` | Optional Go build of the router (`go/`, standard library only, built with `go/build.ps1`; the exe is not in the repository). `q.exe --selftest` runs the same four steps as `auto.py selftest`; the Go router prints the same output as the Python one and uses the same state files. `hooks.json` ships with the Python router. Measured on one heavily loaded machine, 20 runs, median: Go answers 1.3–2.1 s per event sooner than the direct Python call (relative figure only) |
| `q-lab` (new plugin, off by default) | Skill workshop, typed commands only: `new` (skill from a template), `lint` (22 codes QL01–QL33), `eval` (trigger cases, 60 / 40 train / test split), `import` (code check and licence check of an outside source, PASS / REVIEW / FAIL), `pack` (checks P1–P5, reproducible zip with `SHA256SUMS.txt`, `verify`). Scripts use the standard library only |
| `q-kb` | Optional embedding model multilingual-e5-small for search, off by default and not shipped: new pages `docs/semantic-model.md` / `.en.md` (where to put the model, on / off, check) and `setup/model_check.py` (read-only; states OFF, ABSENT, READY, BROKEN; exit 1 only for BROKEN). A model that is absent or cannot run → keyword search as before |
| `q-motion` (new plugin, off by default) | Typed skill `gsap`: GSAP animation rules; `gsap_lint.py` (rules G01–G08, `gsap-lint: ignore Gnn`); references from gsap-skills (MIT), kept as published |
| `q-video` (new plugin, off by default) | Typed skills `script`, `cut`, `subtitle`, `render`: HTML scenes captured with the installed browser and encoded with ffmpeg. No Remotion dependency |
| `q-research` (new plugin, off by default) | Typed skills `docs`, `web`, `compare`, `brief` |
| `q-code` | New typed skills `perf` (`bench.py`: median comparison, 10 % default threshold), `rust` (`rust_check.py`: fmt, check, clippy, test, always `--offline`), `go` (`go_check.py`: fmt, vet, test, no module download) and `port` (`golden_diff.py`: exit code and stdout of the old and the new program). Every script prints a plan by default and runs with `--apply` |
| Tools | `rename_map_check.py` checks the 3.0 rows before and after the plugin folders are renamed |

### Changed

| Where | Main points |
|---|---|
| Whole set | Bundle version 3.0.0. Marketplace `ai-skills` → `qkit`; plugins `kb`, `flow`, `writing-style`, `design`, `review`, `code` → `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review`, `q-code`; skills `<plugin>:<skill>` → `q-<plugin>:<skill>`. Two skills also change their own name: `writing-style:check` → `q-write:edit`, `design:report` → `q-design:print`. `shared/rename-map.json` has 31 new rows (`"since": "3.0.0"`) |
| Hooks | The six 2.x plugins only register themselves at SessionStart (`auto.py hook --plugin <name> --register`); prompts and tool events are handled by `q-core`. Without `q-core` no reminder line is printed and `doctor` answers WARN. Measured on one machine, 20 runs, median: UserPromptSubmit 1,407.8 ms with six processes, 332.8 ms with one |
| Reminder lines | New groups: translation → `q-write:translate`, mail → `q-write:mail`, glossary → `q-write:glossary`. The words "glossary", "用語集" no longer lead to the KB reminder. A mail reminder needs a phrase such as "write an email"; the word "email" alone does not trigger it |
| `q-write` | The Translate mode of `check` is now the skill `translate` (`translate_check.py`, rules T01–T10; new reference `ui-text.md`). The style guides per language, `fact_check.py` and `pptx_check.py` stay in `edit`; `translate` calls them |
| Optional plugins and skills | The marketplace marks `q-lab`, `q-motion`, `q-video`, `q-research` with `"tags": ["optional"]`; `q-core:setup` lists them as off by default. Their skills, `q-design:extract` and `q-code:perf` are typed only, so they add nothing to the always-loaded description text |
| Budget | `tools/budget.json`: at most 12 plugins and 50 skills (2.x: 6 and 20). Always-loaded description text of all plugins at most 5,000 characters (2.x: 4,000; owner approval); per plugin still 1,800 |
| Rendering | PDF and frame capture (`deck`, `print`, `q-video`) use the Edge / Chrome installed on the machine, found at the standard paths. No browser is shipped. No browser, or a browser that prints nothing → exit 3 with one line |
| State names | Unchanged in 3.0.0: the switch file `ai-skills.auto.json`, the state folder `<claude home>/ai-skills/state/`, the block markers `<!-- BEGIN ai-skills:<plugin> -->` and the line prefix `[ai-skills]` |

### Removed

| Where | Main points |
|---|---|
| `q-write` | `/writing-style:check translate`: use `/q-write:translate` |
| Whole set | Nothing removed yet: the 54 rows of `rename-map.json` with `"remove_in": "3.0.0"` (version 1 bundle names, 2.2 hook names, 2.3 skill names with a hyphen) are past their date; `tools/rename_map_check.py` reports 44 of them as due. Their support (the version 1 migrate step and its redirects) is removed in 3.1.0 |
| Not shipped | `q-video:explain` (needs manim and LaTeX), the skills `brand`, `q-motion:web`, `q-motion:polish` (their content is in `q-design:web`), a bundled Chromium, Remotion |

### Migration

A plugin install shows the new names at once: remove the marketplace `ai-skills`, add the 3.0.0 folder, install `q-core@qkit` and each plugin in use. The `enabledPlugins` keys change from `<plugin>@ai-skills` to `q-<plugin>@qkit`. Install `q-core` to keep the reminder lines. `shared/rename-map.json` lists every old name until 3.1.0 and names the folder a folder install writes (`kb-search`; see 3.0.1). Steps, known limits and the way back: [UPGRADING.md](UPGRADING.md).

### Third-party

Text adapted with attribution: design-extract (MIT) and playwright-cli (Apache-2.0) in `q-design:extract`; gsap-skills (MIT) in `q-motion:gsap`; pyramid-principle (Apache-2.0) and unslop (CC BY 4.0) in `q-write`; stop-slop (MIT) in `q-review:doc`. Ideas only, wording our own: humanizer, kyoten-skills (MIT), minto-skill (no licence file). The Go router uses the Go standard library only. Every outside source was code-checked before use. Rows: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## [2.4.0] - 2026-12-11

| Where | Main points |
|---|---|
| `design` | Quality gates in three tiers (T1 must · T2 waivable with a written reason · T3 advice) for `report` and `web`; web gates get IDs W1–W8, E1–E6, L1–L6, old names "Effects gate n" / "Landing gate n" stay as aliases until 2.5.0 |
| `design` | Skill `report`: fixed part order per report type, a meta block, status symbols always with a word, a closed class set for the HTML templates; `report_check.py` rules H13–H17 and waivers (`report-check-waive`) |
| `design` | Skill `web`: new `scripts/render_check.py` (render at 375 / 768 / 1280 px, horizontal overflow and script errors); `ui_lint.py` 25 rules (QL23–QL25); more anti-patterns (AP-19–AP-39, product-swap test); motion limits, CJK / Vietnamese UI text, edge-case matrix, colour pairs, modern CSS with fallbacks, a supported-browser line; UI audit: redesign contract, fresh-context reviewer. Skill `chart`: form first, one accent, stat tile = number only |
| `writing-style` | `fact_check.py --mode summary` also checks file names and quotes against the source (the `digest` self-check runs it); `pptx_check.py --text` checks the text on slides (body size, long paragraphs, estimated overflow, leftover placeholder text) |
| `review`, `code` | Reports get a section "Not reviewed, with reason"; a finding without a citation is dropped. New `check_report.py` for `review:code` (C01–C05) and `code:debug` (D01–D03), rule R10 for `review:design`; `review:code` axis briefs in one-rule format with impact level |
| Tools | `tools/tests/test_doc_consistency.py`: links in every Markdown file and the command-line options named in the docs exist |
| Known limit | `render_check.py` and the PDF export need a headless Edge / Chrome that prints; on a machine where it prints nothing, the browser tests are skipped and `render_check.py` answers exit 3 with one line (no false `FAIL R03`) |

### Migration

Nothing to rename. HTML reports made with 2.3.1 may now get `FAIL` from the new rules H13–H16 of `report_check.py`: fix them, or waive a tier-2 rule with a reason in `<meta name="report-check-waive">`. Steps: [UPGRADING.md](UPGRADING.md).

## [2.3.1] - 2026-12-10

| Where | Main points |
|---|---|
| Whole set | README (VI / EN) rewritten as a short page: 2–3 minute summary, one working turn, install and check, the six plugins, limits. The longer parts moved without loss: automatic reminders and hooks to `docs/guide/auto.md`, installers and the portable package to `docs/guide/install.md`, internals and context cost to `docs/guide/internals.md`, the comparison with similar repositories to `docs/guide/compare.md`, repository layout and pre-commit checks to `CONTRIBUTING.md`, the rename figure to `UPGRADING.md`; new `UPGRADING.en.md`. Figures in `docs/img/` (spec `.json` next to each SVG). Copyright line: "ai-skills contributors" |
| Six plugins | README (VI / EN) on one template (`tools/templates/readme/`); details that did not fit in 12 KB in `plugins/<plugin>/docs/details.md`, inside the plugin zip |
| `design` | Skill `diagram`: optional node key `tone`, one colour per plugin; output without `tone` unchanged |
| Tools | `tools/readme_check.py` checks the plugin READMEs, skill READMEs and `docs/guide/` (size, VI / EN pair, figures and specs, sections, heading icons, version); limits in `tools/budget.json` key `readme`, now at level error except the skill README size; `docs/maintainers/STANDARDS.md` lists the icon set |
| Whole set | No change in the behaviour of skills, scripts or hooks except the `tone` key above |

## [2.3.0] - 2026-12-09

| Where | Main points |
|---|---|
| Whole set | Hook `auto.py`: one quiet reminder line per turn names the right `/<plugin>:<skill>`; nine items with one switch each (`ai-skills.auto.json`, user and project), a chat request "auto status" shows or changes them; a 10-step design chain; replaces the three older reminder hooks (`kb_route.py`, `flow_context.py`, `style_remind.py`: files stay, no longer registered) |
| Whole set | Nine skills renamed, no redirect (see Migration); descriptions rewritten inside the 4,000-character budget; every skill uses the standard sentences of `docs/maintainers/COMMON-RULES.md`, checked by `tools/rules_check.py` |
| Whole set | doctor: groups `rename`, `auto`, checks D5 and D6; README (VI / EN): new section "Auto", new-names table, comparison table with similar repositories, figures `docs/img/` rebuilt; `UPGRADING.md` and `THIRD-PARTY-NOTICES.md` updated |
| `review`, `design` | Standard sentences and `auto.py`; no skill renamed |
| Known limit | The folder installers of `kb` and `flow` do not install `auto.py` yet; the plugin install does |

### Migration

Old skill names stop working at once. Plugin install: `claude plugin marketplace update ai-skills`, `claude plugin update <plugin>@ai-skills`, then a new session. Folder install: run `python setup/install.py --target <project> --apply` again. Steps: `UPGRADING.md`.

| Old name | New name |
|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

| Where | Main points |
|---|---|
| `writing-style` | Hook `style_remind.py` also reminds after a document file is written (Write, Edit, MultiEdit, and Bash / PowerShell commands that name a recently changed file); setting `repeat`; reminders come again after a compact; `out/` is an output folder by default |
| `flow` | `flow_clearguard.py`: a config file that exists but cannot be read counts as on (fail closed) |
| `kb`, `flow`, `design`, `writing-style` | doctor: new group `dup` (D1–D4) reports skills or hooks installed twice; the `migrate.py` report of `writing-style` now says to install the plugin |
| Whole set | Upgrade routes from version 1, 2.0.0, 2.1.0, 2.2.0 tested (`tools/tests/test_upgrade_paths.py`) and written in `UPGRADING.md`; every text file uses LF and `tools/check.py` refuses a CR; README (VI / EN) in two parts with figures in `docs/img/`; this file |

## [2.2.0] - 2026-12-09

| Where | Main points |
|---|---|
| `review`, `code` | First release: `review` (skills `design`, `code`) and `code` (skills `debug`, `change`, `tool`) |
| `design` | Skills `chart` and `diagram` |
| `kb` | `codemap.py` updates by file fingerprint, `codemap.py worksheet`, `qkb changes` |
| `flow` | Hook `flow_clearguard.py`; context limits as a percent of the window; `flow.py preload`, `daily`, `trash scan` |
| Whole set | One version for every plugin; shared read-only health check `doctor.py` |

Older releases: see the plugin CHANGELOG files.
