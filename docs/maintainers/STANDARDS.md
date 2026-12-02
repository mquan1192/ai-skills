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

- `description` has three parts: `VI | EN | JA`.
- Target 500 characters, hard cap 600. `tools/frontmatter_check.py` enforces it.
- Say what the skill does and when to use it; no marketing words.

## Token budget

`tools/budget.json` sets the budget; `tools/budget_check.py` checks it (part of `check.py`). Over budget: shorten the text. Raising the budget needs the owner.

## Templates

New plugin, skill or README: start from `tools/templates/`.

## Generated files: never edit by hand

| File | How to regenerate |
|---|---|
| `plugins/<name>/MANIFEST.json` | `python -I -B tools/build_manifest.py --write` |
| Copies of `shared/` inside each plugin | `python -I -B tools/sync_shared.py --write` |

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
