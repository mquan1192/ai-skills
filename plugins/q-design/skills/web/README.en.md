[Tiếng Việt](README.md) · English

# web: design, audit and polish web user interfaces

A skill of the `q-design` plugin. Paths in this README are relative to the skill folder (`plugins/q-design/skills/web/`) unless stated otherwise.

## 1. What it does, when to use it

Without guidance, Claude tends to build interfaces that look alike: oversized cards, too much blur, faint text in dark mode, animation everywhere. The `web` skill gives Claude a short workflow: read the project first, change only what was asked, then check both themes, small screens, keyboard use and reduced motion before reporting done. The project's design system and business logic stay as they are.

Use it for: dashboards, app screens, landing pages; light / dark themes; responsive layouts; effects, glass and motion; UI audits.
Do not use it for: printed reports / PDF (the `print` skill of the same plugin); framework behaviour such as server rendering, state and data loading (`/q-stack:frontend`); backend logic or data models; copywriting without UI work.

Trigger examples (`plugins/q-design/evals/web.triggers.json`):
- "Can you redesign the settings screen in src/pages/settings.tsx? It feels cramped and the form spacing is inconsistent."
- "Our sales dashboard looks flat. Give it a glassy card style but keep the numbers readable."
- "src/pages/home.tsx bị vỡ layout khi màn hình hẹp, sửa responsive giúp mình"

| Install type | Command |
|---|---|
| Plugin | `/q-design:web [design\|audit\|improve\|motion\|effects\|theme\|responsive\|polish\|harden] [scope]` |
| Folder install | `/design-web …` (skill in `.claude/skills/design-web/`) |

Command examples: `/q-design:web audit the orders table` (lists problems with evidence, no code change) · `/q-design:web responsive fix overflow at 390 px` · `/q-design:web theme fix modal contrast in dark mode`.

## 2. How it works

```
Request + $ARGUMENTS (task scope only)
   │ 1. read the project: instructions, frontend structure, tokens, components, routes, tests
   │ 2. pick the mode → read only that mode's reference files
   │ 3. design contract: page type (app | landing), checks to pass
   │ 4. one small coherent change → verify what is visible → widen only if needed
   │    (q design ui-lint, contrast-gate, render-check)
   ▼ 5. report: files changed, checks run, limits
```

Workflow (from `SKILL.md`):
1. Read the request, project instructions, frontend structure, tokens, component primitives, routes and tests. Take the smallest scope you may change; keep established design choices unless changing them is the request.
2. Pick the mode. For mixed requests read only what the first work unit needs. Mode `audit`: report findings first, fix only when fixes were asked for; an audit can end with up to three optional upgrades (micro animation, micro transition, liquid glass), each with the sentence to say to get it.
3. Set the page type (`app` by default, or `landing`) in the design contract and fix the checks: light and dark with the three-position switch, target viewports, keyboard, async / error / empty states, motion preference; a baseline screenshot when a browser exists. A new screen without an approved design: write a short design plan (named colours, type roles, the layout in one sentence) and compare it with the request before any code.
4. One small coherent change; verify what is visible; widen only if needed. Keep handlers, data contracts, validation, permissions and navigation.

| Mode | Read first | When needed |
|---|---|---|
| design | `references/design-philosophy.md`, `implementation-workflow.md` | layout, visual language, typography, `patterns/dashboard.md` |
| audit | `references/ui-audit-workflow.md` | components, quality gates, the WCAG test table in `accessibility.md` |
| improve | `references/implementation-workflow.md` | the one affected file in `patterns/` |
| motion | `references/motion-system.md`, `performance.md` | `patterns/interactions.md`, `sidebar.md` |
| effects | `references/effects-catalog.md`, `glass.md` | effects components, effects actions, effects status, performance |
| theme | `references/light-dark-themes.md` | contrast gate, `patterns/forms.md` |
| responsive | `references/layout-responsive.md`, `screens-devices.md` | `patterns/tables.md` |
| landing | `references/landing.md`, `patterns/hero.md` | marketing sections, pricing, effects landing, screens landing |
| polish · harden | `references/quality-gates.md` (polish / harden list) | anti-patterns, design rules, UX writing |

Before acceptance: `references/quality-gates.md` and `accessibility.md`. With no approved direction → offer options from `references/style-directions.md` and record the choice in `examples/DESIGN-CONTRACT.template.md`. With a page to refer to → run `/q-design:extract` first and use its result as evidence.

Input: the project's frontend code, its tokens and design notes. Output: changes in the project's code (not in `audit` mode) and a report of files, checks and limits. The skill does not change global Claude configuration and does not deploy.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Skill documents | `SKILL.md` + 30 files in `references/`, 11 in `patterns/`; 80 files in the skill folder in all | the skill folder |
| Starter tokens (PROPOSED) | `tokens/`: `design-tokens.css` (CSS custom properties `--q-*`), `light.json`, `dark.json`, `semantic.json`, `motion.json`, `effects.json` / `effects.css`, `landing.css` | `tokens/` |
| Examples | `examples/`: dashboard, landing, three-language article and effects demos (HTML / CSS / JS), 30 small interactions for buttons, forms and status `micro-interactions.css` / `micro-interactions.js` with their demo page `micro-demo.html` / `micro-demo.css`, the theme controller `theme.js` (auto by the sun or the OS / light / dark, saved in `localStorage`) with the three-position switch `theme-switch.css`, running text `prose.css`, `Sidebar.tsx`, `integration.md` (framework adapters) | `examples/` |
| `q design ui-lint` | Static linter for `.css .html .htm .jsx .tsx .js .mjs .ts`; regex plus a light CSS reader, not a browser | the `q` command of Q Kit |
| `q design contrast-gate` | sRGB contrast ratio (relative luminance) with alpha compositing | the `q` command |
| `q design render-check` | Opens a local HTML file in headless Edge / Chrome at 375 / 768 / 1280 px, offline: horizontal overflow (R01), script / resource errors (R02), a render that did not finish or shows nothing (R03), contrast of the shown text in every theme that the page can show (R04), buttons, links and fields without a name for a screen reader (R05). `--full` adds the Tab key (R06), text enlarged to 150 % (R07) and Firefox when the machine has it. Widths below 500 px are measured in a frame of exactly that size; `CHECK R01` = the page does not work in a frame, that width was not measured | the `q` command |
| `q design shot` | Takes a PNG of a local HTML or SVG file to look at (`--width`, `--height`, `--page`); `--before OLD` (`.html` or `.png`) compares before and after: share of changed pixels, the regions, one picture with both sides; offline | the `q` command |
| Hooks, network | No hook. The commands make no network call | plugin README |

## 4. Notable processing and design points

- **The project first, the starter second**: `references/project-design-contract.md` is read before any visual value is proposed. An approved target design beats every starter value. Values in `tokens/` and `examples/` are PROPOSED (proposals, not measurements).
- **`$ARGUMENTS` is only the task scope**, never authority for other actions.
- **Evidence labels**: every claim is labelled VERIFIED, OBSERVED, INFERRED, PROPOSED or UNKNOWN. A supplied document that says VERIFIED stays a "reported VERIFIED claim" until the underlying source is read (`references/project-design-contract.md`).
- **Hard constraints** (`SKILL.md`): no wholesale UI replacement for a local edit; no business-logic change to fit an example; semantic tokens and the host spacing / radius system; an opaque readable surface without `backdrop-filter`; a keyboard path without hover; instant completion under reduced motion; status never by colour alone; no blur behind dense data.
- **`q design ui-lint`, 31 hint rules** (QL01–QL31), output `file:line QLnn rule-name: message`. Examples: `transition: all` (QL01), animated layout properties (QL02), outline removed without `:focus-visible` (QL03), blur over 30px (QL05), animation without `prefers-reduced-motion` handling (QL07), font under 12px (QL09), `100vh` without a `dvh` / `svh` twin (QL10), form fields under 16px that make iOS Safari zoom (QL11), pinch zoom blocked (QL13), lazy image above the fold (QL15), `scroll` listeners (QL19). Page without `lang` (QL26), control without a label (QL27), `onclick` on a non-interactive element (QL28). Three rules are new: a page with a dark theme or a theme switch but no `<meta name="darkreader-lock">` (QL29), `color-scheme` without `only` on the root (QL30), the theme script loaded with `defer`, `async`, as a module, or after the content (QL31). They read what stands in the file itself, not linked CSS, and leave out fragments, HTML mail and heads filled by a template. QL22 reads the CSS and the HTML / JSX of one run together to find inputs that inherit a small font from a parent class. Skipped: `node_modules`, `.git`, `dist`, `build`, `.next`, `coverage`, `*.min.*`, `*.d.ts`. One finding is silenced with a `ui-lint-ignore QLnn` comment on the same line or the line above. Options: `--list-rules`, `--warn-only`, `--ignore QL06,QL07`.
- **Contrast gate `q design contrast-gate`**: JSON input with `modes` (role → `#RRGGBB` per theme), `checks` (foreground / background pair + threshold 1–21), optional `composites` (a surface with alpha over backdrops such as `#000000` and `#FFFFFF`) and `requiredRoles`. Result: `PASS`, `FAIL` or `INCOMPLETE` (a missing role is never guessed). The receipt carries the input's SHA-256 and the calculation time (UTC); a file is written only with `--output`. Exit codes: 0 pass, 1 failed pairs, 2 incomplete or input error. A PASS covers only the listed pairs, not full WCAG (`references/contrast-gate.md`).
- **Default looks to avoid** (`references/style-directions.md` § 3, AP-40 to AP-47): eight page styles that generated interfaces often share, each with another way to do it. When the request asks for that style, the request wins.
- **Reference thresholds** (`references/contrast-gate.md`): normal text 4.5:1, qualifying large text 3:1, non-text 3:1.
- **Quality gates** (`references/quality-gates.md`): behaviour kept; before / after at the same viewport; hover, focus, pressed, disabled, error and empty states; core viewport matrix from 2560×1440 down to 360×780; the theme choice survives a reload; reduced motion shows the final content; extra gates for effects (five glass fallbacks) and for landing pages (no effect touches the hero's LCP element).
- **Structural migrations** keep a recoverable baseline and state the rollback.

## 5. Install

Needs: Claude Code and the `q` command of Q Kit. Install the plugin: `/plugin marketplace add mquan1192/ai-skills`, `/plugin install q-design@qkit`, then open a new session. `web`, `print` and the other skills of the plugin come together. Folder install, removal, rollback and upgrades from older versions: [plugin README](../../README.en.md) and [UPGRADING](../../../../UPGRADING.en.md).

Check after installing: type `/` and look for `q-design:web`; type `/q-design:web audit <css file or folder>` → Claude runs `q design ui-lint` and lists findings as `file:line QLnn`.

**With the other plugins**: apart from the `q` command of `q-core` (installed automatically), the skill needs no other plugin. With `q-write` installed, UI wording is decided by that plugin. The print tokens of `print` are copied from the light palette of `web`. The CSS class prefix `q-fx-*` and the custom properties `--q-*` are names in your own code, so they stay the same across versions.

## 6. Configuration, limits, troubleshooting, tests

### Configuration
The plugin has no key of its own for this skill. `.qkit.json` at the project root: `language` is the language of the installer's messages; `mode` and `approver` do not affect this skill. Project design rules live in the design contract file (`examples/DESIGN-CONTRACT.template.md`), not in configuration.

### Limits (`plugins/q-design/docs/limitations.md`)
- All starter tokens, hover / focus / pressed values and all landing values are PROPOSED. Glass, blur and loop limits in `references/performance.md` are INFERRED starting points.
- The example pages were viewed in Chromium on Linux from 320 to 2560 px, in both themes (2026-12-24). Browser versions in the documents come from the MDN compatibility data of 2026-12-22; look them up again on the day of the work. Not run: CPU-throttled performance traces, real devices, Safari, Firefox, a full accessibility audit.
- `q design ui-lint` is regex and does not run the CSS cascade: false positives and misses exist. It reads Tailwind only in part, does not scan `.vue` files and does not parse CSS-in-JS template literals.
- `q design contrast-gate` checks only the colour pairs named in its input.

### Troubleshooting

| Symptom | What to do |
|---|---|
| `q design ui-lint` exits with 2 | Bad usage, or no readable input |
| QL22 is silent although an input inherits a small font | Pass the CSS and the HTML / JSX in the same call |
| A deliberate case is reported (for example a large blurred orb) | Add `ui-lint-ignore QLnn` on that line |
| `q design contrast-gate` returns `INCOMPLETE` | A required role is missing; add the value from the project's system, do not pick a convenient colour |
| No `q` command | The skill still works: it checks a few points by eye (the "Without q" lines of `SKILL.md`) and says which checks did not run |

### Tests
- `cargo test --locked -p qdesign ui_lint` (in `rust/`): the tests of the command `q design ui-lint`.
- `qdev check`: every repository check. Activation prompts: `plugins/q-design/evals/web.triggers.json`.
