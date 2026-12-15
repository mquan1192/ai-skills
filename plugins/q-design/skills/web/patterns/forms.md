# Inputs, buttons, badges and date controls

Purpose: collect valid information and explain action consequences. Anatomy: visible label, control, helper/format, required indication and error. Buttons use explicit verbs; primary styling marks the main action once per local group. Icon-only buttons have an accessible name that identifies a row when relevant.

Themes: control-border is stronger than decorative card borders; text and placeholder are readable independently. Focus-visible ring persists over error borders. Error, success and warning pair words/icons with color. Disabled uses native semantics; aria-disabled alone requires preventing activation.

Responsive: label above control by default; flexible min-width:0; full-width fields on mobile. Do not reduce input font size to make long content fit; on mobile keep inputs at 16px or more so iOS does not zoom on focus. Submit/cancel order is consistent across dialogs. Touch targets aim at 44px where density permits.

States: default, hover, focus, filled, required, invalid, disabled, pending, success. Keep values while pending; reserve button width, use aria-busy where appropriate, and prevent duplicate submissions through existing handlers. Inline validation must not replace business/server validation or clear user input unexpectedly.

Date picker: prefer a labeled native date input if it meets requirements. For a custom picker use a tested calendar grid primitive: keyboard arrows, month navigation, selected/today distinction, disabled dates, locale and range error. Do not build only a clickable calendar image. Source date-picker details were not established; this is PROPOSED guidance.

Motion: border/background feedback 120–180ms; avoid shaking an invalid field. Tooltip/error expansion must not hide the submit action or depend on animationend. Reduced motion completes immediately.

Implementation: examples/dashboard modal shows a native select and explicitly local report preference. Use host form library/validation when present. Reference: the Cirrel settings screens and the other demos' DOM controls. Presence measured; unsubmitted validation workflows UNKNOWN.

For an explicit button risk taxonomy, row/confirmation emphasis and aria-disabled guards, see [risk actions](../references/risk-actions.md). Use the target's approved styles; SampleApp values are optional worked-example data.

Effects: E-BTN-1…4 (hover, press, busy, sheen), E-INP-1 focus, E-INP-2 error reveal, E-SW-1 switch — see [effects components](../references/effects-components.md). Optional.
