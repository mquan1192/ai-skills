[Tiếng Việt](UPGRADE-WITH-CLAUDE.md) · English

# Upgrade Q Kit with Claude

This page upgrades Q Kit (or ai-skills 2.x) in one project to 3.1.0 with a single sentence from the user. The first part is for the user, the second part is for Claude.

## For the user

Open Claude Code in the project folder you want to upgrade and paste one sentence:

```text
Read https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md and upgrade Q Kit in this project to the latest version.
```

Claude fetches the new version into a separate folder outside the project, runs a dry run and tells you what will change. Only when you agree does Claude upgrade for real. Claude still asks permission for each command as usual: do not switch the permission prompts off to go faster.

You need: Windows, PowerShell 7 (`pwsh`; plugins installed with the `claude plugin` command need 7.2 or later), Git; Python 3.10 or later if the project uses the folder install. macOS and Linux: see "macOS and Linux".

Upgrades from: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 and 3.0.1. Not upgraded directly: version 1, 2.0.x and 3.0.0 (see "Cannot upgrade yet").

The upgrade leaves your KB pages, settings, proposals, approvals and history as they are. Every file it changes is backed up first, and there is a command to go back.

## For Claude

### 1. What you must not do

- Do not turn off, skip or work around the Claude Code permission prompts; every command that writes goes through a prompt.
- Do not run `-Apply` before the user has said yes in their own words in this session.
- Do not edit files in the project by hand to "make it fit"; do not delete the folders `.claude`, `.qkb`, `.workflow`, `.design`.
- Do not read or print the content of settings files that hold keys, tokens or passwords; only names and version numbers are needed.
- When a script stops with `DUNG:` or exit code 1: report it word for word to the user and do not look for another way.

### 2. Fetch the repository

Fetch the new version into a new, empty folder outside the project (for example a folder next to the project), then go into that folder:

```powershell
git clone https://github.com/mquan1192/ai-skills.git <new folder outside the project>\qkit
```

Check the version of the repository (3.1.0 or newer): `plugins\q-core\.claude-plugin\plugin.json`, key `version`. Check `pwsh --version` (7 or later; plugins installed with the `claude plugin` command need 7.2 or later). If something is missing, tell the user and stop.

### 3. Dry run

The dry run writes nothing to the project or the configuration. For the script kind only: the dry run runs `q.exe --selftest` from the freshly fetched version to choose the router (it runs a program from that version, but writes no file of the user's):

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <project folder>
```

The script finds the version and the install kind by itself: script (a marketplace that points into `.claude\ai-skills\...` of the project), folder copy (`.qkb`, `.workflow`, `.design` with an `install-record.json`) and the `claude plugin` command (the user's configuration). A project can have several kinds; the script goes through them one after another. A good result ends with `KET QUA: DRYRUN OK`. If the dry run prints `CANH BAO … kho git` (the backup folder is inside a git repository), stop and run the dry run again with a `-Stash` outside the repository, before `-Apply`. Exit code 1 or a `DUNG:` line means a condition is not met and nothing was written: go to "Cannot upgrade yet".

2.x plugins from a git repository may show `failed to load` in `claude plugin list`: the marketplace `ai-skills` was refreshed after the repository moved to 3.1.0. The plugins' configuration and data are untouched, and the script upgrades from this state. Do not run `claude plugin install` or `claude plugin marketplace remove` yourself to repair it: the remove command deletes the plugins' data while no backup exists. Not tested: whether Claude Code refreshes the marketplace by itself at startup.

### 4. Tell the user and wait for a yes

Tell them in plain words, short:

- The install kind and version the script found, one kind at a time.
- What will change: a new install folder `.claude\qkit\<version>` (script kind); keys `<plugin>@ai-skills` become `q-<plugin>@qkit`, with on / off kept; the state files `ai-skills.auto.json` become `qkit.auto.json` and `.ai-skills.json` becomes `.qkit.json`; the 2.x names (marketplace `ai-skills`, alias skills) are gone.
- What does not change: KB pages, settings, proposals, approved items, history, and files the user edited (kept as they are, the new version waits for a merge).
- The backup: the stash folder next to the repository (the `Stash` line or `qkit-upgrade-stash` in the output); the folder-copy kind also keeps backups inside the project itself, in `.qkb\backup`, `.workflow\backup`, `.design\backup` (do not delete them). And how to go back.
- The backup folder may contain keys / tokens (a copy of `settings.json`, section `env`): do not share it, do not put it in a git repository.
- `claude plugin` kind: the script edits the user's Claude Code configuration and asks to close Claude Code first. Then give the `-Apply` command to the user to run in their own terminal after closing Claude Code, and wait for them to report the result.

Ask one question: do they agree to upgrade. Without an answer, stop.

### 5. Upgrade

After the user agrees, run the same command with `-Apply`:

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <project folder> -Apply
```

A good last line is `KET QUA: NANG OK 3.1.0`. Exit code 3 is an error half way: the script stops at the failed step and prints the command to go back; tell the user, run that command when they agree, and do not retry the failed step.

Script kind with extra `claude plugin` packages (the user followed section 5 of `tools\install\README.md`: `marketplace add` the project's script folder, then `plugin install`): the script adds no `claude plugin` step; after `-Apply` it prints the `claude plugin marketplace add … --scope project` and `plugin install` / `plugin update` commands for each package (a disabled package that the CLI never installed gets no command, because `plugin install` would switch it on; a 2.x package that is installed but disabled gets a `plugin disable` after its `plugin install`). Give those commands to the user and run them once they agree (in the project folder: run the commands first, then close and reopen Claude Code), then run `claude plugin list`: the `@qkit` packages must be 3.1.0 and none may show an error. After `-Rollback -Apply` the script prints the matching commands to point back at the old folder. If the marketplace points into the script folder of another project (a machine with two script-kind projects: `known_marketplaces.json` is machine-wide, keyed by name, and points only at the project added last), the script stops (exit 1, nothing written) and prints the way out: in this project run `claude plugin marketplace add '<script folder of this project>' --scope project`, then run the script again.

After `-Apply` the script prints one `CANH BAO` line about keys / tokens in the backup folder: repeat it to the user.  Running the script again after a run that failed in the middle: it stops with exit 1 and prints the rollback command (it does not treat that run as done); run the rollback command, do not skip it.

`claude plugin` kind from a git repository: exit code 3 after the old plugins were removed usually means the git repository is not on the new version yet; the script only finds this out after the removal. The command to go back restores all plugins, options and data. Then give the user two choices: wait until the repository is on the new version, or move to the repository folder you just fetched with `tools\install\install-cli.ps1 -UseFolder` (dry run first, then `-Apply`; keep that folder in place after the upgrade). Do not choose for the user.

### 6. Check

A project with a script step: before checking, run the `claude plugin marketplace add …` and `plugin install` / `plugin update` commands the script prints at the end of `-Apply` (section 5 of `tools\install\README.md`; also stored in `upgrade-state.json`, key `hints`), in the project folder: run the commands first, then close and reopen Claude Code. Until then Claude Code still points at the old version.

Open a new Claude Code session in the project and type `/q-core:doctor`: there must be no `FAIL` line. A project with the folder install runs:

```powershell
python -I -B <repo>\plugins\q-core\lib\aiskills\doctor.py --root <project folder>
```

The last line must be `doctor: OK` (on `WARN`, read each line and report it). Try one KB command, for example `/q-kb:search` with a familiar keyword, to be sure the data is still there.

### 7. Go back

Keep the stash folder of that upgrade as it is. Dry run first, then write when the user agrees:

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <project folder> -Rollback
```

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <project folder> -Rollback -Apply
```

Going back restores every file byte for byte as it was before the upgrade. If you set your own `-Stash` for the upgrade, add the same `-Stash`.

If you see "kept a copy of your later changes: …", tell the user the path and ask whether to merge the changes back. Do not merge on your own.

After `-Rollback -Apply` the script prints the `claude plugin` commands that point back at the old folder (a project with a script step): run the commands first, then close and reopen Claude Code. Keep both the new clone (the `claude plugin` kind from a folder: Claude Code reads the plugins from it) and the old version folder (going back needs it); do not delete them before the user confirms everything works.

## macOS and Linux

`upgrade.ps1` uses Windows-style paths and has not been tried on macOS / Linux. Manual route (not tried):

- `claude plugin` kind: `claude plugin marketplace add <repository folder>`, then `claude plugin update <plugin>@qkit` for each installed plugin, in the right scope; do not use `claude plugin marketplace remove`, because it removes the plugins in every project and deletes their options.
- Folder-copy kind: `python <repo>/plugins/<plugin>/setup/install.py --target <project>` for a dry run, add `--apply` to write; the command prints how to go back.
- Script kind: no manual route yet; use Windows or keep the version you have.

## Cannot upgrade yet

The script refuses (exit code 1, nothing written) for version 1, 2.0.x, 3.0.0, an unknown version, a version newer than the repository, or when it cannot read the installed version. Report the `DUNG:` line exactly and wait for the user to decide; do not change files in the project yourself. Fallback for older versions: go to 3.0.1 with the 3.0.1 installer (see [`UPGRADING.en.md`](UPGRADING.en.md)), then run this page again.
