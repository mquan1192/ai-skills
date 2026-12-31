[Tiếng Việt](UPGRADING.md) · English

# Upgrading Q Kit (formerly ai-skills)

This page tells you how to reach the newest version from the one you use now, so that each skill and each hook is left with one copy in the project. If you use 4.2.0, read "From 4.2.0 to 4.3.0" directly below. If you use 4.1.0 or 4.0.0, do the same, then read the tables of the versions in between. If you use 2.1.0 to 2.4.0, 3.0.1 or 3.1.0, follow "To 4.0.0": its steps now take you straight to 4.3.0; then read the tables "What to look at" of 4.1.0, 4.2.0 and 4.3.0. For older versions, start at the section "Routes to 2.3" and follow the sections after it.

## From 4.2.0 to 4.3.0

There is nothing to migrate: no configuration file is converted. Three skills were merged into others; their old names no longer work (last rows of the table). What is new: [`CHANGELOG.md`](CHANGELOG.md).

### How

**Installed with `claude plugin`** (most computers):

1. `claude plugin marketplace update qkit`
2. `claude plugin update q-core@qkit`, then the same for every other Q Kit plugin that you use.
3. Open a new session. `q-core` downloads the `q` of 4.3.0 once. Type `/q-core:doctor`: the line `program` must say `OK`.

If the marketplace is fixed to an older tag, for example `v4.2.0`, command 1 stays on that tag: fix it to `v4.3.0` with the two steps in "Stay on 3.1.0", then go on with command 2.

**Installed into a project by `q setup`**: follow "Installed by the installer or by folder copy" below, in the Q Kit 4.3.0 folder. A plugin that was off stays off, your settings files are kept, and the folder `v4.2.0` stays for the way back.

### What to look at

| If you | Then |
|---|---|
| want the rules for languages and frameworks | `q-lang` and `q-stack` are now on in a new install. If you have them, they are off, because older versions installed them off: `claude plugin enable q-lang@qkit`. If you do not have them: `claude plugin install q-lang@qkit`. The same for `q-stack`. With `q setup`: `--enable q-lang,q-stack` on `plan` and `apply`. Then open a new session |
| use another set of process skills too | `q setup plugin core --target <project> --apply` writes one paragraph into `CLAUDE.md`, so that Claude opens the Q Kit skill as well. `q setup apply` does it by itself (`--no-claude-md` leaves it out) |
| have a KB index | It can show `STALE` once with `link_rules_old: true` or `code_index_old: true`. `q kb update` settles it; no `build` is needed, and proposals, reviews and history stay. Before that `q kb search` still works, and `q kb brief` asks for the update |
| have code under `source_paths` | The index now also holds functions and calls, so it is larger. To leave them out, set `"skip_code_index": true` in `.qkb/config.json`, then run `q kb update` |
| do not want another reminder when Claude opens a code file | The new item `kb-code` is on, only in projects with a KB. `q auto off kb-code` switches it off |
| have a tool or a CI step that reads `links.broken` of `q kb verify --links` | File names in backticks no longer count there. Those that lead to no file are under `links.backtick_paths` and do not change the exit code |
| run `q design ui-lint` in CI | Three new rules (QL29 to QL31) can report pages that passed before: a page with a dark theme needs `<meta name="darkreader-lock">` and `color-scheme: only light` or `only dark` |
| copied `liquid-glass.css` into a project | The new file follows the `color-scheme` of the page. A page that turns dark only by `prefers-color-scheme` must set `color-scheme: only light` on `:root`, and `only dark` inside the media query (`references/css-svg.md` of the skill, section 2a) |
| copied `micro-interactions.js` of `q-design:web` | Take the new file: in the old one a failed action looks done in `E-DEL-1`, `E-ROW-4`, `E-HOLD-1`, `E-BULK-1` and `E-AI-4`. The new one waits for the promise that your `confirm`, `commit` or `act` returns; a function that returns nothing counts as done, as before |
| copied `tokens/effects.css` or `examples/effects.css` of `q-design:web` | Your copy stays as it is. In the new files a modal opens in 280 ms instead of 350, and the other single changes are shorter too |
| type `/q-review:independent` | It is now the light level of the code review: `/q-review:code light`. A small change takes that level by itself |
| read the exit code of `q review code-check-report`, `design-check-report` or `doc-check-report` | They now exit 1 when the verdict line is missing or does not fit the findings (also a Critical or Major finding written outside the table), and for an empty report |
| close the review of a card with a report of one word | `q flow ticket done` refuses a `PASS` whose report says otherwise (an item `Not met` or `FAIL`, an open Critical or Major finding) or names no `file:line`; the message names the line |
| run `q design render-check` or `deck-pdf` in CI | Pages that overflow at 375 px, and slides with text that is too small or too pale, now fail; before, they passed |
| set up `q-kb` anew in a project that has `docs/` | The index now reads these documents where they are. `--docs kb` is the earlier way (pages written into `kb/`). An existing setup does not change |
| type `/q-research:docs` or `/q-research:brief` | Both are now part of the two other skills and the old names no longer work: `/q-research:web docs …` and `/q-research:compare brief …` |

### Back to 4.2.0

- Installed with `claude plugin`: fix the marketplace to `v4.2.0` as in "Stay on 3.1.0" (write `v4.2.0` for `v3.1.0`), then run `claude plugin update <plugin>@qkit` for each plugin.
- Installed by `q setup`: "Go back to the old version" below. After an upgrade from 4.2.0 it puts the project back on 4.2.0.
- 4.2.0 reads an index of 4.3.0, but has no `q kb brief`, and says `STALE` when the index holds kinds of code files that it does not read (`.ps1`, `.java` …). It does not know the key `skip_code_index`: take it out of `.qkb/config.json` before you go back. `q kb update` with 4.2.0 brings the old reports of broken links back, and 4.3.0 then needs one `q kb update` again.

## From 4.1.0 to 4.2.0

There is nothing to migrate. The steps are the ones above and take you straight to 4.3.0; read this table too. An install by `q setup` keeps the folder `v4.1.0` for the way back. Before you go back to 4.1.0, end the tasks in the state `SUBMITTED`, or take them up again with `q flow task resume`; 4.1.0 does not know this state.

### What to look at

| If you | Then |
|---|---|
| have a tool that compares the SHA-256 of a `TASK.json` | The file can change now: `q flow task edit` writes it again and keeps the old one in `history/`. Take the SHA-256 from `STATUS.md` again after an edit |
| have a tool that reads `status.json` or `STATUS.md` of the tasks | A task can have the new state `SUBMITTED`: handed in, waiting for a check |
| share one `.workflow/` between several sessions or computers | Upgrade all of them before one uses `q flow task submit`: 4.1.0 shows a submitted task as `CLAIMED` |
| want a reason when a worker does not know how full its context is | Set `context.require_tokens` to `true` in `.workflow/workflow.config.json`; then `task claim` and `task takeover` take `--context unknown` only with `--reason`. The default is `false`: nothing changes |
| have a glossary with a column named `VN` | It is read as Vietnamese now. If `.qkb/config.json` of the project has `glossary_columns`, add `VN` there yourself. If it does not, the index shows `STALE` once; `q kb update` settles it |
| have an index with skipped files (`skip_secrets`) | The first `q kb update` reads those files again once, because fewer lines count as secrets now |
| have your own skill in place of one that the folder install of `q-kb` copies | Name it in `skip_skills` of `kb.config.json`, for example `["request"]` |

## From 4.0.0 to 4.1.0

Nothing was removed that you have to replace, and no configuration file is converted. The steps are the ones above and take you straight to 4.3.0; read all three tables "What to look at". An install by `q setup` keeps the folder `v4.0.0` for the way back.

### What to look at

| If you | Then |
|---|---|
| rely on the reminder to look in the KB, or to review before sending | Both are off by default now. Turn them on: `q auto on kb-first`, `q auto on review`. A `qkit.auto.json` that already says `true` keeps them on |
| do not want Claude to receive the text of a skill with a code file, for example because the project has its own code rules | `q auto off skill-hint` turns it off for you in every project. For one project: add `--scope project`, or write `"items": {"skill-hint": false}` in `.claude/qkit.auto.json`. That file counts only for the folder in which a session is opened: do it in each such folder. Left on, at most five skills come into one context, about 1,500 to 2,000 tokens each; every sub-agent counts for itself |
| have `lang_rules.languages` in `.review/review.config.json` | With `"typescript"`: add `"javascript"`, so that `.js`, `.jsx`, `.mjs` and `.cjs` files are scanned as before. With `"javascript"`, `"js"` or `"jsx"`: add `"typescript"` for `.ts` and `.tsx` files |
| want the reminder to check the wording after an `.html` file | It no longer comes. To have it back, list `.html` in `file_reminder.extensions` of the project's style settings; this holds for the plugin and for a folder install |
| use `q flow ma-run` with your own `api.key_env` | The name of the variable must start with `ANTHROPIC_` or `CLAUDE_`. Rename it in the environment and in `workflow.config.json` |
| copied `theme.js` of `q-design:web` into a project | Your copy still works. To take the new one, take `theme.js`, `theme-switch.css` and the switch of three positions in `examples/dashboard.html` together: the switch is no longer a `<select>`. `theme.js` stands in `<head>`, before the style sheets. The page stores only `light` or `dark` under the key `qwd-theme`; an old value `system` counts as auto |
| copied the card with the light under the mouse | Your copy still works with the old token file. The new token file has no `--q-spotlight`: drop the effect, or define that variable yourself |

### Back to 4.0.0

- Installed with `claude plugin`: fix the marketplace to `v4.0.0` as in "Stay on 3.1.0" (write `v4.0.0` for `v3.1.0`), then run `claude plugin update <plugin>@qkit` for each plugin.
- Installed by `q setup`: "Go back to the old version" below. After an upgrade from 4.0.0 it puts the project back on 4.0.0.

## To 4.0.0

This section was written for the big change in 4.0.0; its steps now install 4.3.0. Update the plugins and open a new session: that is all for most people who come from 3.0.1 or 3.1.0. Version 4.0.0 needs no Python. At the first session `q-core` downloads one program, `q`, checks its SHA-256 and does the work of all the old scripts.

You can go straight to 4.0.0 from ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 and from Q Kit 3.0.1 and 3.1.0. Version 1, 2.0.x and 3.0.0 are refused (exit code 1, nothing written): move to 2.3.1 first ([Release v2.3.1](https://github.com/mquan1192/ai-skills/releases/tag/v2.3.1), section "Routes to 2.3"), then straight to 4.0.0.

### Which computers

| Computer | 4.0.0 to 4.3.0 |
|---|---|
| Windows x64 | Yes. Git for Windows is needed for the commands inside the skills |
| Linux x64, also WSL and cloud sessions | Yes |
| macOS, Linux arm64 | No program. Stay on 3.1.0 (next section) |

The first session needs `github.com` and `release-assets.githubusercontent.com`. Without network, or for the messages you may see: [`docs/guide/install.en.md`](docs/guide/install.en.md).

### Stay on 3.1.0

On macOS and Linux arm64, 4.0.0 installs, but its hooks stay silent and the commands of the skills do not run. Fix the marketplace to the tag of 3.1.0; 3.1.0 still needs Python.

- Q Kit is not installed yet: `claude plugin marketplace add mquan1192/ai-skills#v3.1.0`, then install the plugins.
- Q Kit is installed without a tag: in `~/.claude/settings.json`, under `extraKnownMarketplaces`, `qkit`, `source`, add `"ref": "v3.1.0"` next to `"repo"`. Then run the same `marketplace add` command; both steps are needed, in this order. If 4.0.0 is installed already, run `claude plugin update <plugin>@qkit` for `q-core` and every other Q Kit plugin: this brings them back to 3.1.0. Do not remove the marketplace: that deletes the options and data of its plugins.

A marketplace fixed to a tag stays there when you update.

### Before you start

- Close every Claude Code session open in the project.
- The project has a KB: make a backup of the index with the old version first (`qkb backup`, section "KB data during an upgrade").
- For the installer way: unzip `qkit-v4.3.0.zip` into a **new** folder; do not unzip over the folder of the old version. You do not need your own backup: the installer saves every file before it writes, in `<project>/.qkit-backup/<stamp>/`, and adds the line `.qkit-backup/` to `.gitignore` when the project has `.git`. The backup may contain keys or tokens that sit in `settings.json`: do not share this folder.

### Which way

| How Q Kit got there | Do |
|---|---|
| `/plugin` or `claude plugin install`, from the GitHub repository, 3.0.1 or 3.1.0 | "Installed with `claude plugin`" |
| `/plugin` or `claude plugin install`, ai-skills 2.1.0 to 2.4.0 | "Installed with `claude plugin`", the part for 2.x |
| The installer of 2.x, 3.x or 4.x, or skill folders copied into the project | "Installed by the installer or by folder copy" |

### Installed with `claude plugin`

From 3.0.1 or 3.1.0, on every system that 4.0.0 supports:

1. `claude plugin marketplace update qkit`
2. `claude plugin update q-core@qkit`, then the same for every other Q Kit plugin that you use. Every plugin needs `q-core` now; if you did not have it, the update of the other plugin installs it. Between the two commands Claude Code may say that such a plugin failed to load.
3. Open Claude Code again and type `/q-core:doctor`.

From 2.x, on Windows, with PowerShell 7.2 or newer:

1. Close Claude Code.
2. Dry run in the Q Kit 4.3.0 folder: `pwsh -NoProfile -File tools\install\install-cli.ps1`. You must see `KET QUA: DRYRUN OK`.
3. Upgrade: run the same command again with `-Apply`.

Then, in each project that uses `q-flow`, move its settings to schema 3. Run this in the Q Kit 4.3.0 folder, after `sh plugins/q-core/boot/q-boot.sh`:

```bash
plugins/q-core/bin/q setup config --target <project>
plugins/q-core/bin/q setup config --target <project> --apply
```

The first command only shows what would change.

### Installed by the installer or by folder copy

Run in the Q Kit 4.3.0 folder. On Windows without Git Bash, build the program with `powershell -NoProfile -ExecutionPolicy Bypass -File plugins\q-core\boot\q-boot.ps1`, then use `plugins\q-core\bin\q`.

1. Get the program:

   ```bash
   sh plugins/q-core/boot/q-boot.sh
   ```

2. Dry run, nothing is written:

   ```bash
   plugins/q-core/bin/q setup plan --target <project> --env local
   ```

   The last line looks like `qkit_setup: PLAN OK - <n> thay doi - <k> khoa bo - digest <12 characters> - log <file>`. The log file lists the changed files, the dropped settings keys, and the lines in your own files that still call an old script, each with its new command.
3. Upgrade, with the digest just printed:

   ```bash
   plugins/q-core/bin/q setup apply --target <project> --env local --expect <digest>
   ```

   If the disk or an argument differs from the `plan` run, the installer refuses (code 3) and writes nothing. On an error half-way it puts everything back and exits with 1.
4. Change by hand the lines that step 2 listed. The installer does not edit your own files.
5. Open Claude Code in the project again and do the section "Check after the upgrade" below.

**`--env local|cloud`** says whether the project runs on your own machine or in cloud sessions; the value is written to `environment.kind` of `.workflow/workflow.config.json`. `cloud` uses the folder copy: the Q Kit folder must be inside the project, only relative paths go into `settings.json`, and you commit the result. `--env cloud --way plugin` is refused.

**Two installs that overlap.** If the project has both copied skills / hooks and the enabled `q-core` plugin, every reminder is printed twice. `plan` prints `HAI CACH CAI TRUNG NHAU` and `apply` refuses until you add `--way plugin` (keep the plugin, remove the copied hook lines) or `--way folder` (keep the folder copy, turn off the duplicate plugin keys). On your own machine choose `plugin`; a project for cloud sessions chooses `folder`.

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | Done, dry run passed, or already on 4.3.0 | Go to the next step |
| 1 | Refused, nothing written; or an error half-way that was already put back | Read the `DUNG: …` line |
| 2 | Wrong argument | The error line names the argument |
| 3 | The disk changed after `plan` | Run `plan` again |
| 5 | The way back does not match the SHA-256 of the earlier version | Keep the backup folder as it is and read `setup.log` inside it |

All options: `tools/install/README.md`.

### Old commands and new commands

The scripts of 3.x are gone, also the copies in `.workflow/scripts/` and `.qkb/engine/`. Change your own scripts, CI files and notes.

| 3.1.0 | 4.0.0 |
|---|---|
| `python .workflow/scripts/flow.py <command>` | `q flow <command>` |
| `qkb <command>`, `python … qkb.py <command>` | `q kb <command>` |
| `python … auto.py status`, `on`, `off` | `q auto status`, `on`, `off` |
| `python … doctor.py --root .` | `q doctor --root .` |
| `python setup/install.py` of `q-kb`, `q-flow`, `q-design` | `q setup plugin kb`, `flow`, `design` |
| `python setup/migrate.py` | `q setup migrate` |
| `tools\install\upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1` | `q setup plan`, `apply`, `rollback` |
| The portable package with Python inside | Not needed; see "Offline or behind a proxy" in [`docs/guide/install.en.md`](docs/guide/install.en.md) |

Inside a Claude Code session `q` is found by itself. In your own terminal use the full path `<q-core folder>/bin/q`.

### Move the `q-flow` settings to schema 3

If `.workflow/workflow.config.json` exists, the installer moves it: schema 1 → 2 (as in earlier versions), then 2 → 3. Dropped keys are written to the log with a shortened value; the old values stay whole in the backup. Unknown keys are kept and reported as `WARN unknown key …`.

| Old key | In version | Schema 3 |
|---|---|---|
| `approval_name`, `owner_name` | 2.2.x (schema 1) | → `approver` |
| `writing_style_skill` | 2.2.x | → `integrations.writing_style_skill` |
| Top-level team keys (schema 1) | 2.2.x | → `team.*`, then follow the rows below |
| `mode: team` | 2.2.0–3.1.0 | → `mode: multi` |
| `team.roles.<ROLE>.writes` | 2.3.0–3.1.0 | → `write_set_templates.<role>` (role name in lowercase) |
| `team.roles.<ROLE>.session_title`, `session_id`; `team.session_map_file` | 2.3.0–3.1.0 | Dropped |
| `team.roles.<ROLE>.model`; `models.*` | 2.3.0–3.1.0 | Dropped; replaced by `tiers.*` |
| `team.stale.sent_minutes` | 2.3.0–3.1.0 | Dropped (`card` still uses the default value in the code) |
| `team.stale.accepted_hours` | 2.3.0–3.1.0 | → `tasks.lease_minutes` = hours × 60; a value that is not a positive number is dropped |
| `team.report.max_waiting_items` | 2.3.0–3.1.0 | → `report.max_waiting_items` |
| `team.report.batch_minute`, `from`, `to`; `team.sprint.*`; `team.docs.publish_windows` | 2.3.0–3.1.0 | Dropped |
| `team.steplog.*` | 3.0.1–3.1.0 | → `steplog.*` |
| `team.limits.*`, `team.policy_file`, `team.shared_paths`, `team.shared_paths_except` | 2.3.0–3.1.0 | Move to the top level, same name |
| `donewatch.enabled` | 3.1.0 | Kept |
| Unknown key | every version | Kept, reported as `WARN unknown key` |

New keys of schema 3 (default values): `schema` 3, `environment.kind` `local`, `tasks.dir` `.workflow/tasks`, `tasks.lease_minutes` 120, `tasks.max_active_per_worker` 1, `tasks.max_active_total` 0 (no limit), `tiers.default` `opus`, `tiers.table` `.workflow/models.json`, `tiers.max_age_days` 30, `autonomy.level` `standard`, `api.enabled` `false`, `api.key_env` `ANTHROPIC_API_KEY` (a variable name, never a value), `api.max_sessions` 1, `api.max_session_hours` 1. `context.warn_tokens` (200,000) is the only clear threshold: the skill, the `task claim` command and the hook all read this key.

Two things to know:

- A value that already exists in the new place is kept; the old value goes to the dropped list.
- `q flow` 4.0.0 still reads schema 2 settings (it treats `team` as `multi`). This backward reading will be removed in the next MAJOR version, so move the settings now.

### `team` and `lead` are replaced by `tasks`

| 3.1.0 | 4.0.0 |
|---|---|
| `/q-flow:team`, `/q-flow:lead` (folder install: `flow-team`, `flow-lead`) | `/q-flow:tasks` (folder install: `flow-tasks`) |
| `mode: team`, sessions split into the roles LEAD, DOCS, BUILD, REVIEW, OPS | `mode: multi`, sessions without roles; each task has a folder `.workflow/tasks/<ID>/` |
| Work handed over by tickets and messages | `q flow task new`, `claim`, `renew`, `note`, `done`, `release`, `stop`, `cancel`, `takeover`, `status`, `decide`, `tier`, `archive` |

- Each file of a task has exactly one writer: `TASK.json` (who creates the task), `CLAIM.json` (who takes it), `RESULT.json` (who holds the task), `STOP.json` (the stop order). Taking a task is atomic; if two tasks have overlapping file sets, the later one is refused. A task whose hold has expired can be taken again only with `takeover`.
- **Autonomy level** `autonomy.level`: `standard` (default) lets a session work inside its `write_set` without asking; `cautious` asks before every command that writes, every file change and every merge. At both levels the session always stops and asks when the work cannot be undone, touches sensitive data, affects things outside its work area, or the plan has broken down. Check command: `q flow autonomy level|write|command|merge|env` (exit code 0 `GO`, 1 `ASK`, 2 wrong argument; this command writes nothing).
- **Decision table**: a session that finishes writes the choices it made itself (`CHOICE-n`) into `RESULT.json`. The coordinating session looks at them with `q flow task decide <ID>`, then accepts or rejects with `q flow task decide <ID> CHOICE-n accept|reject`.
- The `card` flow (ticket, gate, freeze, release) does not change. In `multi` mode, LEAD, BUILD, REVIEW … are step labels of the card commands, not roles of sessions.
- The `--donewatch` hook (optional): with schema 3 it accepts only reports sent to the role `LEAD` ("→ LEAD").
- Folder install: the upgrade removes the skill folders `flow-team` and `flow-lead` (with a backup; a file you changed is kept). Doctor reports the group `team-old` when something is left.

### Other changes to know

- **Hooks**: only `q-core` registers hooks. The router reads the enabled plugins itself, has 12 items instead of 9, and gives each reminder once per write. It also reads the project's `.writing-style/style.config.json`. Details: [`docs/guide/auto.en.md`](docs/guide/auto.en.md).
- **Go router**: `q.exe` of 3.1.0 and the variable `QKIT_ROUTER` are gone; `q` does this work on both systems.
- **`q-design:chart`** reads CSV and writes SVG. It makes no Excel chart; save the sheet as CSV first.
- **`q-kb`**: run `q kb update` once after the upgrade. The text format of the index changed, so `q kb status` says `STALE` (`text_format_old`) until then. The index keeps its schema; no full rebuild is needed. In multi mode `kb-update` is copied only into the folder of the KB manager (`--manager-folder`).
- **The `q-flow` installer** also copies the model table `.workflow/models.json`, the price table `.workflow/prices.json` and the agent template `.workflow/agents/agent.json`. A copy you edited is kept; the new one goes to `.workflow/pending/`.
- **Doctor** has new groups, among them `program`, `path`, `team-old`, `schema` and `mkt-path`; the groups about Python are gone. Table: [`docs/guide/install.en.md`](docs/guide/install.en.md).
- **New, optional**: run one task through the Managed Agents API (paid, you set the key yourself): [`docs/guide/api-managed-agents.en.md`](docs/guide/api-managed-agents.en.md). CI template and the commands `q flow ci-check`, `q flow repo-check`: [`docs/guide/ci.en.md`](docs/guide/ci.en.md).

### Go back to the old version

```bash
plugins/q-core/bin/q setup backups --target <project>
plugins/q-core/bin/q setup rollback --target <project>
plugins/q-core/bin/q setup rollback --target <project> --apply
```

`backups` lists the stamps in `.qkit-backup/`. `rollback` without `--apply` only prints what it would do; the default is the newest install that has not been put back, and `--backup <stamp>` picks another one. `rollback --apply` puts back `settings.json`, the state files, `workflow.config.json` and the old skills and scripts byte for byte; what the new version created is moved into the backup, not deleted. In `CLAUDE.md` only the blocks of Q Kit are taken out; what you wrote after the install stays. Then open Claude Code again. 3.1.0 needs Python again.

- Installed with `claude plugin` from the repository: fix the marketplace to `v3.1.0` as in "Stay on 3.1.0", then `claude plugin update q-core@qkit` and the same for every other Q Kit plugin (`claude plugin install` only answers that the plugin is installed).
- Upgraded with `install-cli.ps1`: `pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback -Apply`.

### Check after the upgrade

- Type `/q-core:doctor`: no `FAIL` line, and the line `program` says `OK`.
- `.workflow/workflow.config.json` has `"schema": 3` and `"mode"` is `solo` or `multi`.
- The project has a KB: `q kb status` says `STALE` at first; run `q kb update` once, then it must say `CURRENT`.
- Type any prompt: each reminder line is printed once and starts with `[qkit]`.

### Not verified

| Item | Status |
|---|---|
| Windows on arm64 | Gets the x64 program, which Windows emulates; not tried |
| Plugins added through a claude.ai account in cloud sessions | Not tried with version 4; tried is the setup script of the environment |
| `install-cli.ps1` with 4.3.0, also from 4.0.0, 4.1.0 and 4.2.0 | Not run on Windows; use `-Rollback -Apply` if there is a problem |
| The Managed Agents API runner | Offline tests only: [`docs/guide/api-managed-agents.en.md`](docs/guide/api-managed-agents.en.md) |
| Version 2.0.1 | No release to try; the installer refuses it like 2.0.0 |

## To 3.1.0 (old version)

The route to 3.1.0 uses the PowerShell scripts that were removed in 4.0.0; to reach exactly 3.1.0, use `UPGRADING.en.md` inside the 3.1.0 zip. From 2.1.0–3.0.1, upgrade straight to 4.0.0 (the section above). The three parts below are still true for 4.0.0 and are kept here. Every later section on this page is history: its commands belong to the package of that version, not to 4.0.0.

### Old and new names

The 2.x names no longer work after the upgrade, and there is no redirect skill. The marketplace `ai-skills` becomes `qkit`; every plugin gets the prefix `q-`; the skill commands follow the plugin name.

| Old plugin | New plugin | New commands | Note |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Skill names unchanged |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Skill names unchanged |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` becomes **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` becomes **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Skill names unchanged |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Skill names unchanged |

A project on 2.1.0 to 2.2.1 still uses the longer names:

| 2.1–2.2 name | 2.3–2.4 name | 3.1.0 name |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | `/q-kb:search`, `/q-kb:update`, `/q-kb:request` |
| `kb:kb-engine` | `kb:index` | `/q-kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | `/q-flow:card`, `/q-flow:lead`, `/q-flow:team` |
| `writing-style:writing-style` | `writing-style:check` | `/q-write:edit` |
| `code:tool` | `code:script` | `/q-code:script` |

Three points that are easy to mix up:

1. `/q-write:report` is the skill for the wording and part order of a report. The skill that prints a report to PDF was `design:report` and is now `/q-design:print`.
2. The command `/writing-style:check translate` is gone. Use `/q-write:translate` to translate.
3. The keys that enable plugins in the settings files change from `<plugin>@ai-skills` to `q-<plugin>@qkit` (for example `kb@ai-skills` → `q-kb@qkit`). The install scripts change them for you.

A folder install keeps the 2.x skill folder names (`kb-search`, `flow-card`, `design-web`, `writing-style-check`); only `design-report` becomes `design-print`.

### KB data during an upgrade

Upgrading to 3.1.0 or 4.0.0 from 2.1.0–2.4.0, 3.0.1 or 3.1.0 changes no KB page and no index schema (the schema is 2 in every version from 2.1.0; 4.0.0 has a new engine, `q kb`, that reads the same index). You do not need `q kb migrate` or `q kb build`. For 4.0.0 you do need one `q kb update`, because the text format of the index changed.

| Data | On upgrade or on the way back |
|---|---|
| Pages in `kb/`, `.qkb/config.json` | Unchanged |
| `kb.config.json` | Upgrade: your values stay; a folder install may write the file again. Way back: if the upgrade wrote the file, it returns to the version before the upgrade, and a copy of your later changes is kept (see "Go back to the old version") |
| Relation proposals, review decisions, history (in `.qkb/cache/index.sqlite3`) | Unchanged |
| The rest of the index | Answers at once; 4.0.0 needs one `q kb update`; can be rebuilt from the KB pages |
| `.qkb/backups/`, `.qkb/proposals/` | Unchanged |

1. Before the upgrade, back up the index with the old version: `qkb backup` (from 4.0.0 on: `q kb backup`). The copy is in `.qkb/backups/`. Proposals and review decisions exist only in the index, so do not delete `index.sqlite3`.
2. Upgrade as in the section "To 4.0.0".
3. If the KB pages are in Vietnamese and `languages.kb_content` in `.qkb/config.json` is `en`, change it to `mixed`, because `en` turns off ranking by diacritics.
4. Run `q kb update` once. Before it `q kb status` says `STALE` with `text_format_old`; after it, it must say `CURRENT`.

**Back to the old version:** the KB pages and the index stay, including proposals with a confidence; the old version just does not show the confidence. If you added the key `page_frontmatter` to `.qkb/config.json`, remove it before you go back: 3.0.1 refuses unknown keys and stops with an error.

**Very old index (engine 2.0.0):** `q kb` stops and asks for `migrate`: run `q kb migrate`. It makes a backup, keeps proposals, review decisions and history, and rebuilds the rest. If it breaks half-way, the old index is put back.

**Uninstall of a folder install:** `q setup plugin kb --target <project> --uninstall` (dry run; add `--apply`) removes only the plugin's own files. KB pages, both settings files, the index and the backups stay.

### Breaking changes

- `[BREAKING]` **2.x names removed.** The alias marketplace `ai-skills`, the alias skills under the 2.x names and the `<plugin>@ai-skills` keys are gone. New names: see "Old and new names". A folder install keeps its folder names (`kb-search`, `flow-card` …).
- `[BREAKING]` **New zip names.** `qkit-v3.1.0.zip`, `qkit-v3.1.0-portable.zip`; plugin zips `q-<plugin>-v3.1.0.zip`. Scripts or documents that use `ai-skills-v….zip` must change.
- `[BREAKING]` **New state names.** See the table below this list. The install script renames the files of the project and rollback renames them back. Files in the user folder keep their name: 3.1.0 reads an old name while the new file does not exist. Your own tools that read the old names must change.
- `[BREAKING]` **New `q-kb` exit codes** for `related`, `path`, `impact`, `read`, `export --node`: 3 = the name fits several nodes (with up to 10 candidates), 4 = no node has it; both were 2. A script that tests for exactly 2 in these cases must also accept 3 and 4; a test for "not 0" needs no change.

| Old name | New name |
|---|---|
| `.claude/ai-skills.auto.json` (project and user folder) | `.claude/qkit.auto.json` |
| `.ai-skills.json` (project) | `.qkit.json` |
| `~/.claude/ai-skills/state/` | `~/.claude/qkit/state/` |
| Block marker `<!-- BEGIN ai-skills:<plugin> -->` in `CLAUDE.md` | `<!-- BEGIN qkit:<plugin> -->` |
| Reminder line prefix `[ai-skills]` | `[qkit]` |

The Go router `q.exe` is built again to read the new state names; its SHA-256 is in `SHA256SUMS.txt`.

## To 3.0.1

3.0.1 is the first version of Q Kit; 3.0.0 was not released, and 3.0.1 is not on the Releases page of GitHub (use 2.3.1 or 3.1.0 from there). This section is for people who have its zip. The sections "From 2.3.1 or 2.4.0 to 3.0.0" below apply to 3.0.1 (the new names are the same). Three ways up with a script, dry run first and `-Apply` after, with a rollback that restores the exact bytes: `tools/install/install-i3.ps1` in the zip `ai-skills-v3.0.1.zip`, guide `tools/install/README.md` (Vietnamese, English summary at the top).

| The machine has | Command (dry run; add `-Apply` to install) |
|---|---|
| No ai-skills | `pwsh -NoProfile -File tools\install\install-i3.ps1 -Target <project> -From fresh` |
| ai-skills 2.4.0 unzipped, declared in the project `.claude/settings.json` | `... -From 2.4.0` |
| ai-skills 2.3.1 in `.claude/ai-skills/v2.3.1` | `... -From 2.3.1` |

A 2.4.0 added with `claude plugin marketplace add` (not in `settings.json`): the script stops with exit 1; follow the steps below by hand.

**The Go router runs first (experimental; red proof 24/24), Python is the fallback.** The `q-core` zip ships `go/bin/q.exe` (Go 1.27.5; SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957` in `SHA256SUMS.txt`). On Windows the first hook checks the SHA-256 and `q.exe --selftest`; when both pass, `q.exe` answers the next hooks. A missing `q.exe`, an unknown SHA-256, a failing selftest or a failing run lets Python answer and blocks nothing. To turn Go off: `QKIT_ROUTER=python` or a file `go/bin/q.exe.off`. `hooks/hooks.json` needs no hand edit.

## From 2.3.1 or 2.4.0 to 3.0.0

Release 3.0.0 renames the whole set to **Q Kit** (it was ai-skills). The 18 older skills keep their content; the upgrade is a rename plus one new base plugin, `q-core`. The steps are the same from 2.3.1 and from 2.4.0. The sections from "Routes to 2.3" down keep the names of their time.

Marketplace `ai-skills` → `qkit`; every plugin gets the prefix `q-`. The rows come from `shared/rename-map.json` (`"since": "3.0.0"`).

| Old plugin | New plugin | New commands | Note |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | skill names unchanged |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | skill names unchanged |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` becomes **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` becomes **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | skill names unchanged |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | skill names unchanged |

Easy to mix up: `/q-write:report` is a **new** skill (wording and part order of a report), while the PDF report skill `design:report` is now `/q-design:print`; `/writing-style:check translate` is gone, use `/q-write:translate`; the `enabledPlugins` keys change from `<plugin>@ai-skills` to `q-<plugin>@qkit`. The old names stay in `rename-map.json` until 3.1.0. A plugin install shows only the new names at once. A folder install keeps the 2.x folder names (`kb-search`, `flow-card`, `design-web`, `writing-style-check`), only `design-report` becomes `design-print`; the map names the real folder in the key `folder`, with no redirect skill.

### Steps

1. Close the Claude Code sessions open in the project.
2. Unzip 3.0.0 into a **new** folder. Do not unzip over the folder of the old version: you need it if you go back.
3. Remove the old plugins, then the old marketplace: `claude plugin uninstall <plugin>@ai-skills` for each plugin in use, then `claude plugin marketplace remove ai-skills`. Run the second command only when every `@ai-skills` plugin is uninstalled: it also deletes the options and data of the plugins that are left. Do not keep `ai-skills` and `qkit` on together: each command would exist twice (for example `/kb:search` and `/q-kb:search`) and the reminder lines would print twice.
4. Add the new marketplace and install: `claude plugin marketplace add <3.0.0 folder>`, then `claude plugin install q-core@qkit` and `claude plugin install q-<plugin>@qkit` for each plugin you need.
5. If the project turns plugins on in the shared `.claude/settings.json`: change each key `<plugin>@ai-skills` to `q-<plugin>@qkit` (for example `kb@ai-skills` → `q-kb@qkit`).
6. Open a new session and type `/q-core:doctor` (read-only). No `FAIL` line means you are done.
7. Keep the old version's folder until you have used 3.0.0 for a few days without going back, then delete it.

From 3.0.1 a fresh install and the upgrade from 2.4.0 also work with the script (section "To 3.0.1"); all three ways and the rollback were checked on test folders.

New in 3.0.0:

| Group | What | Default |
|---|---|---|
| Documents, slides | `/q-design:deck`, `/q-write:present`, `/q-write:report`, `/q-review:doc` | on |
| Writing | `/q-write:translate`, `/q-write:mail`, `/q-write:glossary` | on |
| Base | `q-core`: `help`, `setup`, `doctor`, `status` | on, typed only |
| Skills that need outside tools | `/q-code:perf`, `:rust`, `:go`, `:port`; `/q-design:extract` | in an enabled plugin, typed only |
| Optional plugins | `q-lab`, `q-motion`, `q-video`, `q-research` | **off**, typed only |

The four optional plugins carry the tag `optional` in `marketplace.json` and run only after you install them: `claude plugin install q-video@qkit` (same for the others), then a new session. Tools they need: ffmpeg and Edge or Chrome (`q-video`), Node.js (`q-motion`), Node.js and playwright-cli (`/q-design:extract`), Rust or Go (`/q-code:rust`, `:go`, `:port`). PATH is never changed.

Optional parts:

- **Go router.** From 3.0.1 the Go router runs first with Python as the fallback (section "To 3.0.1"); do not point `hooks/hooks.json` at `q.exe` directly, that drops the fallback. With Go installed, rebuild `q.exe` with `go/build.ps1 -Go <go.exe>`; a build whose SHA-256 differs from the release lets Python answer. Measured on one heavily loaded machine (20 runs, median), the Go build answers 1.3–2.1 s per event sooner than the direct Python call; a relative figure only. The `router` step of doctor has one more line that says which router answers.
- **e5 model.** `q-kb` searches by keyword as before. The model multilingual-e5-small (268 MB) is not shipped and is off by default; placement and on / off are in `docs/semantic-model.en.md` of the plugin. `python setup/model_check.py --root <project>` prints one state line, `OFF`, `ABSENT`, `READY` or `BROKEN` (only `BROKEN` exits 1). A model that is absent or cannot run gives the keyword result.

PDF and frame capture (`deck`, `print`, `q-video`) use the Edge or Chrome installed on the machine; no browser is shipped. No browser, or one that prints nothing in headless mode: the command stops with exit code 3 and one line; open the HTML file in a browser and print to PDF by hand.

### Going back

1. Remove the new plugins: `claude plugin uninstall q-<plugin>@qkit` for each plugin (including `q-core`). A marketplace `qkit` without plugins has no effect and can stay.
2. Add the old version's unzipped folder again (2.3.1 or 2.4.0): `claude plugin marketplace add <old folder>`, then `claude plugin install <plugin>@ai-skills` for each plugin. If the old folder was deleted, unzip the old zip again.
3. If you changed keys in `.claude/settings.json` in step 5, change them back to `<plugin>@ai-skills`.
4. Open a new session. Files the skills made (reports, slides, glossaries) are not touched.

## From 2.3.x to 2.4.0

No skill is renamed. Plugin install: `claude plugin marketplace add <unzipped ai-skills-v2.4.0.zip folder>` (it changes the path of the name `ai-skills`), then `claude plugin update <plugin>@ai-skills` for each plugin in use, and a new session. Run `marketplace add` first: without it the CLI keeps the old path and the plugin stays at the old version. Folder install (`kb`, `flow`, `design`): run `python setup/install.py --target <project folder>` again (dry run), add `--apply` to write; then doctor. To go back, install the 2.3.1 zip the same way.

Check results that can differ: `report_check.py` rules H13–H17 may `FAIL` an HTML report made with 2.3.1 (fix it, or waive a tier-2 rule with a reason of at least 10 characters in `<meta name="report-check-waive">`; tier 1 is never waived; a missing meta block is only `CHECK`). Web gates have IDs and tiers; "Effects gate n" / "Landing gate n" stay as aliases until 2.5.0. Review and debug reports use the section "Not reviewed, with reason"; the old "NOT CHECKED" heading gives a `CHECK` for one version. `fact_check.py --mode summary` also checks file names and quotes.

## Routes to 2.3

Each older version has its own route; every route ends with doctor. The steps, how to go back and what each doctor line means are in Vietnamese in [`UPGRADING.md`](UPGRADING.md); this page holds the overview and the skill names that change in 2.3.

<!-- diagram made by diagram.py from h3-upgrade.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From your version to 2.3"
---
flowchart TD
    q{"Which version now?"}
    v1["Version 1 (q-… names)<br/>• migrate.py, dry run<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 folder copy<br/>• install.py --apply"]
    vplug["Installed as plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Done"])
    warn["WARN lines: UPGRADING.md § 6 (VI)"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"yes"| done
    ok -->|"no"| warn
```

The old → new names of version 1 are in `shared/rename-map.json`.

## Skill names that change in 2.3

From 2.3 the skill names are shorter and all have the form `<plugin>:<skill>`. The old names no longer work and no redirect skill is kept; doctor (the `rename` line) lists old names still in use in the project. The table comes from the `"since": "2.3.0"` rows of `shared/rename-map.json`; the folder column is the name in a folder install.

| Old name (2.0 to 2.2) | 2.3 name | Folder in a folder install |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | unchanged |
| `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | unchanged |
| `writing-style:writing-style` (the old Check mode) | `writing-style:check` (mode `audit`) | `writing-style` → `writing-style-check` |
| `code:tool` | `code:script` | none (plugin install only) |
