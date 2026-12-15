# Modal and drawer

Purpose: a focused task requiring the current page context. Anatomy: backdrop, accessible title, content/form, dismiss control and clear actions. For simple details, a panel may be less disruptive than a modal.

Themes: surface-raised, text, control borders and overlay are independently mapped. The scrim must not be the only boundary. Never blur the body text to manufacture depth. Dialog top-layer behavior supersedes the ordinary layer scale.

Responsive: clamp width to viewport minus gutters, max-height with internal scrolling, actions remain reachable. On mobile a drawer can use the same native dialog behavior while changing its visual geometry. Account for browser chrome/safe area; use dynamic viewport units with fallback.

States/lifecycle: closed → open with initial focus → valid/invalid/pending → cancel or completed → focus returned to opener. Native dialog.showModal provides background inertness and focus containment. Use the host's mature modal if present. Clicking backdrop to dismiss is optional; dangerous/unsaved work must follow host discard rules.

Motion: open uses transform/opacity for 280ms; interruption and close must not leave an invisible focus trap. The example closes immediately via native dialog and only animates opening. An exit animation is optional: either the CSS-only close of E-MOD-2 (`@starting-style` + `transition-behavior: allow-discrete`, instant where unsupported) or a cancellable state machine — never an arbitrary delayed close. Reduced motion shows final state; no event listener requires an animation event to finish.

Accessibility: aria-labelledby points to a real heading. Escape cancels unless a documented application constraint requires a confirmation. Restore focus to a surviving sensible control if opener is removed. Test Tab/Shift+Tab wrapping and that background is not reachable.

Implementation: dashboard.html + dashboard.js include a native dialog and a mobile navigation dialog, with no backend. Source modal interaction is UNKNOWN when not opened; screenshots of a source detail route count only for that route. Reference: Cirrel product detail snapshots; business form inventory in Ledge/Coffer. All lifecycle guidance here is PROPOSED.

Modality is a flow decision: a non-modal detail side panel must not inherit the focus trap of an approval modal. Read [risk actions](../references/risk-actions.md) before changing approval/step-up/versioned workflows; preserve existing business contracts.

Effects: E-MOD-1 entrance, E-MOD-2 CSS-only exit, E-MOD-3 scrim, E-SB-2 drawer — see [effects components](../references/effects-components.md). Optional.
