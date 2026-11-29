# SampleApp: one worked example, never a default

## Scope and provenance

SampleApp is a fictional governed system, rewritten with neutral names from a private UI rules snapshot. Q-WebDesign did not read the underlying source files. The structured [snapshot fixture](../../examples/sample-app-snapshot.json) preserves all 19 light/dark role rows (20 names including the accent/info alias) and their reported labels. It is data for study, not an imported stylesheet.

- VERIFIED here means **reported as read from source in the supplied snapshot**. It is not independently VERIFIED by this research. Direct source verification requires file/revision receipts.
- DECIDED means a reported SampleApp owner choice.
- RULE means a reported project process policy.

Read the target project's approved palette, fonts, tokens, component library and governance first. Its design wins on conflict. Ask only for decisions absent from available project files/context. If it has no approved design, propose a small set of appropriate options with contrast receipts, then let the owner choose before applying a visual direction. Do not apply SampleApp because this example exists.

## What this example teaches

A complete system connects semantic roles and mode pairs to button risk, focus, status messages, contrast gates, typography, responsive behavior, motion, glass fallback and publication policy. Independent action/onAction, error/onError and accent roles avoid per-component hex overrides. Role names can be mapped into a different project without adopting this example's mint, gold, fonts or radius.

Risk hierarchy: a low-emphasis destructive affordance in a row can open a confirmation where the destructive choice is explicit. Warning-outline can distinguish a reversible override from deletion. Classify the real effect using the host product's policy; an operation named Archive is not universally irreversible. Enforce actual permission/validation/version checks in existing application services, not by button color.

Status needs words and an icon/dot as well as color. Action and success remain separate roles; SampleApp's deliberate mint/lime distinction is a project choice, not a WCAG requirement that every app use different hue families.

Glass requires a controlled composite or an opaque fallback. Native/reduced transparency/forced-color fallbacks must preserve labels and boundaries. A nominal alpha is not a contrast receipt. Inspect actual layers, not only a root token.

Motion must leave content visible without JS, in print and under reduced motion. Excluding the first viewport and LCP imagery from decorative reveals is portable reasoning. The one-island/512-byte budget, reveal timing, grid sizes and font choices are SampleApp-specific constraints.

A non-modal desktop detail panel should not trap focus; a real approval modal should. Determine modality from the flow. Draft/preview/versioned publish/rollback, integer minor-unit money storage, scope indicators and step-up flows are worked business policies. Adopt only where the target already supports or explicitly requests those contracts; do not invent a backend or edit business logic for a UI task.

## Parameterization and adoption record

The fixture parameterizes colors by role and mode, font names/delivery, type ranges/line heights, spacing, radius, dimensions, target sizes, blur/alpha, focus geometry, durations/easing/stagger, breakpoint/layout policies, motion budget and theme precedence. Keep these names in project configuration; components consume semantic tokens. Do not paste literal snapshot values into the global starter tokens.

Before using any subset, write an adoption note: target project; approved-design source; selected principle/parameters; accepted deviations; owner decision source; contrast receipt; affected state/viewport checks. Preserve existing approved choices. No choice is inferred merely from including this file in the skill.

## Open issues in the supplied snapshot

onAccent is named by the gate but has no value in the table. Do not fabricate it. The small type floor depends on root font size. The transform/opacity-only motion rule and explicit color/shadow feedback need a scope interpretation confirmed by the target owner. Reveal token 600ms and home-pattern 900ms can be distinct parameters, not necessarily a contradiction. Contrast ratios quoted in prose must be recomputed from the actual pair and state; the study receipt does not prove deployed-site conformance.

## Related method

Read [project design contract](../project-design-contract.md), [risk actions](../risk-actions.md), and [contrast gate](../contrast-gate.md) only when those concerns are relevant.
