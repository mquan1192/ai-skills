[Tiếng Việt](SECURITY.md) · English

# Security policy

## Supported versions

Each plugin (`kb`, `flow`, `writing-style`, `design`) is supported at its latest MAJOR version, currently v2.x. Version v1 (names starting with `q-…`) is not supported; please move to v2.

## How to report

- Use GitHub private vulnerability reporting: open the repository's Security tab and choose "Report a vulnerability".
- Do not open a public issue for a vulnerability.
- Do not put secrets, personal data or private project content in the report. Describe the problem with neutral examples.

## What counts as a vulnerability

- An install script or hook that runs code beyond what is documented.
- A hook or script that sends data over the network (the plugins make no network calls).
- Writing outside the documented locations.
- An installer that overwrites a file the user has edited.
- Leaking private words through logs (the privacy scanner prints only `term#<n>`).
- Secrets committed to the repository.

## What the plugins do by design

For reviewers:

- Standard-library Python only, run with `python -I`.
- Hooks run through a wrapper that always exits 0 and prints only short text.
- Installers offer a dry run, a backup with SHA-256, and undo.
- Nothing is sent over the network.

## Response

Reports are acknowledged within 7 days. Fixes are made on a best-effort basis. If you want, you will be credited in the release notes. There is no bounty program.

## Private data in the repository history

If you find private data (names, paths, keys) in the repository history, report it privately in the same way. Give the commit id and the file, not the value.
