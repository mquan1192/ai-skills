English · [Tiếng Việt](README_VN.md)

# Web Design Skill Bundle

Gives Claude Code one way to design, audit and polish frontend UI: dashboards, app screens, landing pages, light / dark themes, responsive layouts, glass effects and motion. It keeps your project's own design system and business logic.

Version 1.2.1 · License: Apache License 2.0; ideas from public guidance and MIT / Apache projects, see `THIRD-PARTY-NOTICES.md` · Repository: https://github.com/mquan1192/ai-skills

This bundle is one of four independent bundles in this repository ([overview](../README.md)). You can install it on its own.

---

## Part 1. In short (for everyone)

### Think of it as a design reviewer that knows the house style

Without guidance Claude tends to produce the same generic UI each time: oversized cards, too much blur, low contrast in dark mode, animations on everything. The skill `q-webdesign` gives it a short method: read the project first, change only what was asked, then check both themes, small screens, the keyboard and reduced motion before saying it is done.

| You ask | Claude does |
|---|---|
| `/q-webdesign audit` the orders table | Lists findings with evidence, changes no code |
| `/q-webdesign design` a light / dark dashboard | Uses your stack and tokens; starter tokens only when you have none |
| `/q-webdesign responsive` fix overflow at 390 px | Fixes layout, keeps table actions and handlers |
| `/q-webdesign theme` fix modal contrast in dark mode | Checks contrast with numbers, re-checks light mode |

### Install in 3 steps

1. Download `WebDesign-Skill-Bundle_v1.2.1_<date>.zip` from the [Releases](https://github.com/mquan1192/ai-skills/releases) page and unzip it **outside** your project.
2. Dry run (writes nothing): `python install.py --target <your project>`. On macOS / Linux use `python3`; on Windows with only the launcher use `py -3`.
3. Install: `python install.py --target <your project> --apply`. For all your projects on this machine use `--personal` instead of `--target`.

Then open a new Claude Code session and type `/q-webdesign`.

---

## Part 2. Details

### What gets installed

| Where | What |
|---|---|
| `.claude/skills/q-webdesign/` (or `~/.claude/skills/q-webdesign/` with `--personal`) | `SKILL.md`, 24 references, 11 patterns, starter tokens, examples, `scripts/ui_lint.py`, `scripts/contrast_gate.py` |
| `.webdesign/` | Install record, backups, these docs |

The installer never edits `CLAUDE.md`, `settings.json` or any Claude setting. It needs no network and no Python package.

### Installer options

| Option | Effect |
|---|---|
| `--target <dir>` / `--personal` | Project skill, or personal skill under `CLAUDE_CONFIG_DIR` (default `~/.claude`) |
| `--apply`, `--yes` | Write for real; `--yes` skips the prompt when there is no keyboard |
| `--python <cmd>` | Python command written into the script instructions (default: first that works of `python`, `python3`, `py -3`) |
| `--adopt` | Replace a `q-webdesign` that the bundle did not install (backed up first) |
| `--uninstall` | Remove what the bundle installed; files you edited are kept |
| `--components skills,docs` | Install only some parts |

Upgrade from the 1.2.0 zip: that installer put the skill in `~/.claude/skills/q-webdesign/` without an install record. Run `python install.py --personal` to see the differences, then `--personal --apply --adopt`.

### Python

Python 3.8 or newer, standard library only. The two scripts are optional: the skill works without Python. Any Python version still supported on python.org works.

### Tests

```bash
python -B tests/test_install.py
python -B tests/test_skill_structure.py
python -B tools/test_scan_terms.py
```

### Limits

All starter tokens, hover / focus / pressed values and landing values are PROPOSED, not measured. No real-device, performance-trace or full accessibility audit was run. Details: [LIMITATIONS.md](LIMITATIONS.md).
