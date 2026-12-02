# Theme engineering

Read tokens/light.json and tokens/dark.json independently. Values are PROPOSED, not claimed measurements. Both use the same semantic keys; do not derive dark by inverting RGB.

## State model
Preference is light | dark | system; resolved theme is light | dark. Resolve explicit preference first, then system. Before first paint, set data-theme and color-scheme on the root; execute a small inline initializer under the project's CSP policy (nonce/hash or an approved blocking script). If storage access fails, keep the page functional with system preference. SSR should align its initial markup with a saved cookie when available; avoid a server-rendered button label that assumes a different theme. Do not disable hydration warnings to hide inconsistency.

The example theme controller listens to matchMedia changes only effectively when preference is system and handles storage events across tabs. Switching theme never resets filters, input or navigation. It intentionally avoids animating all CSS properties during the switch. Charts must re-resolve their palette; canvas rendering needs an explicit redraw whereas CSS-colored SVG updates naturally.

## Map roles rather than literals
Canvas, surface, raised surface, text, muted text, border, control border, primary/on-primary, focus, positive, warning, danger, chart-series and overlay. State colors must work on their actual composited surface. Disabled contrast is not the same criterion as enabled body text; label exceptions explicitly.

## Validation
Check initial load, reload after a choice, system preference before load, system changes while open, invalid saved preference, blocked localStorage and two tabs. Verify hover/focus, table selection, modal backdrop, form errors, chart legend and skeleton in each theme. Test the same content/viewport to isolate theme differences. Compare screenshots after motion settles. Do not assert theme support because you can force CSS variables on a source page.

WCAG targets: body text 4.5:1; large text 3:1; essential control boundaries/focus indication and meaningful chart distinctions 3:1 where the criterion applies. Composite transparency before calculating contrast. Numerical checks cover token pairs only; browser checks remain necessary over lighting, overlays and charts.

For an explicit role/state gate and missing-role handling, use [contrast gate](contrast-gate.md). Preserve the target mode precedence; SampleApp's session/saved/schedule/OS ordering is one project policy, not a replacement for every application.
