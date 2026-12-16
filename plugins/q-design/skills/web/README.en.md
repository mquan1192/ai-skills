[Tiếng Việt](README.md) · English

# web: design, audit and polish web user interfaces

A skill of the `q-design` plugin, version 3.1.0. Paths in this README are relative to the skill folder (`plugins/q-design/skills/web/`) unless stated otherwise.

## 1. What it does, when to use it

Without guidance, Claude tends to build interfaces that look alike: oversized cards, too much blur, faint text in dark mode, animation everywhere (plugin README). The `web` skill gives Claude a short workflow: read the project first, change only what was asked, then check both themes, small screens, keyboard use and reduced motion before reporting done. The project's design system and business logic stay as they are.

Use it for: dashboards, app screens, landing pages; light / dark themes; responsive layouts; effects, glass and motion; UI audits.
Do not use it for: printed reports / PDF (the `print` skill of the same plugin); backend logic or data models; copywriting without UI work.

Trigger examples (`plugins/q-design/evals/web.triggers.json`):
- "Can you redesign the settings screen in src/pages/settings.tsx? It feels cramped and the form spacing is inconsistent."
- "Our sales dashboard looks flat. Give it a glassy card style but keep the numbers readable."
- "src/pages/home.tsx bị vỡ layout khi màn hình hẹp, sửa responsive giúp mình"

| Install type | Command |
|---|---|
| Plugin | `/q-design:web [design\|audit\|improve\|motion\|effects\|theme\|responsive\|polish\|harden] [scope]` |
| Folder install | `/design-web …` (skill in `.claude/skills/design-web/`) |

Command examples (plugin README): `/q-design:web audit the orders table` (lists problems with evidence, no code change) · `/q-design:web responsive fix overflow at 390 px` · `/q-design:web theme fix modal contrast in dark mode`.

## 2. How it works

```
Request + $ARGUMENTS (task scope only)
   │ 1. read the project: instructions, frontend structure, tokens, components, routes, tests
   │ 2. pick the mode → read only that mode's reference files
   │ 3. design contract: page type (app | landing), checks to pass
   │ 4. one small coherent change → verify what is visible → widen only if needed
   │    (ui_lint.py, contrast_gate.py when Python is there)
   ▼ 5. report: files changed, checks run, limits
```

Workflow (from `SKILL.md`):
1. Read the request, project instructions, frontend structure, tokens, component primitives, routes and tests. Take the smallest scope you may change; keep established design choices unless changing them is the request.
2. Pick the mode. For mixed requests read only what the first work unit needs. Mode `audit`: report findings first, fix only when fixes were asked for.
3. Set the page type (`app` by default, or `landing`) in the design contract and fix the checks: both themes if supported, target viewports, keyboard, async / error / empty states, motion preference; a baseline screenshot when a browser exists.
4. One small coherent change; verify what is visible; widen only if needed. Keep handlers, data contracts, validation, permissions and navigation.

| Mode | Read first | When needed |
|---|---|---|
| design | `references/design-philosophy.md`, `implementation-workflow.md` | layout, visual language, typography, `patterns/dashboard.md` |
| audit | `references/ui-audit-workflow.md` | components, quality gates |
| improve | `references/implementation-workflow.md` | the one affected file in `patterns/` |
| motion | `references/motion-system.md`, `performance.md` | `patterns/interactions.md`, `sidebar.md` |
| effects | `references/effects-catalog.md`, `glass.md` | effects components, performance |
| theme | `references/light-dark-themes.md` | contrast gate, `patterns/forms.md` |
| responsive | `references/layout-responsive.md`, `screens-devices.md` | `patterns/tables.md` |
| landing | `references/landing.md`, `patterns/hero.md` | marketing sections, pricing, effects landing, screens landing |
| polish · harden | `references/quality-gates.md` (polish / harden list) | anti-patterns, design rules, UX writing |

Before acceptance: `references/quality-gates.md` and `accessibility.md`. With no approved direction → offer options from `references/style-directions.md` and record the choice in `examples/DESIGN-CONTRACT.template.md`.

Input: the project's frontend code, its tokens and design notes. Output: changes in the project's code (not in `audit` mode) and a report of files, checks and limits. The skill does not change global Claude configuration and does not deploy.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Skill documents | `SKILL.md` + 28 files in `references/`, 11 in `patterns/`; 71 files in the skill folder in all | `plugins/q-design/README.en.md` |
| Starter tokens (PROPOSED) | `tokens/`: `design-tokens.css` (CSS custom properties `--q-*`), `light.json`, `dark.json`, `semantic.json`, `motion.json`, `effects.json` / `effects.css`, `landing.css` | `tokens/` |
| Examples | `examples/`: dashboard, landing and effects demos (HTML / CSS / JS), the theme controller `theme.js` (light / dark / system, saved in `localStorage`), `Sidebar.tsx`, `integration.md` (framework adapters) | `examples/` |
| `ui_lint.py` | Static linter for `.css .html .htm .jsx .tsx .js .mjs .ts`; Python standard library (`argparse`, `os`, `re`, `sys`, `collections`); regex plus a light CSS reader, not a browser | `scripts/ui_lint.py` |
| `contrast_gate.py` | sRGB contrast ratio (relative luminance) with alpha compositing; standard library (`json`, `hashlib`, `re`, `argparse`) | `scripts/contrast_gate.py` |
| `render_check.py` | Opens a local HTML file in headless Edge / Chrome at 375 / 768 / 1280 px, reports horizontal overflow (R01) and script / resource errors (R02); standard library, offline | `scripts/render_check.py` |
| Python | 3.8 or newer for the scripts; the skill works without Python | `plugins/q-design/docs/limitations.md` § 3 |
| Hooks, network | No hook. The scripts make no network call | plugin README |

## 4. Notable processing and design points

- **The project first, the starter second**: `references/project-design-contract.md` is read before any visual value is proposed. An approved target design beats every starter value. Values in `tokens/` and `examples/` are PROPOSED (proposals, not measurements).
- **`$ARGUMENTS` is only the task scope**, never authority for other actions.
- **Evidence labels**: every claim is labelled VERIFIED, OBSERVED, INFERRED, PROPOSED or UNKNOWN. A supplied document that says VERIFIED stays a "reported VERIFIED claim" until the underlying source is read (`references/project-design-contract.md`).
- **Hard constraints** (`SKILL.md`): no wholesale UI replacement for a local edit; no business-logic change to fit an example; semantic tokens and the host spacing / radius system; an opaque readable surface without `backdrop-filter`; a keyboard path without hover; instant completion under reduced motion; status never by colour alone; no blur behind dense data.
- **`ui_lint.py`, 25 hint rules** (QL01–QL25), output `file:line QLnn rule-name: message`. Examples: `transition: all` (QL01), animated layout properties (QL02), outline removed without `:focus-visible` (QL03), blur over 30px (QL05), animation without `prefers-reduced-motion` handling (QL07), font under 12px (QL09), `100vh` without a `dvh` / `svh` twin (QL10), form fields under 16px that make iOS Safari zoom (QL11), pinch zoom blocked (QL13), lazy image above the fold (QL15), `scroll` listeners (QL19). QL22 reads the CSS and the HTML / JSX of one run together to find inputs that inherit a small font from a parent class. Skipped: `node_modules`, `.git`, `dist`, `build`, `.next`, `coverage`, `*.min.*`, `*.d.ts`. One finding is silenced with a `ui-lint-ignore QLnn` comment on the same line or the line above. Options: `--list-rules`, `--warn-only`, `--ignore QL06,QL07`.
- **Contrast gate `contrast_gate.py`**: JSON input with `modes` (role → `#RRGGBB` per theme), `checks` (foreground / background pair + threshold 1–21), optional `composites` (a surface with alpha over backdrops such as `#000000` and `#FFFFFF`) and `requiredRoles`. Result: `PASS`, `FAIL` or `INCOMPLETE` (a missing role is never guessed). The receipt carries the input's SHA-256 and the calculation time (UTC); a file is written only with `--output`. Exit codes: 0 pass, 1 failed pairs, 2 incomplete or input error. A PASS covers only the listed pairs, not full WCAG (`references/contrast-gate.md`).
- **Reference thresholds** (`references/contrast-gate.md`): normal text 4.5:1, qualifying large text 3:1, non-text 3:1.
- **Quality gates** (`references/quality-gates.md`): behaviour kept; before / after at the same viewport; hover, focus, pressed, disabled, error and empty states; core viewport matrix from 2560×1440 down to 360×780; the theme choice survives a reload; reduced motion shows the final content; extra gates for effects (five glass fallbacks) and for landing pages (no effect touches the hero's LCP element).
- **Structural migrations** keep a recoverable baseline and state the rollback.

## 5. Install

Needs: Claude Code. Python 3.8+ only for the two scripts.

**The `q-design` plugin alone** (`web`, `print` and the other skills of the plugin come together):
1. `/plugin marketplace add <bundle folder>` (the unzipped `qkit-v3.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Open a new session. Check: type `/` and look for `q-design:web`; type `/q-design:web audit <css file or folder>` → Claude runs `ui_lint.py` and lists findings as `file:line QLnn`.

**Folder install** (machines without plugins), from the plugin folder: `python setup/install.py --target <project>` (dry run), add `--apply`. Other options: `--uninstall`, `--rollback <stamp>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. The installer copies the skill into `.claude/skills/design-web/`, writes the folder name into the `name:` line of the installed `SKILL.md`, and keeps the install record, backups and pending merges in `.design/`. It checks every file's SHA-256 against `MANIFEST.json` before writing (a mismatch stops it), never edits `CLAUDE.md` or `settings.json`, and needs no network.

**With the other plugins**: the plugin calls and imports no other plugin's code. With `q-write` installed, UI wording is decided by that plugin. The print tokens of `print` are copied from the light palette of `web`; a test keeps them equal.

**Portable package (Windows x64)**: `qkit-v3.1.0-portable.zip` holds an embedded Python 3.12 and the plugin zip; `install-all.cmd --target <project> q-design` (dry run), add `--apply` (root README).

**From version 1** (`setup/rename-map.json`): the version 1 web design skill (its old skill, bundle and folder names are in that table) → skill `web` of plugin `q-design`. The old command is gone; use `/q-design:web` (folder install: `/design-web`). State folder `.webdesign/` → `.design/`. The CSS class prefix `q-fx-*` and the custom properties `--q-*` stay, since they are names in your own code.
- By hand: remove version 1 with `python install.py --uninstall --apply` in the old zip folder, then install 3.1.0 fresh.
- Automatic: go to 3.0.1 first with the `setup/migrate.py` of 3.0.1 (it moves `.webdesign/` to `.design/`), then to 3.1.0 ([UPGRADING](../../../../UPGRADING.en.md)). 3.1.0 does not move version 1 directly: its `setup/migrate.py` stops and writes nothing.

## 6. Configuration, limits, troubleshooting, tests

### Configuration
The plugin has no key of its own for this skill. `.qkit.json` at the project root: `mode` (`team` changes nothing), `language` (only the installer's message language), `approver` (not used yet). Project design rules live in the design contract file (`examples/DESIGN-CONTRACT.template.md`), not in configuration.

### Limits (`plugins/q-design/docs/limitations.md`)
- All starter tokens, hover / focus / pressed values and all landing values are PROPOSED. Glass, blur and loop limits in `references/performance.md` are INFERRED starting points.
- Checked in one desktop Chromium pane only. Not run: CPU-throttled performance traces, real devices, Safari, Firefox, a full accessibility audit.
- `ui_lint.py` is regex and does not run the CSS cascade: false positives and misses exist (listed at the top of the script). It reads Tailwind only in part and does not parse CSS-in-JS template literals.
- `contrast_gate.py` checks only the colour pairs named in its input.
- `/q-design:web` was not run through a real Claude Code session in this version; the folder installer was tested on Windows only.

### Troubleshooting

| Symptom | What to do |
|---|---|
| `ui_lint.py` exits with 2 | Bad usage, or no readable input |
| QL22 is silent although an input inherits a small font | Pass the CSS and the HTML / JSX in the same call |
| A deliberate case is reported (for example a large blurred orb) | Add `ui-lint-ignore QLnn` on that line |
| `contrast_gate.py` returns `INCOMPLETE` | A required role is missing; add the value from the project's system, do not pick a convenient colour |
| No Python | The skill still works; skip the script steps and say so in the report |

### Tests
From the repository root:
- `python -B plugins/q-design/tests/test_ui_lint.py`: every rule QL01–QL25 with a minimal failing input, options and exit codes, the shipped examples and tokens as a clean case, a `contrast_gate.py` smoke run, and a red proof (broken copies of `ui_lint.py` must be caught).
- `python -B plugins/q-design/tests/test_skill_structure.py`: structure of the skill files.
- `python -B plugins/q-design/tests/test_install.py`: the installer (dry run, apply, uninstall, rollback, adopt).
- `python tools/check.py`: every repository check. Activation prompts: `plugins/q-design/evals/web.triggers.json`.
