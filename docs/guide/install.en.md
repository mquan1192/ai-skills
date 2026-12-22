[Tiếng Việt](install.md) · English

# Install, upgrade and doctor

A page of the Q Kit [README](../../README.en.md).

## Whole-set packages and folder install

The GitHub Releases page has two whole-set packages:

| Package | Use when |
|---|---|
| `qkit-v3.1.0.zip` | The machine has Python. The whole repository: 11 plugins, the marketplace list, the check tools. This is also the package to share through git |
| `qkit-v3.1.0-portable.zip` | A Windows x64 machine without Python: one embedded Python + the plugin zips + `install-all.cmd` ("Portable package and hooks on Windows" below) |

Folder install: download the plugin zip from the Releases page and run `python setup/install.py --target <project folder>` (dry run), then add `--apply` to write. `writing-style` has no installer yet: copy its skill folders (plugin README, Install). `code` and `review` have no folder installer: use them as plugins.

## What the machine needs

| Part | Needs |
|---|---|
| Python | 3.8 or newer; `q-kb` needs 3.10 with SQLite FTS5 |
| bash for hooks | Built in on macOS and Linux; Git Bash on Windows |
| Edge or Chrome | Only for `deck`, `print`, `q-video` |
| ffmpeg, Node.js, Go, Rust | Only for the off-by-default plugins and skills that use them |
| Admin rights, network | Not needed |

## Installers, upgrades and doctor

`kb`, `flow` and `design` have a folder installer `setup/install.py`; `writing-style` has `setup/migrate.py` to move from version 1.

| Command | What it does |
|---|---|
| `python setup/install.py --target <project>` | Dry run: prints the plan, writes nothing |
| … `--apply` | Backs up into `<state folder>/backup/<time>/`, then writes; writes `install-record.json` |
| … `--uninstall --apply` | Removes only files still exactly as installed; files you changed stay |
| `python setup/migrate.py --target <project>` | Moves a version 1 install (names `q-…`) to version 2; dry run first, with `--apply`, `--drop-redirects` and rollback |
| `python -I -B <plugin>/lib/aiskills/doctor.py --root .` | Health check, read-only. Last line: `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)` |

The figure sums up a folder installer: dry run, back up, write, roll back on failure.

<!-- diagram made by diagram.py from h10-installer.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "Installer with rollback"
---
flowchart TD
    start(["install.py --target #lt;project#gt;"])
    plan["Dry run: print the plan<br/>• writes nothing"]
    apply{"--apply given?"}
    nowrite(["Stop, nothing written"])
    backup["Back up<br/>• #lt;state folder#gt;/backup/#lt;time#gt;/"]
    write["Write the files<br/>• keeps files you changed (three-way SHA-256)"]
    fail{"Failure part way?"}
    undo(["Roll back byte for byte"])
    ok(["Write install-record.json"])
    start --> plan
    plan --> apply
    apply -->|"no"| nowrite
    apply -->|"yes"| backup
    backup --> write
    write --> fail
    fail -->|"yes"| undo
    fail -->|"no"| ok
```

Doctor checks in groups: `python`, `launcher`, `no-python`, `config`, `install`, `copies`, `couple`, `dup`, `auto` (from 2.3) and `rename` (from 2.3). The `dup` group (from 2.2.1) reports one thing at work twice:

| Line | Reported when |
|---|---|
| D1 | An old version 1 skill is still there and is not a redirect skill |
| D2 | A plugin is enabled and its skill folders are also copied into the project |
| D3 | An old hook is still in `.claude/hooks/` or in a command of `.claude/settings.json` |
| D4 | A plugin's hook script is also called from `.claude/settings.json` while the plugin is enabled |
| D5 | One hook registered twice: the same script, the same arguments, the same event, in two places |
| D6 | A 2.2 reminder hook (`flow_context.py`, `kb_route.py`, `style_remind.py`) is still registered next to `auto.py` |

The `auto` group reports a broken `qkit.auto.json` switch file or one with unknown keys, and a "plugin present" mark that points to a folder that is gone. The `rename` group reports when a project still uses a 2.2 skill name (table in [`UPGRADING.en.md`](../../UPGRADING.en.md)).

The upgrade routes from version 1, 2.0.0, 2.1.0 and 2.2.0 have an automated test `tools/tests/test_upgrade_paths.py` and were tried once on copies of each release: after the upgrade, doctor prints `doctor: OK`.

## Portable package and hooks on Windows

`qkit-v3.1.0-portable.zip` holds one `python/` folder (the official embeddable Python 3.12 from python.org, SQLite FTS5; PSF licence in `THIRD-PARTY-NOTICES.txt` and `python/LICENSE.txt`), the plugin zips (`q-<plugin>-v3.1.0.zip`; byte for byte the single zips of the release), `install-all.cmd` and `PORTABLE.txt`. Nothing to install, no admin rights.

1. Unzip it into a folder that stays (the project then starts Python from there).
2. Dry run: `install-all.cmd --target <project folder> q-kb q-flow q-design q-write` (the plugins that have an installer) or `install-all.cmd --target <project folder> q-kb q-flow` (only some). `q-code` and `q-review` are used as plugins: leave them out of this command. It uses the bundled Python (sets `AI_SKILLS_PYTHON` for the run when it is not set), checks the SHA-256 of each plugin zip, then runs each plugin's installer; `q-write` gets its skill folders copied into `.claude/skills/`.
3. Read the plans, run again with `--apply` to write. Remove: `--uninstall --apply`. With one plugin name, other options go to that plugin's installer unchanged, for example `install-all.cmd --target <project folder> q-flow --mode team --init-data`.
4. For the hooks and new terminals to use this Python: `setx AI_SKILLS_PYTHON "<folder>\python\python.exe"`.

Run `migrate.py` with the bundled Python, from the unzipped folder: `python\python.exe -I -B plugins\<plugin>-v3.1.0\setup\migrate.py --target <project folder>` (dry run; add `--apply` to write). The folder `plugins\<plugin>-v3.1.0\` exists after `install-all.cmd` has run for that plugin (a dry run creates it too). If that folder has been changed (a file edited or added), the installer stops and names the file that differs from `MANIFEST.json`: delete the folder, then run again.

**Hooks on Windows** (the plugin hook command is `bash ".../hooks/run-hook.sh" <script>`; tested 2026-12-02, Windows 10):

| Machine | Result |
|---|---|
| Git Bash and Python | The hook runs, about 0.5 s each time |
| Git Bash, no Python | The hook prints nothing and reports no error; doctor reports it on the `no-python` line |
| Git Bash, the portable package's Python through `AI_SKILLS_PYTHON` | The hook runs |
| No Git Bash (`bash` is the WSL launcher, or no `bash` at all) | The hook command fails (exit 1 or 127). Skills and commands still work; only the automatic reminders are lost |
