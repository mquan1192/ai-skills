# Lint rules

`q lab skill-lint` reports a code, a level (ERROR or WARN), the file, the problem and the fix. Defaults follow the public skill specification (name up to 64 characters, description up to 1,024); a project passes its own limits as options.

| Code | Level | Checks | Option |
|---|---|---|---|
| QL01 | ERROR | SKILL.md missing the frontmatter block, or the block is broken | |
| QL02 | ERROR / WARN | `name` present, equal to the folder, lower case letters, digits and single hyphens, up to 64; WARN over 20 characters; no `claude` or `anthropic` | `--forbid-name WORD` adds reserved words |
| QL03 | ERROR / WARN | `description` present; no `<` or `>`; ERROR over the cap, WARN over the target, WARN under 40 characters | `--max-desc` (1024), `--desc-warn` (500) |
| QL04 | WARN | description has a when-to-use cue ("Use when", "Dùng khi", 使う) | |
| QL05 | ERROR / WARN | booleans are `true` / `false`; WARN for a key that is not one of the 20 below, and for a `compatibility` text over 500 characters | |
| QL06 | WARN | name or description hints at a side effect (publish, delete, send, install) while the model may call the skill by itself; fine when that step waits for an OK in the same run | |
| QL07 | WARN | `allowed-tools` lists `Bash` without a command pattern | |
| QL10 | ERROR / WARN | SKILL.md size: WARN over 150 lines or 6,144 bytes; ERROR over 500 lines or 20,000 bytes | `--body-lines`, `--body-bytes` |
| QL11 | ERROR | a file named in SKILL.md (link or `references/...` in backticks, outside code fences) does not exist | |
| QL12 | WARN | a file in `references/`, `scripts/` or `assets/` is not named anywhere in the skill | |
| QL13 | WARN | a reference deeper than one level, over 8,192 bytes, or over 100 lines without a table of contents | |
| QL14 | WARN | unfinished placeholder text (the usual marker words, template brackets, filler text) in a Markdown file | |
| QL15 | WARN | `$0`, `$1` or `$ARGUMENTS[0]` inside a code block of SKILL.md: Claude Code replaces it with an argument of the skill (`$0` is the first). Write `\$1` when the shell or awk needs it; for a wanted argument add `<!-- lint-ignore: QL15 -->` | |
| QL16 | WARN | SKILL.md names a file in `references/` without saying when to read it. A sentence on that line, the line above a list, or the first cell of a table row counts as the condition | |
| QL20 | WARN | CRLF line endings in a text file | |
| QL21 | ERROR | symbolic link, or a file that must not ship (`.env`, keys, logs, `*.local.*`) | |
| QL22 | ERROR | text that looks like a secret (private key header, cloud or token prefix, assigned password); the value is never printed | |
| QL23 | WARN | a machine path (a user folder) in a text file | |
| QL24 | WARN | a script under `scripts/` calls the network or an outside program (urllib, requests, curl, wget) | |
| QL25 | ERROR | a Python script under `scripts/` has a syntax error | |
| QL30 | ERROR / WARN | `.claude-plugin/plugin.json` is valid JSON with a kebab-case name, a description and a SemVer version | |
| QL31 | ERROR | a component folder (`skills`, `agents`, `commands`, `hooks`) inside `.claude-plugin/` | |
| QL32 | WARN | two skills with the same name in the scanned set | |
| QL33 | WARN | descriptions of skills the model may call add up to more than the budget | `--budget` (off by default) |
| QL34 | WARN | a top-level `bin/` folder in the plugin: such a plugin cannot be uploaded to claude.ai or Cowork. Keep it only when the plugin is for Claude Code alone | |

## Frontmatter keys (QL05)

The keys that the Claude Code documentation defines for a skill: `name`, `description`, `when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation`, `user-invocable`, `allowed-tools`, `disallowed-tools`, `model`, `effort`, `context`, `agent`, `background`, `hooks`, `paths`, `shell`, `metadata`, `license`, `compatibility`. `version` is not a skill key: the version of a plugin stands in `plugin.json`.

## Not covered

- Quality of the wording, correctness of the steps, whether the description makes the skill trigger: use the trigger tests (`eval`) and a human read.
- Code safety of a third-party source: `import` (five checks and the licence).
- Hooks, agents and commands beyond the plugin manifest.
