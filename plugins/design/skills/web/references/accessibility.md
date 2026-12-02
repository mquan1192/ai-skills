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
