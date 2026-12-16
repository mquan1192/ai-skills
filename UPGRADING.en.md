[Tiếng Việt](UPGRADING.md) · English

# Upgrading Q Kit (formerly ai-skills)

## To 3.1.0

You can upgrade straight to 3.1.0 from ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1 and 2.4.0 and from Q Kit 3.0.1; a machine with nothing installed gets a fresh install. No 3.0.1 install in between is needed. There are two ways: give Claude one git link, or run `upgrade.ps1` yourself. Both do a dry run first, back up before writing and have a command to go back.

After the upgrade only the new names exist: the 2.x names no longer work (see "Old and new names"). 3.1.0 has four breaking changes, listed at the end of this section.

### Way 1: give Claude one git link

1. Open a Claude Code session in the project.
2. Paste this sentence (the same sentence as on the page `UPGRADE-WITH-CLAUDE.md` at the root of the Q Kit repository):

   ```text
   Read https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md and upgrade Q Kit in this project to the latest version.
   ```
3. Claude gets the new version into a separate folder outside the project, does a dry run and tells you what will change. Nothing is written at this step.
4. When you agree, Claude upgrades. For plugins installed with `claude plugin`, Claude gives you the `-Apply` command: close Claude Code, then run that command yourself in a terminal.
5. A project installed by script: run the `claude plugin` commands Claude gives you, so that Claude Code picks up the new version (see "Let Claude Code pick up the new version").
6. Open a new session and follow "Check that it worked".

### Way 2: run `upgrade.ps1` yourself

The script finds the version in use and how it was installed, then calls the right install script. In the Q Kit 3.1.0 folder, replace `PROJECT_DIR` with the path of the project folder.

1. Run the dry run (writes nothing):

   ```powershell
   pwsh -NoProfile -File tools\install\upgrade.ps1 -Target 'PROJECT_DIR'
   ```

   The last line must start with `KET QUA: DRYRUN OK`; the lines before it say what will change. If a line `CANH BAO` names a file you changed in the old version's folder: that file is not overwritten; note it and merge it yourself later.
2. Upgrade:

   ```powershell
   pwsh -NoProfile -File tools\install\upgrade.ps1 -Target 'PROJECT_DIR' -Apply
   ```

   The last line must start with `KET QUA: NANG OK 3.1.0`; it also gives the rollback command.
3. A project installed by script: follow "Let Claude Code pick up the new version" right below these steps.
4. Open a new Claude Code session in the project, then follow "Check that it worked".

**Let Claude Code pick up the new version (script installs only).** The script copies the plugins and changes `settings.json`, but does not run `claude plugin` commands itself. If `upgrade.ps1` prints a list of `claude plugin` commands just before the line `KET QUA: NANG OK`, run exactly those. If it prints none, run these in the project folder:

```powershell
claude plugin marketplace add 'PROJECT_DIR\.claude\qkit\v3.1.0' --scope project
```

Then, for each enabled plugin, run one of the two commands:

- Upgrade from 3.0.1: `claude plugin update <plugin>@qkit --scope project`
- Upgrade from 2.x or a fresh install: `claude plugin install <plugin>@qkit --scope project`, `q-core` included

Do not use `claude plugin marketplace remove`: it removes the plugins in every project and deletes their options and data.

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | Done, or the dry run passed | Go to the next step |
| 1 | A condition is not met; nothing was written | Read the `DUNG` line |
| 3 | Failure half-way | Run the rollback command the script prints |

A project with several kinds of install at once: the script handles them one after another. If one fails, the script stops there and prints the rollback command.

Four things to know before you add `-Apply`:

- **A project without Q Kit:** add `-Fresh` for a fresh install. Without `-Fresh` the script stops with exit code 1.
- **Backup folder:** the default is `qkit-upgrade-stash` next to the Q Kit 3.1.0 folder (subfolders `i3\`, `cli\`), outside the project. A folder install keeps its copies inside the project (see "Before you start"). Each `-Apply` needs a backup folder that does not exist yet; if it exists, the script stops with exit code 1. Then roll back the earlier upgrade with `-Rollback -Apply`, or add `-Stash <new folder outside the project>`.
- **Plugins installed with `claude plugin`:** the dry run works as usual, but `-Apply` changes the Claude Code configuration. Close Claude Code first, then run the `-Apply` command yourself in a terminal.
- **2.x plugins from a git repository, marketplace already refreshed:** once the git repository is on 3.1.0, the command `claude plugin marketplace update ai-skills` makes the 2.x plugins show `failed to load` in `claude plugin list`, and the 2.x skills stop working. The plugins' configuration and data are untouched. Run `upgrade.ps1` as above: the script upgrades from this state, also when you have already installed `q-core@ai-skills`. Not tested: whether Claude Code refreshes the marketplace by itself at startup.

### Your version and the script that runs

| Your project has | Install script |
|---|---|
| No ai-skills and no Q Kit | `install-i3.ps1 -From fresh`; with `upgrade.ps1` you must add `-Fresh` |
| Q Kit 3.0.1 installed by script | `install-i3.ps1 -From 3.0.1` |
| ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1 or 2.4.0 installed by script: the marketplace `ai-skills` in the project `.claude/settings.json` points at a folder (an unpacked zip, or `.claude/ai-skills/v2.3.1`) | `install-i3.ps1 -From <version>` |
| `@qkit` 3.0.1 or `@ai-skills` 2.x plugins added with `claude plugin marketplace add` (folder or git marketplace) | `install-cli.ps1` |
| ai-skills 2.1.0 to 2.4.0 as a folder install | `plugins/<plugin>/setup/install.py` |
| Version 1, 2.0.x or 3.0.0 | No straight upgrade: the script stops with exit code 1 and writes nothing. Move to 3.0.1 first ("To 3.0.1"), then follow this section again |

`upgrade.ps1` picks the row by itself; so does `install-i3.ps1 -From auto` (the default). The version 1 migrate code is still in the 3.1.0 packages and goes in 3.2.0.

### Before you start

- A Windows machine with PowerShell 7 (`pwsh`); way 1 also needs Git; a folder install needs Python 3.10 or later. For plugins installed with `claude plugin`, you need PowerShell 7.2 or later (check with `pwsh --version`), and the `claude` command must run in PowerShell; without it the script stops and prints the steps by hand. macOS and Linux: the commands by hand are in `UPGRADE-WITH-CLAUDE.md`; they have not been tried.
- Close every Claude Code session open in the project (way 1: keep only the session that upgrades). Plugins installed with `claude plugin`: close Claude Code completely before you run `-Apply`.
- The Q Kit 3.1.0 folder is a **new** folder: clone the repository, or unpack `qkit-v3.1.0.zip`. Never put it over the old version's folder.
- No backup of the installed files by hand is needed: the scripts back up every file before writing. Script installs and `claude plugin` installs: `upgrade.ps1` uses `qkit-upgrade-stash` next to the Q Kit 3.1.0 folder. Folder installs: the copies are inside the project, in `.qkb\backup\<stamp>\`, `.workflow\backup\<stamp>\` or `.design\backup\<stamp>\`; do not delete these folders while you may still want to go back. When you run one script yourself, `install-i3.ps1` uses `qkit-i3-stash` next to the Q Kit 3.1.0 folder and `install-cli.ps1` uses `qkit-cli-stash` in the Claude Code configuration folder. The backup can hold keys or tokens from your `settings.json`: do not share those folders and do not put them in git.
- A project with a KB: run `qkb backup` first (see "KB data during an upgrade").

### Run one script yourself

For when you want to choose the kind of install instead of using `upgrade.ps1`. Each command below is a dry run; add `-Apply` (`install.py`: `--apply`) to write.

**Script install (`install-i3.ps1`)**

```powershell
pwsh -NoProfile -File tools\install\install-i3.ps1 -Target 'PROJECT_DIR'
```

The last line of the dry run must be `KET QUA: DRYRUN OK`. On install, the script puts 3.1.0 in `.claude\qkit\v3.1.0`, leaves the old version's folder in place, keeps the enabled plugins and the router choice (`go/bin/q.exe.off` stays) and renames the `ai-skills.*` state files to `qkit` (see "Breaking changes"). Then let Claude Code pick up the new folder: follow section 5 of `tools\install\README.md`.

**`claude plugin` install (`install-cli.ps1`)**

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1
```

The script runs the `claude plugin` commands for you, in every project that uses a `@qkit` or `@ai-skills` plugin. Each key `<plugin>@ai-skills` becomes `q-<plugin>@qkit`; an enabled plugin stays enabled and a disabled one stays disabled. The CLI command that removes a marketplace deletes the plugin's options and data, so the script backs up both first and puts them back after the install.

A git marketplace: the script keeps that git repository and takes the new version from it, so the repository must already be on 3.1.0. The script only finds out that the repository is not on the new version after it has removed the old plugins: it then stops with exit code 3 and prints the rollback command. Rollback puts back all plugins, options and data, and does not need the `claude` command.

To move from the git repository to the Q Kit 3.1.0 folder, add `-UseFolder`:

```powershell
pwsh -NoProfile -File tools\install\install-cli.ps1 -UseFolder
```

Then keep the Q Kit 3.1.0 folder in place, because Claude Code reads the plugins from it. A marketplace pinned to a branch or tag also needs `-UseFolder`; without it the script stops with exit code 1. `upgrade.ps1` does not have this parameter.

**Folder install (`install.py`)**

```
python plugins/<plugin>/setup/install.py --target PROJECT_DIR
```

Run it for each plugin installed this way (for example `q-kb`).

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

Upgrading to 3.1.0 from 2.1.0–2.4.0 or from 3.0.1 changes no KB page and no index schema (the schema is 2 in every version from 2.1.0). You do not need `qkb migrate` or `qkb build`.

| Data | On upgrade or on the way back |
|---|---|
| Pages in `kb/`, `.qkb/config.json` | Unchanged |
| `kb.config.json` | Upgrade: your values stay; a folder install may write the file again. Way back: if the upgrade wrote the file, it returns to the version before the upgrade, and a copy of your later changes is kept (see "Go back to the old version") |
| Relation proposals, review decisions, history (in `.qkb/cache/index.sqlite3`) | Unchanged |
| The rest of the index | Usable at once; can be rebuilt from the KB pages |
| `.qkb/backups/`, `.qkb/proposals/` | Unchanged |

1. Before the upgrade, back up the index: `qkb backup`. The copy is in `.qkb/backups/`. Proposals and review decisions exist only in the index, so do not delete `index.sqlite3`.
2. Upgrade with way 1 or way 2 above.
3. Run `qkb status`: it must say `CURRENT` if it said `CURRENT` before the upgrade.

**Back to the old version:** the KB pages and the index stay, including proposals with a confidence; the old version just does not show the confidence. If you added the key `page_frontmatter` to `.qkb/config.json`, remove it before you go back: 3.0.1 refuses unknown keys and stops with an error.

**Very old index (engine 2.0.0):** `qkb` stops and asks for `qkb migrate`. It makes a backup, keeps proposals, review decisions and history, and rebuilds the rest. If it breaks half-way, the old index is put back.

**Uninstall:** `setup/install.py --uninstall` removes only the plugin's own files. KB pages, both settings files, the index and the backups stay.

### Check that it worked

- Type `/q-core:doctor`: no `FAIL` line. The `router` line says whether Go or Python answers.
- `claude plugin list` shows only `q-*@qkit` plugins at 3.1.0, no `@ai-skills`.
- Type any prompt: each reminder line is printed once and starts with `[qkit]`.

### Go back to the old version

The rollback command returns the project to the version it had before the upgrade (2.x or 3.0.1). Do the dry run first, then add `-Apply`:

```powershell
pwsh -NoProfile -File tools\install\upgrade.ps1 -Target 'PROJECT_DIR' -Rollback
```

If the script printed a rollback command (after an install, or on a failure half-way): use exactly that command, because it already names the backup folder (`-Stash`).

Keep the backup folder of the upgrade as it is: the rollback must use that same folder. If you set your own `-Stash` for the upgrade, add the same `-Stash` to the rollback command; if you did not, both commands use the same default folder.

If you installed with one script yourself, use that script's command:

| Installed with | Rollback command (add `-Apply` to write) |
|---|---|
| `install-i3.ps1` | `pwsh -NoProfile -File tools\install\rollback-i3.ps1 -Target 'PROJECT_DIR'` |
| `install-cli.ps1` | `pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback` |

Rollback gives back `settings.json` byte for byte, renames the state files back to `ai-skills.*` and moves the 3.1.0 folder into the backup folder (nothing is deleted). Script installs: then let Claude Code pick up the old version again. `upgrade.ps1 -Rollback -Apply` prints the `claude plugin` commands to run; if it prints none, or if you used `rollback-i3.ps1`, run `claude plugin marketplace add` and `claude plugin update` again with the old version's folder (section 5 of `tools\install\README.md`).

For a folder install: a file you changed after the upgrade also goes back to the old version, but your changed version is kept in `<state folder>/backup/<stamp>/changed-after/` and the script prints each path. Copy your changes back from there if you need them. The dry run only prints the command it would run; it does not list these files.

For plugins installed with `claude plugin` and upgraded from 2.x or from a git repository: if you enabled or disabled Q Kit plugins or changed plugin options (`pluginConfigs`) after the upgrade, those entries go back to their values from before the upgrade. The script gives a general warning but keeps no copy of the new values; write them down before you go back if you need them.

### Known problems

| You see | Cause | Fix |
|---|---|---|
| `DUNG: ...`, exit code 1, advice to move to 3.0.1 | The project is on version 1, 2.0.x or 3.0.0 | Move to 3.0.1 first, then run again |
| `DUNG: khong thay Q Kit ...`, exit code 1 | The project has no Q Kit and the command has no `-Fresh` | Add `-Fresh` for a fresh install |
| `DUNG: stash da co ...`, exit code 1 | The backup folder of an earlier upgrade is still there | Roll back the earlier upgrade with `-Rollback -Apply`, or add `-Stash <new folder outside the project>` |
| `DUNG: lan nang truoc o -Stash ... chua xong (loi giua chung) ...` or `DUNG: lan nang truoc dung giua chung ...`, exit code 1 | The last upgrade stopped halfway and was not rolled back | Run the rollback command the script prints, then upgrade again |
| `DUNG: khong sua duoc file nay vi JSON khong chuan ...`, exit code 1 | A settings file has `//` comments or a trailing comma | Make it valid JSON, then run again |
| `DUNG: ...`, exit code 1, other | Unknown version, or the marketplace points somewhere else | Read the `DUNG` line; nothing was written |
| Exit code 3 | Failure half-way | Run the rollback command the script prints |
| Exit code 3 after the old plugins were removed (plugins installed with `claude plugin` from a git repository) | The git repository is not on 3.1.0 yet | Run the rollback command the script prints. Then wait until the repository is on 3.1.0, or run `install-cli.ps1 -UseFolder` |
| `claude plugin list` shows 2.x plugins as `failed to load` | The marketplace `ai-skills` (git repository) was refreshed after the repository moved to 3.1.0 | Run `upgrade.ps1`; the plugins' configuration and data are untouched |
| Doctor `WARN`: `@ai-skills` and `@qkit` both enabled | A 2.x plugin is still enabled in the Claude Code configuration | Set each `@ai-skills` key doctor lists to `false`, in the file it names; leave the `@qkit` keys as they are. `upgrade.ps1` does not settle this case by itself when the project is already on 3.1.0 or holds two versions: it has nothing to do, or it stops. Do not remove a marketplace by hand: that deletes the options and data of its plugins in every project |
| A 2.x command (for example `/kb:search`) is gone | The 2.x names were removed in 3.1.0 | Use the new name (see "Old and new names") |
| Your own script cannot find `ai-skills-v….zip` | The zip was renamed | Use `qkit-v3.1.0.zip` |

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

3.0.1 is the first release of Q Kit; 3.0.0 was not released. The sections "From 2.3.1 or 2.4.0 to 3.0.0" below apply to 3.0.1 (the new names are the same). Three ways up with a script, dry run first and `-Apply` after, with a rollback that restores the exact bytes: `tools/install/install-i3.ps1` in the zip `ai-skills-v3.0.1.zip`, guide `tools/install/README.md` (Vietnamese, English summary at the top).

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
