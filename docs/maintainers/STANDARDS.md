# Standards

## Naming

- Skill names follow the rule that `tools/frontmatter_check.py` enforces; copy the pattern of the existing plugins (for example the `design` plugin has the skill `web`, called as `/design:web`). A new pattern needs the owner.
- The plugin name comes from `plugin.json`; use it everywhere.
- File names say what and which module at a glance.

## README: two parts

| File | Language |
|---|---|
| `README.md` | Vietnamese |
| `README.en.md` | English |

Same sections in both. The first line of each links to the other. Every plugin README has a "Check it works" section. Change both files together.

## Skill frontmatter

- `description` has three parts: `VI | EN | JA`. The JA part may be left out when the description would pass the character cap of its skill (for example 220 characters for a new skill); then it has two parts, `VI | EN`.
- Target 500 characters, hard cap 600. `tools/frontmatter_check.py` enforces it.
- Say what the skill does and when to use it; no marketing words.

### Writing a description

- Say when to use the skill, not how it works. Never summarise the steps: an agent that reads a summary of the procedure follows the summary instead of reading the skill.
- Main key words first, in each language part.
- One sentence that excludes the task most easily confused with this skill ("Not for …").
- A skill only the user calls (`disable-model-invocation: true`) still has a description for the `/` menu, but Claude Code does not load it into the session. Keep it short; it does not count in the always-on budget.

## Token budget

`tools/budget.json` sets the budget; `tools/budget_check.py` checks it (part of `check.py`). Over budget: shorten the text. Raising the budget needs the owner.

- Always-on descriptions: at most 4,000 characters for the whole bundle, 1,800 per plugin. Only skills the model may call count; a skill with `disable-model-invocation: true` is left out, because Claude Code does not load its description (checked with `/context` on 2026-12-07: a session with `--plugin-dir plugins/kb` listed `kb-engine` and `kb-search` only).
- Size of the bundle: at most 6 plugins and 20 skills (`size` in `budget.json`, manual skills included). At the cap, a new skill replaces or merges an existing one.

## Accepting a new skill

A new skill is added only when all four hold:

1. The task came up at least 3 times, or a mistake was seen that the skill prevents.
2. A mode of an existing skill cannot do it.
3. The repeated part is already a script (see "Script contract"); the skill only chooses, decides and says when to stop.
4. It has trigger cases (`evals/<skill>.triggers.json`): first run the cases without the skill and note what goes wrong, then write the skill against those notes.

## Script contract

Every new script follows these seven points; an existing script is brought in line when its plugin is next changed. Start from `tools/templates/script.py`.

1. Summary first: by default at most 40 lines (about 4 KB) on screen; the full result goes to a file whose path is printed.
2. `--json` gives the same result in machine-readable form.
3. Exit code 0 means done or no finding, non-zero means not done. "Done" is decided by the exit code; no flag relaxes the result for an agent.
4. An error names the rule that applies and how to fix it.
5. A command that writes or deletes runs as a dry run by default and writes only with `--apply` (or offers `--dry-run`).
6. When more data is left, print the exact command that gets it.
7. Never print more than 30,000 characters in one run (Claude Code cuts command output there).

### Fix the script first

When an agent uses a script wrongly, change the script's messages or output first. Add words to `SKILL.md` only for a judgement the script cannot state itself. `SKILL.md` keeps four things: when to use the skill, which command for which job, how to read the result, when to stop or ask.

## Templates

New plugin, skill, script or README: start from `tools/templates/` (`SKILL.md`, `script.py`, `readme/`).

## Generated files: never edit by hand

| File | How to regenerate |
|---|---|
| `plugins/<name>/MANIFEST.json` | `python -I -B tools/build_manifest.py --write` |
| Copies of `shared/` inside each plugin | `python -I -B tools/sync_shared.py --write` (one entry of `shared/sync-map.json` only: `--only <src>`) |

Change the source (`shared/` or the plugin files), regenerate, then run the check. The `--check` mode used by `check.py` fails when a generated file is stale.

## Hooks

Every plugin hook runs through the shared wrapper:

```text
bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" <script.py>
```

- The wrapper starts Python as `python -I -S -B -X utf8`.
- A hook always exits 0. A hook never blocks a session unless the owner agreed.
- Standard library only. No network call.

## Engine permissions

A skill that runs commands lists them in `allowed-tools` in its frontmatter. Read-only commands only. Anything that writes, deletes or reaches the network needs the owner's agreement.

## Languages (i18n)

- Fixed lines live in `i18n/vi.json` and `i18n/en.json`; both must have every key.
- Fallback order: Vietnamese → English → Japanese.
- Changing the default language needs the owner.

## Other rules

- No symlinks.
- Examples and test data use neutral subjects (orders, inventory) and `example.com`.
- No external dependency without the owner's agreement.
