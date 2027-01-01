[Tiếng Việt](SECURITY.md) · English

# Security policy

## Supported versions

Only the latest release of the whole set is supported ([Releases](https://github.com/mquan1192/ai-skills/releases/latest)). macOS and Linux arm64 stay on 3.1.0, which is not developed further. Older versions: please upgrade ([UPGRADING.en.md](UPGRADING.en.md)).

## How to report

- Use GitHub private vulnerability reporting: open the repository's Security tab and choose "Report a vulnerability".
- Do not open a public issue for a vulnerability.
- Do not put secrets, personal data or private project content in the report. Describe the problem with neutral examples.

## What counts as a vulnerability

- An install script or hook that runs code beyond what is documented.
- A hook or script that uses the network beyond the cases listed below.
- Writing outside the documented locations.
- An installer that overwrites a file the user has edited.
- Running a downloaded program whose SHA-256 differs from the one in the plugin.
- Leaking private words through logs (the privacy scanner prints only `term#<n>`).
- Secrets committed to the repository.

## What the plugins do by design

For reviewers:

- One program, `q`, written in Rust; its source is in `rust/`, with `unsafe` code forbidden in the workspace.
- Network: `q-core` downloads `q` from the GitHub Release of its own version at the first session (`QKIT_BOOT=off` stops this) and installs it only when the SHA-256 matches; `q setup fetch` does the same on request; `q flow ma-run` calls the Claude API only after you turn it on. Two commands use a tool you have signed in to, only when you run them: `q flow repo-check` reads repository settings with `gh`, and the trigger test of `q-lab` starts `claude -p`.
- Hooks print only short text, and an error in a hook does not stop Claude Code. A hook writes to the project's settings in one case: when the project's `.qkit.json` says `"auto_enable": true`, it turns on a matching Q Kit plugin (never another plugin) in `.claude/settings.local.json` and says so. A plugin you turned off by name stays off.
- Installers offer a dry run, a backup with SHA-256, and undo.
- Nothing about your project is sent anywhere, except the task you give to `q flow ma-run`.

## Response

Reports are acknowledged within 7 days. Fixes are made on a best-effort basis. If you want, you will be credited in the release notes. There is no bounty program.

## Private data in the repository history

If you find private data (names, paths, keys) in the repository history, report it privately in the same way. Give the commit id and the file, not the value.
