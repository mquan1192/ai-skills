[Tiếng Việt](install.md) · English

# Install, upgrade and doctor

A page of the Q Kit [README](../../README.en.md).

Install Q Kit with `/plugin` in Claude Code, `q-core` first. At the next session start `q-core` downloads one program file, checks it and puts it in place. You need no Python and no admin rights. Q Kit runs on **Windows x64** and **Linux x64**. On macOS and Linux arm64 stay on 3.1.0 ([`UPGRADING.en.md`](../../UPGRADING.en.md)).

## Where you use Claude

| Claude Code on a computer | Claude Code on the web (cloud session) | Cowork and the claude.ai chat |
|---|---|---|
| Type the `/plugin` commands below, once per computer | Set up the environment, or add the plugins to your claude.ai account (section "Claude Code on the web") | Not made for these. A skill there works only when the product accepts a plugin with skills and hooks and lets it run a program; Q Kit has not been tried there |

## On a computer

1. On Windows install Git for Windows first. Windows needs Git for Windows: skills run their commands in Git Bash. The reminders alone also work with PowerShell.
2. Type in Claude Code:

   ```text
   /plugin marketplace add mquan1192/ai-skills
   /plugin install q-core@qkit
   ```

3. Install the plugins you want in the same way, for example `/plugin install q-write@qkit`. For work on code take `q-code`, `q-lang` and `q-stack`.
4. Open a new session. The first start downloads the program file (about 20 MB) and is slower; later sessions download nothing. A session start waits 40 seconds at most. On a slow line the message shows a command that has no time limit: run it once.
5. Type `/q-core:doctor`. The line `program` must say `OK`.

To turn the plugins on for everyone who works in one project, commit this as `.claude/settings.json` in the project. Claude Code then asks each person to install them:

```json
{
  "extraKnownMarketplaces": {
    "qkit": { "source": { "source": "github", "repo": "mquan1192/ai-skills" } }
  },
  "enabledPlugins": {
    "q-core@qkit": true, "q-kb@qkit": true, "q-flow@qkit": true, "q-write@qkit": true,
    "q-design@qkit": true, "q-review@qkit": true, "q-code@qkit": true, "q-lang@qkit": true,
    "q-stack@qkit": true
  }
}
```

This file works on computers only. Cloud sessions do not add marketplaces listed in a repository's settings.

**Many plugins on one computer.** Claude Code gives all skill descriptions a share of the context window, 1% by default. When it is full, Claude no longer sees some descriptions. Two settings help:

- `"skillListingBudgetFraction": 0.02` gives the list 2%.
- `"skillOverrides": { "<skill>": "name-only" }` lists one of your own or your project's skills by name only. It has no effect on skills that come from a plugin; turn off a plugin you do not use with `/plugin`.

## Claude Code on the web

A cloud session is a temporary machine. Choose one of three ways:

| Way | Steps | Tried |
|---|---|---|
| Setup script of the environment | Add the lines below to the setup script of the cloud environment, then start a new session | Yes |
| claude.ai account | Add the Q Kit marketplace and plugins under the plugins of your claude.ai account; cloud sessions load them from there | Not yet with 4.x |
| Copy into the project | Install by folder with `--env cloud` (section "Install into one project") and commit the result | Install and rollback tried; not yet opened in a new session |

```bash
claude plugin marketplace add mquan1192/ai-skills || true
claude plugin install q-core@qkit || true
claude plugin install q-write@qkit || true
claude plugin install q-code@qkit || true
claude plugin install q-lang@qkit || true
claude plugin install q-stack@qkit || true
```

One line per plugin: take the ones you use. For code, `q-lang` and `q-stack` are worth having: they put nothing into a session until a file of their kind is at hand.

The environment must be able to reach the two hosts below. The network access level **Limited** with **Allow package managers** has them. With **None** the download fails: allow the two hosts, or use the copy in the project. Use one way only: a plugin that is there twice runs its hooks twice (doctor line D8).

## Network

| Host | For | When |
|---|---|---|
| `github.com` | The marketplace and the address of the release file | Install, update, first session of a version |
| `release-assets.githubusercontent.com` | The program file itself (`github.com` redirects to it) | First session of a version |

- The program file is taken from the GitHub Release of exactly this version. Its SHA-256 must equal the value inside the plugin; otherwise nothing is installed. The value and the program come from the same source, so a match shows that the file is not damaged, not who made it.
- No other hook uses the network, and nothing about your project is sent.
- `QKIT_BOOT=off` in the environment stops the automatic download.
- Once a day at session start, and each time you run `q-boot` by hand, the installed program is compared with the SHA-256 in the plugin again. A damaged file is removed and downloaded again. When it cannot be removed (a read-only folder), a line says so and you have to replace it yourself. `QKIT_BOOT=off` stops this too: set it when you use a `q` that you built yourself.

## Offline or behind a proxy

1. On a machine with network, open the Releases page of the repository and download the file of your system: `q-windows-x64.exe` or `q-linux-x64`, from the release with the same version as the plugin. Keep the file name.
2. Copy it into a folder on the offline machine.
3. Run the start program with this folder. The message of the first session shows the full command for your machine:

   ```bash
   sh "<q-core folder>/boot/q-boot.sh" --from <folder>
   ```

   On Windows without Git Bash:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "<q-core folder>\boot\q-boot.ps1" -From <folder>
   ```

The variable `QKIT_BIN_SOURCE=<folder>` does the same for every session. The plugins themselves can come from a disk too: unzip `qkit-v4.3.0.zip` and add that folder with `/plugin marketplace add <folder>`.

## Messages you may see

Each message starts with `[qkit]`. A failed download never stops Claude Code. The message comes once, then the start program stays silent and tries again after an hour. A program that was already there stays in use.

| Message | What to do |
|---|---|
| `… is not published at … (HTTP 404), so Q Kit is off` | The release does not have the file yet. Try again later, or report it on the Issues page |
| `could not download …, so Q Kit is off; check the proxy or firewall …` | Allow the two hosts, or use the offline steps |
| `… set the network access of this environment to Limited with package managers …` | Cloud session: change the environment, then start a new session |
| `… does not have the SHA-256 that this version expects …` | Nothing was installed. Try again later; if it stays, report it |
| `Q Kit runs on Windows x64 and Linux x64 only …` | Stay on 3.1.0 on this machine |
| `cannot write to …` | Give yourself write access to the plugin folder |
| `this machine refuses to run …` | The plugin folder is on a `noexec` mount or a security rule blocks it: allow programs there, then run the command in the message |
| `the Q Kit program is not installed yet; run: …` | Run the command that the message shows |

Cases without a clear message, on Windows:

- **Q Kit stays silent on a machine without Git Bash.** Claude Code then runs hooks with Windows PowerShell; a company Group Policy can forbid scripts, and it overrides `-ExecutionPolicy Bypass`. Look with `Get-ExecutionPolicy -List`: when `MachinePolicy` or `UserPolicy` is `Restricted` or `AllSigned`, install Git for Windows or ask your administrator.
- **Every session downloads the program again.** An antivirus may have put `q.exe` into quarantine, because the file has no digital signature. Read the log of the antivirus, compare the SHA-256 of the file with `boot/SHA256SUMS`, then ask for an exception for the plugin folder. To avoid the download, put the file into an internal folder and point `QKIT_BIN_SOURCE` at it.
- **In the first session without Git Bash the command `q` is not on `PATH` yet.** Open a new session.

## Install into one project

`q setup` installs or upgrades the whole set in one project from a copy of Q Kit on disk. Use it for a project that was installed by the installer of 3.x, or to put the skills into the project for cloud sessions. Unzip `qkit-v4.3.0.zip` or clone the repository, then run in that folder:

```bash
sh plugins/q-core/boot/q-boot.sh
plugins/q-core/bin/q setup plan --target <project>
plugins/q-core/bin/q setup apply --target <project> --expect <digest from plan>
```

| Command | What it does |
|---|---|
| `q setup plan --target <project>` | Dry run: prints the plan and a digest, writes nothing |
| `q setup apply --target <project> --expect <digest>` | Backs up into `<project>/.qkit-backup/<stamp>/`, then writes; an error half-way puts everything back |
| `q setup rollback --target <project>` | Shows what going back would do; add `--apply` to do it |
| `q setup backups --target <project>` | Lists the backups |

`apply` also writes one paragraph of at most 400 characters into the project's `CLAUDE.md`, and `plan` names it: Claude opens the Q Kit skill that fits the task, also after a process skill of another set. Your own text stays. `--no-claude-md` leaves it out. When you installed with `/plugin`, one command adds it, and `--uninstall` takes it out again:

```bash
q setup plugin core --target <project>            # dry run
q setup plugin core --target <project> --apply
```

For cloud sessions the Q Kit folder must be inside the project: add `--env cloud` to `plan` and `apply`, then commit the files. This copies the skills of `q-kb`, `q-flow` and `q-design` into `.claude/skills/`, and the program into `.claude/qkit/bin/`. When you do this on Windows, first run `plugins\q-core\bin\q setup fetch --target linux-x64`, so that the Linux program is copied too. From then on the hooks of the project run a program file that lies in git: whoever reviews a pull request must check every change in `.claude/qkit/bin/`, by comparing the SHA-256 of the file with `plugins/q-core/boot/SHA256SUMS` of that version in the Q Kit repository. All options and exit codes: `tools/install/README.md`.

An install for your own machine (without `--env cloud`) writes an absolute path of this machine into `.claude/settings.json`: do not commit that change. In a project with `.git` the installer adds `.qkit-backup/` and `.claude/qkit/` to `.gitignore`. The backup folder keeps the original `settings.json`, which may hold keys or tokens: do not share it.

Upgrading from an older version: [`UPGRADING.en.md`](../../UPGRADING.en.md), section "From 4.2.0 to 4.3.0", "From 4.1.0 to 4.2.0", "From 4.0.0 to 4.1.0" or "To 4.0.0".

## Doctor

Type `/q-core:doctor` in Claude Code, or run `q doctor --root .` in a terminal where `q` is found. It only reads. The last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

| Group | Reports when |
|---|---|
| `program` | The program file is missing, or its SHA-256 is not the published one |
| `path` | Another program named `q` comes first on `PATH` |
| `bash` | Windows has no Git Bash |
| `config`, `schema`, `env` | A configuration file is broken, `.workflow/workflow.config.json` is not on schema 3, or `environment.kind` is neither `local` nor `cloud` |
| `install`, `copies` | A folder install is incomplete, or its files are older than the plugin |
| `couple` | Shows which plugins of the set work together in this project |
| `dup` | One thing runs twice (table below) |
| `rename`, `team-old` | The project still uses skill names of 2.2, or the old `team` mode |
| `models`, `tasks` | The model table is missing or too old; a task file is too large or a task has been open too long |
| `mkt-path`, `qkb-cmd` | A marketplace folder is gone; the `qkb_command` of `kb.config.json` does not start here |
| `auto`, `router` | The switch file `qkit.auto.json` is broken; the router does not answer its self-test |

| Line | One thing runs twice |
|---|---|
| D1 | An old version 1 skill is still there and is not a redirect skill |
| D2 | A plugin is on and its skill folders are also copied into the project |
| D3 | An old hook is still in `.claude/hooks/` or in `.claude/settings.json` |
| D4, D5 | One hook is registered in two places |
| D6 | A reminder hook of a folder install is registered next to `q-core`. Run `q setup plan --target . --way plugin` (or `folder`). With `--way plugin`, the skill folders of a plugin that is not on stay in the project; add `--enable <plugin>` to turn it on |
| D7 | The old marketplace `ai-skills` and the new one `qkit` are both on |
| D8 | A plugin is on twice: from the marketplace and from the claude.ai account |
