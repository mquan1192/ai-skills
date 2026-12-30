# Theme engineering

Read tokens/light.json and tokens/dark.json independently. Values are PROPOSED, not claimed measurements. Both use the same semantic keys; do not derive dark by inverting RGB.

## Both themes, always (R-CO5)
Web UI ships light and dark from one token set, with a switch the user can see. A new page or a redesign without both is not finished; only the owner can waive this (gate W5). A local fix in a product that has one theme reports the missing theme and does not add it in the same change. Slides and print are outside this rule: no switch, but they keep the colour lock.

## State model
Preference is auto | light | dark, default auto; the resolved theme is light or dark. `<html data-theme>` holds the resolved theme, `<html data-theme-pref>` the preference. An explicit choice is stored; choosing auto removes the stored value.

Auto follows the sun when the page knows its place, otherwise the operating system:
- `<html data-lat="35.68" data-lon="139.69">` (degrees, north and east positive): light while the sun is above the horizon there. Computed locally from date and coordinates: no network, no location permission, no time-zone handling, correct in polar day and night. Checked once a minute and when the tab becomes visible, so an open tab changes at sunset.
- Set coordinates only for a tool used in one known place (a home panel, an office dashboard): there Auto ignores the light / dark setting of the device, and a person who needs dark all day picks Dark. A site with visitors everywhere leaves them out. Take them from the owner or the config, never guess them, and never put a private address in a public page.

## Switch
All three positions stay visible: a radio group, not a button that cycles and not a menu. Copy the markup from `examples/dashboard.html`, with `examples/theme-switch.css` and `examples/theme.js`.
- `role="radiogroup"` with a name; three native radios, so arrow keys and touch work without code; icon plus word. Under 768 px the words are visually hidden and stay in the accessibility tree.
- Translate the words and the group name. The title of Auto says what it follows: the sun or the device.
- Place it in the top bar or the settings row, also on phones. It is hidden without script, because it could not work; the page then shows the light theme.

## Before first paint
Order in `<head>`: `<meta name="darkreader-lock">`, `<meta name="color-scheme" content="only light">`, `theme.js` as a blocking script (inline with a nonce or hash under a strict CSP), then the stylesheets. No `defer`, no module: a late script shows the wrong theme first. When storage is blocked, the page works and follows auto. With server rendering, set `data-theme` from a cookie when there is one, and do not silence hydration warnings.

## Colours stay the page's own
A page with its own dark theme must not be recoloured by an extension or the browser. Default on:

| Source | Lock | Checked |
|---|---|---|
| Dark Reader | static `<meta name="darkreader-lock">` in `<head>` | 4.9.138, default (dynamic) mode, Chromium: no colour changed in either theme. Filter and static modes: UNKNOWN |
| Automatic dark mode in Chromium | `color-scheme: only light` or `only dark` (CSS and meta). Plain `dark` is not enough: with the device on light, a dark choice is recoloured | forced on, Chromium, device light and dark × both themes: no colour changed |
| Samsung Internet dark mode | none; code cannot switch it off ([screens and devices](screens-devices.md) § 6) | not run |
| Other extensions, high-contrast tools | no common lock | not run |

`q design ui-lint` finds a missing lock (QL29), a `color-scheme` without `only` (QL30) and a late theme script (QL31).

Never block `forced-colors` or a user style sheet: those are accessibility settings. Leave the lock out only when the owner asks for it.

Switching never resets filters, input or navigation, and does not animate every property. A framework that renders the switch after load dispatches `qwd:theme-sync` on `document` once on mount. `theme.js` fires `qwd:theme` on `<html>`: canvas charts redraw on it; SVG coloured by CSS updates by itself.

## Map roles rather than literals
Canvas, surface, raised surface, text, muted text, border, control border, primary/on-primary, focus, positive, warning, danger, chart-series and overlay. State colors must work on their actual composited surface. Disabled contrast is not the same criterion as enabled body text; label exceptions explicitly.

## Colour syntax: `oklch()`, `light-dark()`, `color-scheme`
- Write token values in `oklch(L C H)` when the project allows it: equal lightness steps look equal, so a dark set is built by choosing lightness per role, not by inverting. Keep the hex or `rgb()` value on the line before as the fallback for browsers without `oklch()`; the contrast receipt is computed on the value that actually renders.
- `color-scheme` makes native controls, scrollbars and the canvas follow the theme: `only light` or `only dark` on the root, always the one resolved value, never `light dark`.
- `light-dark(<light>, <dark>)` keeps both values of one role on one line and follows `color-scheme`. The switch works through it too, but the token blocks per `[data-theme]` stay the default here. Fallback: a plain light value first, then a `:root[data-theme="dark"]` override, never a `prefers-color-scheme` block, which would ignore the switch.
- Never put colour literals in components: components read the role tokens only (`q design ui-lint`, QL23).
- A packaged component set that must also render outside the host theme may layer its tokens: the component reads its own token, which falls back to the host role token, which falls back to one default (`var(--kit-ink, var(--role-text, <default>))`). Nothing sets the kit tokens by default; the host sets one to override that role alone. The defaults live in one token file of the kit, not in component styles, so the rule above still holds. PROPOSED, after the OpenUI component libraries ([source findings](source-findings.md)).

## Validation
Check first load, reload after a choice, each switch position by mouse, touch and arrow keys, an OS change while open, an invalid saved value, blocked localStorage and two tabs. With coordinates: just before and after sunrise and sunset, and an open tab that crosses sunset. With Dark Reader on: both themes unchanged. Verify hover/focus, table selection, modal backdrop, form errors, chart legend and skeleton in each theme. Test the same content/viewport to isolate theme differences. Compare screenshots after motion settles. Do not assert theme support because you can force CSS variables on a source page.

WCAG targets: body text 4.5:1; large text 3:1; essential control boundaries/focus indication and meaningful chart distinctions 3:1 where the criterion applies. Composite transparency before calculating contrast. Numerical checks cover token pairs only; browser checks remain necessary over lighting, overlays and charts.

For an explicit role/state gate and missing-role handling, use [contrast gate](contrast-gate.md). Preserve the target mode precedence; SampleApp's session/saved/schedule/OS ordering is one project policy, not a replacement for every application.
