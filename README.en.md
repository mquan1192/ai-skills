[Tiếng Việt](README.md) · English

# ai-skills: six Claude Code plugins that work alone or together

Version 2.2.0 · Apache License 2.0 · GitHub repository: `mquan1192/ai-skills`

## Part 1. In short (for everyone)

### What the plugins do

| Plugin | What it does |
|---|---|
| `kb` | Answers project questions from a knowledge base (KB), always with sources; keeps the KB in line with the source documents. |
| `flow` | Splits work into cards with a scope, automatic checks, review and a controlled release. |
| `writing-style` | Writes and translates Vietnamese, English and Japanese in one clear, short style; summarizes and compares documents and writes meeting minutes (`/writing-style:digest`). |
| `design` | Design skills: `web` designs, audits and polishes web user interfaces (`/design:web`); `report` designs, exports to PDF and checks printed reports (`/design:report`); `chart` draws charts from CSV / Excel files (`/design:chart`); `diagram` draws diagrams as SVG, draw.io or Mermaid (`/design:diagram`). |
| `review` | Read-only review with severity and a fix for each finding: `design` reviews design documents (`/review:design`); `code` reviews one code change against the project rules and the card / ticket requirements (`/review:code`). |
| `code` | Discipline when working on code: `debug` finds a cause with evidence (`/code:debug`), `change` makes a small checked change (`/code:change`), `tool` builds a script for a repeated task (`/code:tool`). |

Each plugin runs on its own (`solo` mode, the default). Install several and they use each other where it helps; nothing requires it.

### Install in 2 steps

1. Unzip `ai-skills-v2.2.0.zip` into a fixed folder, then in Claude Code type: `/plugin marketplace add <that folder>` (from GitHub: `/plugin marketplace add mquan1192/ai-skills`)
2. Install the plugin you need, for example: `/plugin install writing-style@ai-skills`

The GitHub Releases page has two whole-set packages:

| Package | Use when |
|---|---|
| `ai-skills-v2.2.0.zip` | The machine has Python (table "Requirements"). The whole repository: 6 plugins, the marketplace list, the check tools. This is also the package to share through git |
| `ai-skills-v2.2.0-portable.zip` | A Windows x64 machine without Python: one embedded Python + the 6 plugin zips + `install-all.cmd` (below) |

No plugin support on your machine: download the plugin zip from the Releases page and run `python setup/install.py --target <project folder>` (dry run), then add `--apply` to write. `writing-style` has no installer yet: copy its skill folders (plugin README, Install). `code` and `review` have no folder installer: use them as plugins.

### Requirements

| Part | Needs |
|---|---|
| Python | 3.8 or later for the hooks, the installers and the scripts of `flow`, `writing-style`, `design`, `review` and `code`; `kb` needs 3.10 or later with SQLite FTS5. A Windows x64 machine without Python: use `ai-skills-v2.2.0-portable.zip` (below) |
| bash (for the hooks) | macOS, Linux: built in. Windows: Git for Windows (Git Bash) |
| PowerShell | Not needed (from 2.1) |
| Admin rights, network | Not needed |

**The portable package (Windows x64):** `ai-skills-v<version>-portable.zip` holds one `python/` folder (the official embeddable Python 3.12 from python.org, SQLite FTS5; PSF licence in `THIRD-PARTY-NOTICES.txt` and `python/LICENSE.txt`), the 6 plugin zips (`code`, `design`, `flow`, `kb`, `review`, `writing-style`; byte for byte the single zips of the release), `install-all.cmd` and `PORTABLE.txt`. Nothing to install, no admin rights.

1. Unzip it into a folder that stays (the project then starts Python from there).
2. Dry run: `install-all.cmd --target <project folder> kb flow design writing-style` (the plugins that have an installer) or `install-all.cmd --target <project folder> kb flow` (only some). `code` and `review` have no folder installer: use them as plugins and leave them out of this command. It uses the bundled Python (sets `AI_SKILLS_PYTHON` for the run when it is not set), checks the SHA-256 of each plugin zip, then runs each plugin's installer; `writing-style` gets its skill folders copied into `.claude/skills/`.
3. Read the plans, run again with `--apply` to write. Remove: `--uninstall --apply`. With one plugin name, other options go to that plugin's installer unchanged, for example `install-all.cmd --target <project folder> flow --mode team --init-data`.
4. For the hooks and new terminals to use this Python: `setx AI_SKILLS_PYTHON "<folder>\python\python.exe"`.

The portable package replaces the zips `<plugin>-v2.1.0-portable.zip` and `install.cmd` of the first 2.1.0 build. The 2.1.0 build was tested on a machine with only the Windows `System32` folder in PATH (no `python`, `python3`, `py`): one plugin and all plugins of that build, dry run, `--apply`, then uninstall; `kb` runs `init`, `build` and `status` with FTS5.

If the folder `plugins\<plugin>-v<version>\` that the installer unpacked has been changed (a file edited or added), the installer stops and names the file that differs from `MANIFEST.json`. Delete that folder `plugins\<plugin>-v<version>\`, then run again.

**Hooks on Windows** (the plugin hook command is `bash ".../hooks/run-hook.sh" <script>`; tested 2026-12-02, Windows 10):

| Machine | Result |
|---|---|
| Git Bash and Python | The hook runs, about 0.5 s each time |
| Git Bash, no Python | The hook prints nothing and reports no error |
| Git Bash, the portable package's Python through `AI_SKILLS_PYTHON` | The hook runs |
| No Git Bash (`bash` is the WSL launcher, or no `bash` at all) | The hook command fails (exit 1 or 127). Skills and commands still work; only the automatic reminders are lost |

### Check that it works

Open a new session, type `/` and look for the plugin's skill name (for example `writing-style`). The "Check that it works" section of each plugin README says what you will see.

### Using version 1 (names `q-…`)

Version 2 renames the plugins and the skills. The old → new names are in `shared/rename-map.json`. The move (dry run, backup, rollback) is described in each plugin README, section "Upgrade and move from the old names". From 2.0 or 2.1 to 2.2.0: `UPGRADING.md`.

On a machine with the portable package and no `python` in PATH: run `migrate.py` with the bundled Python, from the unzipped portable folder: `python\python.exe -I -B plugins\<plugin>-v2.2.0\setup\migrate.py --target <project folder>` (dry run; add `--apply` to write). It works for a plugin that has `setup/migrate.py` (`kb`, `flow`, `design`, `writing-style`); the folder `plugins\<plugin>-v2.2.0\` exists after `install-all.cmd` has run for that plugin (a dry run creates it too).

## Part 2. Details (for technical users)

### Repository layout

| Folder | Content |
|---|---|
| `.claude-plugin/marketplace.json` | The 6 plugins of the `ai-skills` marketplace |
| `plugins/<plugin>/` | Each plugin is self-contained: skills, hooks, `i18n/` string tables, `setup/`, README, CHANGELOG, `MANIFEST.json` |
| `shared/` | Single source of the shared parts (configuration, string tables, installer core, hook wrapper); `tools/sync_shared.py` copies them into each plugin |
| `tools/` | Maintainer checks; not part of any released plugin |
| `docs/maintainers/` | Maintainer guide: commit workflow, privacy gate, releasing, writing standards (start at the root `CLAUDE.md`) |

### Shared configuration

The optional file `.ai-skills.json` at the project root applies to every plugin. Reading order: the plugin's own config → `.ai-skills.json` → defaults.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one session does everything. `team`: adds the parts for several sessions |
| `language` | `auto` | Language of answers and reminders; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves risky steps |

A fixed line missing in the chosen language falls back to Vietnamese → English → Japanese.

### Check before a commit

`python tools/check.py` runs every check (frontmatter, token budget, layout, versions, manifest, copies of `shared/`, rename map, the tests of `tools/` and of every plugin). Do not commit on a non-zero exit code.

### License

Apache License 2.0, full text in `LICENSE`.

Copyright 2026 Nguyễn Minh Quân
