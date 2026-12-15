# A parameterized contrast gate

Use the target's existing contrast tooling first. For simple role pairs, [scripts/contrast_gate.py](../scripts/contrast_gate.py) provides a dependency-free Python implementation using sRGB relative luminance. It accepts #RRGGBB role values, explicit thresholds, and optional alpha composites. It is not a full CSS renderer, DTCG implementation, accessibility auditor or publisher.

## Input contract

A JSON input contains name, scope, modes (each mode maps role names to hex values), checks, and optional composites. Every check identifies foreground/background role or literal color plus minimum ratio. Every composite identifies a surface role, alpha, backdrop list, foreground roles and minimum. RequiredRoles can record mandatory roles; a missing value remains incomplete instead of being guessed.

Example schema fragments (choose values from the target system rather than this reference):

```json
{"checks":[{"id":"body-text","foreground":"text","background":"surface","minimum":4.5}],
 "composites":[{"id":"chrome","surface":"surface","alpha":0.8,"backdrops":["#000000","#FFFFFF"],"foregrounds":["text","muted"],"minimum":4.5}]}
```

This fragment is intentionally a schema illustration, not an installable palette or a claim of project approval. Supply the modes and name when running the gate. Example adoption data lives only in the optional SampleApp snapshot fixture.

Run `python "<skill dir>/scripts/contrast_gate.py" input.json --output receipt.json` (`<skill dir>`: the skill's "Base directory"). Exit 0 means all specified modeled checks passed, 1 means failed pairs, and 2 means incomplete/schema/input error. Receipt includes input SHA256, scope, mode, computed ratios, thresholds and missing roles. Prefer the project's own equivalent tool; Python is optional for the design workflow.

## Choose the right checks

Text/muted on actual canvas/surface/selected/tinted backgrounds; action label on normal/hover fill; action used as a link on its actual surface; essential boundaries and focus against the adjacent background/halo; status text; and dangerous action label/hover. Test both modes and every used state. General text thresholds are 4.5:1, with a 3:1 exception for qualifying large text. Relevant non-text contrast targets are 3:1. A stricter target or disabled-text threshold can be a project RULE; do not misstate it as a universal WCAG requirement for inactive controls.

Composite alpha over the actual backdrop before testing text. Unknown-backdrop extrema (#000/#FFF) are useful stress tests for an assumed solid translucent surface, not proof that every real layered/blurred image or gradient is safe. If those tests fail, prefer an opaque surface or a target-approved alpha adjustment, then inspect actual rendering. Do not silently rewrite a source project's tokens to make a receipt green.

A configured gate may block theme publication only when that product has adopted the policy and supports it. Do not publish automatically after a pass. A missing onAccent or unresolved alias is incomplete, not a license to choose a convenient color. A numerical PASS covers only the listed modeled pairs, not keyboard behavior, all graphics or full WCAG conformance.

Normative context: [WCAG contrast minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) and [non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html). Keep project-specific policy separate from the criterion's scope and exceptions.

## Colour as background + text pairs

Declare every colour as a pair: the text (or icon, border) role together with the background role it sits on, one `checks` entry per pair and per state or mode. Measure each pair on its own; one passing pair says nothing about another. A body-text pair under 4.5:1 is reported even when the brand specification asks for it, with the pair named. The gate already does this: each check measures its own foreground/background roles, `requiredRoles` marks mandatory ones, and a missing role stays INCOMPLETE. No script change was needed (idea: shadcn/ui, MIT). Pair the gate with the [edge-case matrix](components.md) so disabled, error and empty states have a pair too.
