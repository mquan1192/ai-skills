# Changelog — ai-skills

One section per release of the whole set, newest first; dates in ISO form (YYYY-MM-DD). The details of each plugin are in its own CHANGELOG: [`kb`](plugins/kb/CHANGELOG.md) · [`flow`](plugins/flow/CHANGELOG.md) · [`writing-style`](plugins/writing-style/CHANGELOG.md) · [`design`](plugins/design/CHANGELOG.md) · [`review`](plugins/review/CHANGELOG.md) · [`code`](plugins/code/CHANGELOG.md). Every plugin carries the bundle version (`.claude-plugin/marketplace.json`); `tools/version_check.py` checks that this file starts with it too.

## [2.3.1] - 2026-12-10

| Where | Main points |
|---|---|
| Whole set | README (VI / EN) rewritten as a short page: 2–3 minute summary, one working turn, install and check, the six plugins, limits. The longer parts moved without loss: automatic reminders and hooks to `docs/guide/auto.md`, installers and the portable package to `docs/guide/install.md`, internals and context cost to `docs/guide/internals.md`, the comparison with similar repositories to `docs/guide/compare.md`, repository layout and pre-commit checks to `CONTRIBUTING.md`, the rename figure to `UPGRADING.md`; new `UPGRADING.en.md`. Figures in `docs/img/` (spec `.json` next to each SVG). Copyright line: "ai-skills contributors" |
| Six plugins | README (VI / EN) on one template (`tools/templates/readme/`); details that did not fit in 12 KB in `plugins/<plugin>/docs/details.md`, inside the plugin zip |
| `design` | Skill `diagram`: optional node key `tone`, one colour per plugin; output without `tone` unchanged |
| Tools | `tools/readme_check.py` checks the plugin READMEs, skill READMEs and `docs/guide/` (size, VI / EN pair, figures and specs, sections, heading icons, version); limits in `tools/budget.json` key `readme`, now at level error except the skill README size; `docs/maintainers/STANDARDS.md` lists the icon set |
| Whole set | No change in the behaviour of skills, scripts or hooks except the `tone` key above |

## [2.3.0] - 2026-12-09

| Where | Main points |
|---|---|
| Whole set | Hook `auto.py`: one quiet reminder line per turn names the right `/<plugin>:<skill>`; nine items with one switch each (`ai-skills.auto.json`, user and project), a chat request "auto status" shows or changes them; a 10-step design chain; replaces the three older reminder hooks (`kb_route.py`, `flow_context.py`, `style_remind.py`: files stay, no longer registered) |
| Whole set | Nine skills renamed, no redirect (see Migration); descriptions rewritten inside the 4,000-character budget; every skill uses the standard sentences of `docs/maintainers/COMMON-RULES.md`, checked by `tools/rules_check.py` |
| Whole set | doctor: groups `rename`, `auto`, checks D5 and D6; README (VI / EN): new section "Auto", new-names table, comparison table with similar repositories, figures `docs/img/` rebuilt; `UPGRADING.md` and `THIRD-PARTY-NOTICES.md` updated |
| `review`, `design` | Standard sentences and `auto.py`; no skill renamed |
| Known limit | The folder installers of `kb` and `flow` do not install `auto.py` yet; the plugin install does |

### Migration

Old skill names stop working at once. Plugin install: `claude plugin marketplace update ai-skills`, `claude plugin update <plugin>@ai-skills`, then a new session. Folder install: run `python setup/install.py --target <project> --apply` again. Steps: `UPGRADING.md`.

| Old name | New name |
|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

| Where | Main points |
|---|---|
| `writing-style` | Hook `style_remind.py` also reminds after a document file is written (Write, Edit, MultiEdit, and Bash / PowerShell commands that name a recently changed file); setting `repeat`; reminders come again after a compact; `out/` is an output folder by default |
| `flow` | `flow_clearguard.py`: a config file that exists but cannot be read counts as on (fail closed) |
| `kb`, `flow`, `design`, `writing-style` | doctor: new group `dup` (D1–D4) reports skills or hooks installed twice; the `migrate.py` report of `writing-style` now says to install the plugin |
| Whole set | Upgrade routes from version 1, 2.0.0, 2.1.0, 2.2.0 tested (`tools/tests/test_upgrade_paths.py`) and written in `UPGRADING.md`; every text file uses LF and `tools/check.py` refuses a CR; README (VI / EN) in two parts with figures in `docs/img/`; this file |

## [2.2.0] - 2026-12-09

| Where | Main points |
|---|---|
| `review`, `code` | First release: `review` (skills `design`, `code`) and `code` (skills `debug`, `change`, `tool`) |
| `design` | Skills `chart` and `diagram` |
| `kb` | `codemap.py` updates by file fingerprint, `codemap.py worksheet`, `qkb changes` |
| `flow` | Hook `flow_clearguard.py`; context limits as a percent of the window; `flow.py preload`, `daily`, `trash scan` |
| Whole set | One version for every plugin; shared read-only health check `doctor.py` |

Older releases: see the plugin CHANGELOG files.
