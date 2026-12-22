[Tiếng Việt](UPGRADE-WITH-CLAUDE.md) · English

# Upgrade Q Kit with Claude

This page upgrades Q Kit (or ai-skills 2.x) in one project to 4.0.0 with a single sentence from the user. The first part is for the user, the second part is for Claude.

## For the user

Open Claude Code in the project folder you want to upgrade and paste one sentence:

```text
Read https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md and upgrade Q Kit in this project to the latest version.
```

Claude fetches the new version into a separate folder outside the project, runs a dry run and tells you what will change. Only when you agree does Claude upgrade for real. Claude still asks permission for each command as usual: do not switch the permission prompts off to go faster.

You need: Windows or Linux, Git, Python 3.8 or later (`q-kb` needs 3.10). For plugins installed with the `claude plugin` command: Windows and PowerShell 7.2 or later. macOS is not supported yet: stay on 3.1.0.

Upgrades from: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1 and 3.1.0. Not upgraded directly: version 1, 2.0.x and 3.0.0 (see "Cannot upgrade yet").

The upgrade leaves your KB pages, proposals, approvals and history as they are. The `q-flow` settings move to schema 3; dropped keys are written to the log. Every file it changes is backed up first, and there is a command to go back.

## For Claude

### 1. What you must not do

- Do not turn off, skip or work around the Claude Code permission prompts; every command that writes goes through a prompt.
- Do not run `apply` before the user has said yes in their own words in this session.
- Do not edit files in the project by hand to "make it fit"; do not delete the folders `.claude`, `.qkb`, `.workflow`, `.design`.
- Do not read or print the content of settings files that hold keys, tokens or passwords; only names and version numbers are needed.
- If the installer stops with `DUNG:` or exit code 1, report the line to the user word for word and do not look for another way.

### 2. Get the repository

Clone the new version into a new, empty folder outside the project (for example next to it):

```bash
git clone https://github.com/mquan1192/ai-skills.git <new folder outside the project>/qkit
```

Check the version of the repository (4.0.0 or later): key `version` in `plugins/q-core/.claude-plugin/plugin.json`. The commands below say `python3`; on Windows use `python` or `py -3`.

### 3. Dry run

```bash
python3 <repo>/tools/install/qkit_setup.py plan --target <project folder> --env local
```

This command changes no file of the project. For a project that runs in a cloud project use `--env cloud`; the Q Kit repository must then be inside the project (section "Folder install and cloud projects" of [`UPGRADING.en.md`](UPGRADING.en.md)). A good last line: `qkit_setup: PLAN OK - … - digest <12 characters> - log <file>`. Keep the digest and read the log file.

- It prints `HAI CACH CAI TRUNG NHAU` (two install ways at once): ask the user to choose `--way plugin` or `--way folder`, then run `plan` again with that choice.
- A project installed with the `claude plugin` command: the installer exits with 1 and names the way. Follow the section on `claude plugin` installs in [`UPGRADING.en.md`](UPGRADING.en.md); the user must close Claude Code first, so give them the commands to run themselves.
- Any other exit code 1: see "Cannot upgrade yet".

### 4. Tell the user and wait for a yes

Say it in plain words, briefly:

- The version and the kind of install that the installer found.
- What will change: which files, which settings keys are dropped (from the log); the skills `team` and `lead` are replaced by `tasks`.
- What stays: KB pages, proposals, approvals, history.
- The backup is in `<project>/.qkit-backup/<stamp>/`. It can hold keys or tokens from `settings.json`: do not share it and do not put it in git.

Ask one question: do they agree to upgrade. Without an answer, stop.

### 5. Upgrade

Use the same options as in `plan`, plus the digest:

```bash
python3 <repo>/tools/install/qkit_setup.py apply --target <project folder> --env local --expect <digest>
```

Exit code 0 means done. Code 3: the project changed after `plan` and nothing was written; start again from section 3 and ask the user again. Code 1: refused, or a failure half-way that was already undone; report the `DUNG:` line and stop.

### 6. Check

Ask the user to open a new Claude Code session in the project and type `/q-core:doctor`: there must be no `FAIL` line; read out each `WARN`. Try one familiar command, for example `/q-kb:search` with a known keyword, to be sure the data is still there.

### 7. Go back

Dry run first, then write when the user agrees:

```bash
python3 <repo>/tools/install/qkit_setup.py rollback --target <project folder>
```

```bash
python3 <repo>/tools/install/qkit_setup.py rollback --target <project folder> --apply
```

Exit code 5 means a restored file does not match the earlier version: keep the backup folder and tell the user. Do not delete the repository folder or the backup folder until the user confirms that everything works.

## Cannot upgrade yet

The installer refuses (exit code 1, nothing written) version 1, 2.0.x, 3.0.0 and unknown versions. Give the user the exact `DUNG:` line and wait for their decision; do not change project files yourself. For older versions: upgrade to 3.0.1 with the installer of 3.0.1 (see [`UPGRADING.en.md`](UPGRADING.en.md)), then run this page again.
