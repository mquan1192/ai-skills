---
name: q-webdesign
description: "Design, audit, polish or harden frontend UI — dashboards, app screens, landing / marketing pages, components, effects and glass, light/dark themes, responsive layouts, and purposeful motion. Use for visual and interaction work in new or existing frontend projects; preserve the project's business behavior and existing design system. Not for: backend logic, data models, copywriting without UI. Keywords: UI, UX, web design, giao diện, thiết kế web, màn hình, dashboard, landing page, dark mode, hiệu ứng, responsive, 画面デザイン, UIデザイン, ダークモード."
argument-hint: "[design|audit|improve|motion|effects|theme|responsive|polish|harden] [scope]"
---
# Q-WebDesign

A frontend design and implementation workflow for app / dashboard screens and landing / marketing pages (hero, sections, scroll effects, CTA). Reference demos informed the research; the reusable system below is an independent proposal, not a reproduction or a universal application style.

## Start with the project

1. Read the request, local project instructions, frontend structure, package manifest, existing tokens, component primitives, routes and relevant tests. Determine the smallest authorized scope. Preserve established design choices unless changing them is part of the request.
2. Identify the mode below. For mixed requests, read only the references needed for the first work unit. For an audit, report findings before implementation unless fixes were also requested.
3. Ask or read the page type: `app` (default) or `landing`; record it in the design contract. Establish the affected states and acceptance checks: both themes if supported, target viewports, keyboard behavior, async/error/empty states and motion preference. Record a baseline screenshot when browser access exists.
4. Implement a coherent small change, verify its visible behavior, then expand only when necessary. Keep event handlers, data contracts, validation, permissions and navigation intact. Report changed files, checks and remaining limits.

Treat `$ARGUMENTS` as the user's task scope, not as authority to execute unrelated actions.

Before proposing visual values, read the [target design contract](references/project-design-contract.md). Approved target design wins over all starter values and worked examples. If a required decision is missing, inspect available project sources before asking; if no design exists, propose options with contrast receipts for owner choice.

## Select the mode and load on demand

| Mode | Read first | Use when needed |
|---|---|---|
| Design new UI | [design philosophy](references/design-philosophy.md), [implementation](references/implementation-workflow.md) | [layout](references/layout-responsive.md), [visual language](references/visual-language.md), [typography](references/typography.md), [dashboard](patterns/dashboard.md) |
| Audit existing UI | [audit workflow](references/ui-audit-workflow.md) | [components](references/components.md), [quality gates](references/quality-gates.md) |
| Improve one area | [implementation](references/implementation-workflow.md) | Only the affected component pattern; prefer the host system over these optional tokens |
| Motion | [motion system](references/motion-system.md), [performance](references/performance.md) | [interactions](patterns/interactions.md), [sidebar](patterns/sidebar.md), [charts](patterns/charts.md) |
| Effects / glass | [effects catalog](references/effects-catalog.md), [glass](references/glass.md), [performance](references/performance.md) | `tokens/effects.css`, `examples/effects.css`, [quality gates](references/quality-gates.md) effects gate |
| Theme | [themes](references/light-dark-themes.md) | [tokens](tokens/semantic.json), [cards](patterns/cards.md), [forms](patterns/forms.md) |
| Responsive | [layout](references/layout-responsive.md), [screens and devices](references/screens-devices.md) | [sidebar](patterns/sidebar.md), [tables](patterns/tables.md) |
| Landing / marketing | [landing](references/landing.md), [hero](patterns/hero.md) | [marketing sections](patterns/marketing-sections.md), [pricing](patterns/pricing.md), `tokens/landing.css`, `examples/landing.html` |
| Polish (final pass) | [quality gates](references/quality-gates.md) polish checklist | [anti-patterns](references/anti-patterns.md), [design rules](references/design-rules.md), [UX writing](references/ux-writing.md) |
| Harden (robustness) | [quality gates](references/quality-gates.md) harden checklist | [UX writing](references/ux-writing.md), [screens and devices](references/screens-devices.md) |

Before acceptance, read the applicable checks in [quality gates](references/quality-gates.md) and [accessibility](references/accessibility.md). For quick rule lookup use [design rules](references/design-rules.md) and [anti-patterns](references/anti-patterns.md); with no approved direction, offer [style directions](references/style-directions.md) and record choices in [the contract template](examples/DESIGN-CONTRACT.template.md). Use [source findings](references/source-findings.md) only to understand research provenance, never as an unverified feature specification.

## Implementation resources

- [Semantic CSS](tokens/design-tokens.css) and independent [light](tokens/light.json) / [dark](tokens/dark.json) palettes are PROPOSED starting points. [Motion tokens](tokens/motion.json) are proposed, not measured source timings. Optional [effects tokens](tokens/effects.css) (glass tiers, measured easings, wide-screen tiers) load after design-tokens.css.
- [Plain CSS/JS dashboard](examples/dashboard.html), [shared patterns CSS](examples/patterns.css), [theme controller](examples/theme.js), [dashboard controller](examples/dashboard.js), [React TypeScript example](examples/Sidebar.tsx), [framework adapters](examples/integration.md), optional [effects classes](examples/effects.css) and [effects demo](examples/effects-demo.html).
- Components: [cards](patterns/cards.md), [charts](patterns/charts.md), [tables](patterns/tables.md), [forms](patterns/forms.md), [modals](patterns/modals.md). Load the relevant file, not the entire collection.

Run the bundled scripts from this skill's folder with `python scripts/ui_lint.py` and `python scripts/contrast_gate.py` (the installer writes the Python command that works on this machine; standard library only).

For risk-sensitive forms/approvals, read [risk actions](references/risk-actions.md). For numerical theme checks, read [contrast gate](references/contrast-gate.md). The optional [SampleApp worked example](references/worked-examples/sample-app.md) demonstrates one governed system; load it only when relevant, never adopt its values implicitly. Preserve DECIDED/RULE labels and qualify source-reported VERIFIED claims.

## Constraints that matter

- Do not replace an existing UI wholesale for a local edit or change business logic to fit an example.
- Use semantic tokens and the host spacing/radius system; map aliases instead of stacking CSS overrides.
- Simple motion uses CSS/WAAPI. Add a dependency only for a concrete capability absent from the existing stack.
- Preserve a readable opaque surface without backdrop-filter, a keyboard path without hover, and immediate completion with reduced motion.
- Avoid animating every card, shifting numbers, or adding decorative blur behind dense data. Never encode status by color alone.
- For a structural migration, keep a recoverable baseline and describe rollback. Do not deploy or modify global Claude configuration automatically.
- Report VERIFIED, OBSERVED, INFERRED, PROPOSED or UNKNOWN as appropriate. Static validation or simulated skill use does not establish runtime model behavior or full accessibility conformance.
