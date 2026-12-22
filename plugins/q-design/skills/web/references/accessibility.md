# Accessibility acceptance

Target WCAG 2.2 AA. Token contrast checks are partial evidence, not conformance certification.

- Landmarks, skip link, meaningful heading order and current-page navigation. Icon controls need accessible names. Preserve visible labels in compact modes. Icons are SVG with `aria-hidden`, not emoji or Unicode symbols.
- Keyboard: every operation reachable; logical Tab order; no positive tabindex; no trap outside a modal; Escape closes transient UI; focus returns to its opener. Visible focus must not be covered by sticky bars.
- Hover and focus are equivalent: anything revealed on hover (row actions, tooltips, card details) is also revealed on `:focus-visible` / `:focus-within`, and on touch screens it is visible without hover.
- Native dialog or tested modal: accessible title, initial focus, background inertness, contained Tab, close control and return focus. Do not add aria-modal to an ordinary div without implementing the behavior.
- Text ≥4.5:1 unless large text qualifies for 3:1. Test controls/indicators against adjacent surfaces. Success/error need words or icons with names, not color alone. Hover, selected and validation states count too. Text on glass is checked as a composite over the real backdrop ([glass](glass.md) § 4).
- Forms: label, description, required state, inline error with aria-describedby and aria-invalid. Announce a submit result without moving focus unexpectedly. Existing business validation remains authoritative.
- Charts: text summary, named graphic and data table/download when appropriate; keyboard equivalent for important hover values. Do not announce every live tick. Pause repetitive auto-updates when needed; separate the displayed sample's freshness from a live badge.
- Tables: caption, th scope, aria-sort on active sort header. Row actions name their record. Selection counts and bulk actions are exposed. Scroll region is keyboard reachable when necessary.
- Tooltips appear on focus and hover, dismiss with Escape, remain while pointer crosses their content if interactive; a tooltip cannot contain an essential action. Toast: role=status for ordinary result, alert only when urgent; allow sufficient time or a persistent history for actions.
- Target size: WCAG 2.2 minimum is generally 24×24 CSS pixels with exceptions; starter controls aim for 44px where density permits; touch platforms expect 44×44pt (iOS) and 48×48dp (Android) with ≥8px spacing. Do not declare a failure on target size without evaluating exceptions and spacing.
- User preferences: respect `prefers-reduced-motion`; `prefers-reduced-transparency: reduce` and `prefers-contrast: more` switch glass to solid surfaces (stronger borders for more contrast); `forced-colors: active` uses system colours without blur or shadow. Support for the transparency query varies by browser, so solid surfaces must also be reachable without it.
- Test forced colors, 200% zoom, 320px reflow and text spacing. Test with a screen reader if available, and state explicitly if unavailable.

## Test table

Run the rows that the change touches and report by criterion number. Own wording; the exceptions of each criterion apply (WCAG 2.2, w3.org/TR/WCAG22).

| SC | Level | Test | Pass |
|---|---|---|---|
| 1.4.3 / 1.4.11 | AA | `q design contrast-gate` on every text and control pair, both themes | text 4.5:1; large text, control edges and states 3:1 |
| 1.4.10 | AA | page at 320 CSS px wide | nothing lost, no sideways page scroll; a data table or map may scroll in its own box |
| 1.4.13 | AA | hover, then focus, every tooltip | Escape closes it without moving; the pointer can enter it; it stays until the user leaves |
| 2.1.1 / 2.1.2 | A | do the whole task with the keyboard only | every action works; focus can always move on |
| 2.4.7 / 2.4.11 | AA | Tab through with sticky bars on screen | focus ring visible; the focused control is never fully covered (set `scroll-padding`) |
| 2.5.7 | AA | sorting, slider, kanban, column resize, map | whatever a drag does also works with single clicks or taps |
| 2.5.8 | AA | measure targets under 24 × 24 px | a 24 px circle centred on each touches no other target or its circle |
| 3.1.1 / 3.1.2 | A / AA | `lang` on `<html>` and on passages in another language | present and right |
| 3.2.6 | A | help link, contact or chat across pages | same order relative to the other content |
| 3.3.7 | A | multi-step form | data given once is filled in or offered, not typed again |
| 3.3.8 | AA | sign-in, reset, one-time code | paste and password managers work; no puzzle or memory test without another way |
