[Tiếng Việt](UPGRADE-WITH-CLAUDE.md) · English

# Upgrade Q Kit with Claude

This page upgrades Q Kit (or ai-skills 2.x) in one project to 4.1.0 with a single sentence from the user. The first part is for the user, the second part is for Claude.

## For the user

Open Claude Code in the project folder you want to upgrade and paste one sentence:

```text
Read https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md and upgrade Q Kit in this project to the latest version.
```

Claude fetches the new version into a separate folder outside the project, runs a dry run and tells you what will change. Only when you agree does Claude upgrade for real. Claude still asks permission for each command as usual: do not switch the permission prompts off to go faster.

You need: Windows x64 or Linux x64, Git (on Windows: Git for Windows), and network access to `github.com` and `release-assets.githubusercontent.com`. You need no Python. macOS and Linux arm64 have no program yet: stay on 3.1.0.

Upgrades from: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1 and 3.1.0. From 4.0.0: installed with `claude plugin`, Claude follows [`UPGRADING.en.md`](UPGRADING.en.md), section "From 4.0.0 to 4.1.0"; installed into the project by `q setup` on your own machine, the install of 4.0.0 is undone first. Not upgraded directly: version 1, 2.0.x and 3.0.0 (see "Cannot upgrade yet").

The upgrade leaves your KB pages, proposals, approvals and history as they are. The KB index needs one update after the upgrade; Claude does this step. The `q-flow` settings move to schema 3; dropped keys are written to the log. Every file it changes is backed up first, and there is a command to go back.

## For Claude

### 1. What you must not do

- Do not turn off, skip or work around the Claude Code permission prompts; every command that writes goes through a prompt.
- Do not run `apply` before the user has said yes in their own words in this session.
- Do not edit files in the project by hand to "make it fit"; do not delete the folders `.claude`, `.qkb`, `.workflow`, `.design`.
- Do not read or print the content of settings files that hold keys, tokens or passwords; only names and version numbers are needed.
- If the installer stops with `DUNG:` or exit code 1, report the line to the user word for word and do not look for another way.
- Do not take the program file from any place but the Releases page of this repository, and do not skip or edit `boot/SHA256SUMS` when the SHA-256 does not match.

### 2. Get the repository and build the program

Clone the new version into a new, empty folder outside the project (for example next to it):

```bash
git clone --branch v4.1.0 --depth 1 https://github.com/mquan1192/ai-skills.git <new folder outside the project>/qkit
```

Check the version of the repository (4.1.0 or later): key `version` in `plugins/q-core/.claude-plugin/plugin.json`. The repository does not hold the program `q`; build it once:

```bash
sh <repo>/plugins/q-core/boot/q-boot.sh
```

This command downloads one file from the Releases page, checks its SHA-256 and writes only into `<repo>/plugins/q-core/bin/`. On Windows without Git Bash run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File <repo>\plugins\q-core\boot\q-boot.ps1
```

| Exit code | Line it prints | What to do |
|---|---|---|
| 0 | `[qkit] installed: …` or `[qkit] already installed: …` | Go to section 3 |
| 1 | `[qkit] could not download …` | No network: ask the user to download the file named in that line on another machine and put it into a folder under the same file name; run the command again with `--from <folder>` (PowerShell: `-From <folder>`). Cloud session: change the network level of the environment, then start a new session |
| 1 | `[qkit] … is not published at … (HTTP 404) …`, `[qkit] … does not have the SHA-256 …` | Report the line word for word and stop. The project is unchanged |
| 3 | `[qkit] Q Kit 4.0 runs on Windows x64 and Linux x64 only …` | There is no program for this machine: stop. Point the user to the section "Stay on 3.1.0" of [`UPGRADING.en.md`](UPGRADING.en.md) |
| 4 | `[qkit] no … program is published for this version …` | The version in the repository is not released yet: report it and stop |

Below, `<q>` is `<repo>/plugins/q-core/bin/q`; in PowerShell it is `<repo>\plugins\q-core\bin\q.exe`.

### 3. Dry run

```bash
<q> setup plan --target <project folder> --env local
```

This command changes no file of the project. For a project used in cloud sessions use `--env cloud` instead; the Q Kit folder must then be inside the project (section "Installed by the installer or by folder copy" of [`UPGRADING.en.md`](UPGRADING.en.md)). A good last line:

```text
qkit_setup: PLAN OK - 18 thay doi - 1 khoa bo - digest <12 characters> - log <file>
```

Take the digest from this line only; the log file also holds another digest, that of the source. Then read the log file.

- `qkit_setup: DA CAI 4.1.0 (…); khong lam gi. …`: the project is on the new version already. Tell the user and stop.
- `HAI CACH CAI TRUNG NHAU` (two install ways at once): ask the user to choose `--way plugin` or `--way folder`, then run `plan` again with that choice.
- `CANH BAO … con goi script Python cu …`: the log lists the lines in the user's own files that still call an old script, each with the new command. The installer does not change them; give the list to the user in section 4.
- `DUNG: … cai bang claude plugin …` (exit code 1): Q Kit was installed with the `claude plugin` command. Follow the section "Installed with `claude plugin`" of [`UPGRADING.en.md`](UPGRADING.en.md); still report and wait for a yes as in section 4 before any command that writes. The part for 2.x needs Claude Code closed, so give the user those commands to run themselves.
- `DUNG: marketplace 'qkit' ban '4.0.0' …` (exit code 1): 4.0.0 was installed into the project by `q setup`. Tell the user the way in [`UPGRADING.en.md`](UPGRADING.en.md), section "From 4.0.0 to 4.1.0": `rollback`, then a new install; `settings.json` and `workflow.config.json` go back to the moment before 4.0.0 was installed. Wait for a yes before `rollback --apply`.
- Any other exit code 1: see "Cannot upgrade yet".

### 4. Tell the user and wait for a yes

Say it in plain words, briefly:

- The version and the kind of install that the installer found.
- What will change: which files, which settings keys are dropped (from the log); the skills `team` and `lead` are replaced by `tasks`.
- The lines in their own files that still call an old script, if any.
- What stays: KB pages, proposals, approvals, history. With a KB, the index gets one update after the upgrade.
- The backup is in `<project>/.qkit-backup/<stamp>/`. It can hold keys or tokens from `settings.json`: do not share it and do not put it in git.

Ask one question: do they agree to upgrade. Without an answer, stop.

### 5. Upgrade

Use the same options as in `plan`, plus the digest:

```bash
<q> setup apply --target <project folder> --env local --expect <digest>
```

A good last line: `qkit_setup: APPLY OK - … - sao luu <stamp> - log <file>`. Note the backup stamp.

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | Done | Go to section 6 |
| 1 | Refused, or a failure half-way that was already undone | Report the `DUNG:` line and stop |
| 2 | Wrong argument, nothing written | Correct the argument that the error line names |
| 3 | The project or an argument differs from the `plan` run, nothing written | Start again from section 3 and ask the user again |

### 6. Check

1. The project has a KB (there is a `.qkb/`): run in the project folder.

   ```bash
   <q> kb status
   <q> kb update
   <q> kb status
   ```

   The first run says `STALE` with `text_format_old`, and that is right: version 3.x or older made the index. After `update` it must say `CURRENT`. If the KB pages are in Vietnamese and `languages.kb_content` in `.qkb/config.json` is `en`, ask the user whether to change it to `mixed` before `update`, because `en` turns off ranking by diacritics.
2. Run `<q> doctor --root <project folder>`. The last line must be `doctor: OK` or `doctor: WARN (n)`; read out each `WARN` line. A `qkb-cmd` line that says `q` does not start here is normal outside a session that has Q Kit; step 3 checks it again.
3. Ask the user to open a new Claude Code session in the project and type `/q-core:doctor`: there must be no `FAIL` line. Try one familiar command, for example `/q-kb:search` with a known keyword, to be sure the data is still there.

### 7. Go back

Dry run first, then write when the user agrees:

```bash
<q> setup rollback --target <project folder>
```

```bash
<q> setup rollback --target <project folder> --apply
```

Good lines of the two commands: `qkit_setup: ROLLBACK DRYRUN OK (them --apply) - <stamp> …` and `qkit_setup: ROLLBACK OK - <stamp> …`. Exit code 1 with `DUNG: khong co sao luu nao de tra lai …` means the project has no backup. Exit code 5 means a restored file does not match the earlier version: keep the backup folder and tell the user. Do not delete the repository folder or the backup folder until the user confirms that everything works.

## Cannot upgrade yet

The installer refuses (exit code 1, nothing written) version 1, 2.0.x, 3.0.0 and unknown versions. Give the user the exact `DUNG:` line and wait for their decision; do not change project files yourself. For older versions: upgrade to [ai-skills 2.3.1](https://github.com/mquan1192/ai-skills/releases/tag/v2.3.1) with the installer of 2.3.1 (see [`UPGRADING.en.md`](UPGRADING.en.md), "Routes to 2.3"), then run this page again.
