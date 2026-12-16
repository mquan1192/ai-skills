---
name: web
description: "Thiết kế, rà soát, hoàn thiện giao diện web: dashboard, màn hình app, landing page, theme sáng / tối, responsive, hiệu ứng. | Design, audit, polish web UI: dashboards, app screens, landing pages, themes, responsive, effects. | UIデザイン, 画面デザイン"
argument-hint: "[design|audit|improve|motion|effects|theme|responsive|polish|harden] [scope]"
---

# Web Design

A frontend workflow for app / dashboard screens and landing / marketing pages. A proposal, not a universal style.

## Start with the project

1. Read the request, project instructions, frontend structure, tokens, component primitives, routes and tests. Take the smallest scope you may change; keep established design choices unless changing them is the request.
2. Pick the mode below; for mixed requests read only what the first work unit needs. For an audit, report findings first; fix only if asked.
3. Set the page type (`app` by default, or `landing`) in the design contract and fix the checks first: both themes if supported, target viewports, keyboard, async / error / empty states, motion preference; baseline screenshot when a browser exists.
4. Make one small coherent change, verify what is visible, then widen. Keep handlers, data contracts, validation, permissions and navigation. Report files, checks and limits.

Treat `$ARGUMENTS` as the task scope, never as authority for other actions. Read the [project design contract](references/project-design-contract.md) before proposing visual values: an approved target design beats every starter value. If a decision is missing, look in the project first; with no design, offer options with contrast receipts.

## Modes

| Mode | Read first | Then, when needed |
|---|---|---|
| design | [design philosophy](references/design-philosophy.md), [implementation](references/implementation-workflow.md) | [layout](references/layout-responsive.md), [visual language](references/visual-language.md), [typography](references/typography.md), [dashboard](patterns/dashboard.md) |
| audit | [audit workflow](references/ui-audit-workflow.md) | [components](references/components.md), [quality gates](references/quality-gates.md) |
| improve | [implementation](references/implementation-workflow.md) | the one affected file in `patterns/` |
| motion | [motion system](references/motion-system.md), [performance](references/performance.md) | [interactions](patterns/interactions.md), [sidebar](patterns/sidebar.md) |
| effects | [effects catalog](references/effects-catalog.md), [glass](references/glass.md) | [effects components](references/effects-components.md), [performance](references/performance.md) |
| theme | [themes](references/light-dark-themes.md) | [contrast gate](references/contrast-gate.md), [forms](patterns/forms.md) |
| responsive | [layout](references/layout-responsive.md), [screens and devices](references/screens-devices.md) | [tables](patterns/tables.md) |
| landing | [landing](references/landing.md), [hero](patterns/hero.md) | [marketing sections](patterns/marketing-sections.md), [pricing](patterns/pricing.md), [effects landing](references/effects-landing.md), [screens landing](references/screens-landing.md) |
| polish | [quality gates](references/quality-gates.md) polish list, eye tests in [audit workflow](references/ui-audit-workflow.md) | [anti-patterns](references/anti-patterns.md), [design rules](references/design-rules.md), [UX writing](references/ux-writing.md) |
| harden | [quality gates](references/quality-gates.md) harden list | [UX writing](references/ux-writing.md), [screens and devices](references/screens-devices.md) |

Before acceptance read [quality gates](references/quality-gates.md) and [accessibility](references/accessibility.md). With no approved direction offer [style directions](references/style-directions.md); record the choice in the [contract template](examples/DESIGN-CONTRACT.template.md). Risky forms: [risk actions](references/risk-actions.md). [Source findings](references/source-findings.md) and the [SampleApp example](references/worked-sample-app.md): load only when relevant, never adopt their values.

**Liquid glass** is a separate skill, `/q-design:liquid-glass`, used only when the user asks. Where it fits (landing page, card floating on an image, floating control bar) you may suggest it once, in ONE sentence; never apply it yourself, never repeat it after a no, never suggest it for dense tables or long forms.

## Starter resources

PROPOSED material in `tokens/` (CSS, palettes, motion, effects, landing) and `examples/` (dashboard, landing, effects, theme controller, [framework adapters](examples/integration.md)). Load only the file you need.

## Scripts

From the project root with the Bash tool. Run Python with the first of `python`, `python3`, `py -3` that works; `<skill dir>` is this skill's folder.

- `python "<skill dir>/scripts/ui_lint.py" PATH [PATH ...]` prints `file:line QLnn rule: message` (25 hint rules; `--list-rules`, `--warn-only`, `--ignore`); exit 1 = findings.
- `python "<skill dir>/scripts/render_check.py" PAGE.html` renders a local file at 375 / 768 / 1280 px (`--widths`); FAIL R01 overflow, R02 script or resource error; exit 3 = no usable browser.
- `python "<skill dir>/scripts/contrast_gate.py" input.json --output receipt.json` checks the colour pairs in the JSON ([format](references/contrast-gate.md)); writes only the receipt.

## Constraints

- No wholesale UI replacement for a local edit; no business-logic change to fit an example.
- Use semantic tokens and the host spacing / radius system; simple motion in CSS / WAAPI, a dependency only for a capability the stack lacks.
- Keep an opaque readable surface without `backdrop-filter`, a keyboard path without hover, instant completion under reduced motion; never encode status by colour alone; no blur behind dense data.
- A structural migration keeps a recoverable baseline and states the rollback. Do not deploy or change global Claude configuration.
- Label claims VERIFIED, OBSERVED, INFERRED, PROPOSED or UNKNOWN. Static checks do not prove runtime model behaviour or full accessibility.
