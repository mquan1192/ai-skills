# Pack checks

## Before building (build)

| Code | Refuses when | Fix |
|---|---|---|
| P1 | `.claude-plugin/plugin.json` is missing or not JSON, the name is not kebab-case, or the version is not MAJOR.MINOR.PATCH | write the manifest; a folder without it is no plugin |
| P2 | a symbolic link, or a file that must not ship: `.env`, `*.pem`, `*.key`, `id_rsa*`, `*.kdbx`, `*.log`, `*.local.*`, OS files | copy the file instead of linking; delete the forbidden file (rotate the secret if it was real) |
| P3 | a folder under `skills/` without `SKILL.md`, or a frontmatter whose `name` differs from its folder, or an empty description | fix the frontmatter |
| P4 | `MANIFEST.json` exists and its version, a hash or the file list differs from the folder (a stray file would ship unchecked) | regenerate the manifest with the project's own tool |
| P5 | a text file holds what looks like a private key or token (value not shown) | remove it and rotate it |

`WARN`, not a refusal: the plugin has a top-level `bin/` folder. It works in Claude Code, but claude.ai and Cowork do not install a plugin that has one. When the plugin should also go there, build that folder at run time or move the programs.

Left out of the zip without a message: `.git`, `__pycache__`, `*.pyc`, `node_modules`, `dist`, `.probe`.

## Deterministic zip

Members are sorted by path, have the time stamp 1980-01-01, the permission 0644 and one compression setting. Everything sits in one top folder `<name>-v<version>/`. `SHA256SUMS.txt` lists `<sha256>  <zip name>` for every zip in the output folder, sorted by name.

## After building (verify)

| Code | Checks |
|---|---|
| V1 | no member name starts with `/` or `\`, contains `..`, or has a drive letter |
| V2 | one top folder, named like the zip |
| V3 | no forbidden file |
| V4 | `plugin.json` inside the zip: name and version equal the zip name |
| V5 | `MANIFEST.json` inside the zip (when present): every listed file is there with the same SHA-256, and no file is unlisted |
| V6 | `SHA256SUMS.txt` next to the zip (when present): it holds the zip's SHA-256 |
