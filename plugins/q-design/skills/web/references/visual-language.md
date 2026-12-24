# Visual language and depth

All defaults here are PROPOSED. Use the existing project scale when present.

Surfaces: canvas → surface → raised surface → floating overlay. Delineate light-theme cards with a quiet border and broad low-opacity shadow. In dark mode, lift luminance and border visibility instead of increasing a black shadow; a 1px border can replace the card shadow entirely (two of the reference demos do this). Use one radius for controls, one for cards, one for dialogs.

## Shadows
Use the two-layer shape (`--q-shadow-2l` in `tokens/effects.css`): a tight 1–2px contact layer plus a wide, soft layer with **negative spread**, e.g. `0 1px 2px <ink 4–6 %>, 0 8px 24px -12px <ink 10–12 %>`. The negative spread keeps the shadow under the element instead of a halo around it. This shape was OBSERVED on four of the five reference demos; the values are PROPOSED. Animate a stronger shadow by fading a pre-drawn pseudo-element, never by transitioning `box-shadow` ([performance](performance.md) § 2).

## Corners
Concentric corners: inner radius = outer radius − padding (clamp at 0). A 20px card with 12px padding holds 8px inner controls. Nested shapes that ignore this look pinched.

## Glass
Three tiers (`solid`, `frosted`, `clear`), layering rules, the five required fallbacks and the contrast check are in [glass](glass.md). Summary: glass is for navigation and controls over a controlled backdrop; data stays on solid surfaces; never glass inside glass, never opacity on a glass parent, never animate the blur. The starter `glass-card` class in examples/patterns.css remains a single bounded 16px blur with a readable solid fallback. Source Cirrel's 30px blur is a research observation, allowed only for the `clear` tier within the [performance](performance.md) budget.

Background lighting should be static by default, clipped to a decorative layer and marked aria-hidden. Maximum one decorative region per view in the starter. If text crosses it, increase surface opacity and retest contrast at the brightest and darkest positions. Provide solid backgrounds for reduced transparency, more contrast and forced colors.

## Text on images (3.0.1)
Text placed on a photo or a busy picture sits on a dark (or light) overlay that fades across the picture, or on a solid band; a bare text shadow is not enough. Measure contrast on the result, at the brightest and the darkest spot behind the text, not on the text colour against the overlay colour alone.

## States
Default, hover, focus-visible, pressed, selected, disabled and pending need separate decisions. Hover uses the interactive surface token and lives inside `@media (hover: hover)`; derive hover/pressed colours from the base colour (`color-mix()`), do not pick them by hand. Focus is a 2px ring with 3px offset (a two-layer ring — surface gap plus accent — reads well on glass) and cannot be replaced by a shadow alone in forced colors. Press shifts at most 1px and does not move adjacent content. Disabled controls retain labels and must be programmatically disabled. A selected row gets a label/checkbox as well as a tint. Hover / focus / pressed values of the reference demos were not measured; all state values are PROPOSED.

Layer scale: base 0, sticky 10, navigation 20, dropdown 30, overlay 40, toast 50. Native dialog uses the top layer; do not attempt to out-z-index it. A tooltip in a clipped table may need a portal, but its ownership/description must remain associated with the trigger.

Light stays where it is: no glow, spot or rim highlight follows the pointer. Movement of a control (magnetic button) and light at the point of a press are separate and allowed.

Optional effects (sheen, glass edge, live ping …): [effects catalog](effects-catalog.md).
