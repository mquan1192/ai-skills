# Integrating the independent patterns

All examples are original PROPOSED code. The dashboard runs offline without fonts, images, libraries or a backend. It demonstrates the theme switch, rail, drawer, range change, sorting/filtering, empty results and a native modal. It is not a production form/data architecture.

## Plain HTML/CSS
Serve `examples/` together with sibling `tokens/` from a local static server, then open dashboard.html. Or copy the standalone Demo directory from the delivery. Put token CSS before component CSS. In `<head>` keep the order of the samples: colour lock, `color-scheme` meta, `theme.js`, then the stylesheets; adapt the script to the project's content-security policy. `theme-switch.css` styles the three-position switch, `prose.css` running text. For a tool used in one known place, set `data-lat` and `data-lon` on `<html>`; otherwise auto follows the operating system.

## React / TypeScript
Map tokens to host aliases, copy only the relevant CSS, and use Sidebar.tsx as a desktop shell reference. Preserve the host router (replace anchors with its link component), existing events/controlled inputs and test IDs. Provide a mobile drawer using the project's accessible primitive; the TSX file explicitly covers desktop only. The plain dashboard provides a native dialog example. Give IDs a useId-derived prefix when rendering multiple shells. Load `theme.js` in the document head, outside React; on mount of the switch run `document.dispatchEvent(new Event('qwd:theme-sync'))` so the right position is checked. For SSR read the theme reference first. Add no React dependency to a project that uses another framework.

## Tailwind (only if already installed)
For v3, map semantic roles rather than pasting palette literals:

```js
// Merge into the existing config; do not replace the rest of theme/plugins.
export default {theme: {extend: {colors: {
  canvas: 'var(--q-canvas)', surface: 'var(--q-surface)',
  ink: 'var(--q-text)', muted: 'var(--q-text-muted)',
  primary: 'var(--q-primary)', 'on-primary': 'var(--q-on-primary)'
}}}};
```

These raw CSS variable values do not enable Tailwind opacity modifiers automatically. Use explicit semantic translucent tokens when needed. For v4 map the same roles with @theme inline according to the installed version's conventions. data-theme controls the variables independently of Tailwind's dark variant; do not mix two conflicting sources of theme truth.

## Other frameworks
Move the controller into the framework's lifecycle with listener cleanup. The semantic role/state contract is framework independent; do not port document.querySelector code into a reactive app as a second state source. Use the host chart/forms/dialog libraries and map their theme APIs to these roles.

## Scope and rollback
For an existing app, map aliases at a component boundary first. Compare before/after in both themes, preserve functional tests and keep the previous implementation available through the project's normal version history. Do not globally import the example CSS reset into an established app without reviewing its scope.

## Optional theme reveal

If the target has approved a circular transition, explicitly load theme-reveal.css and import revealTheme from theme-reveal.js. Pass the existing theme commit as the callback and approved durationMs/easing; origin can be the pointer coordinates or omitted for the viewport center. Keep preference resolution/persistence in the existing controller. This callback is visual only, not a place for a write or navigation. The helper handles unsupported View Transitions, reduced motion and superseded requests. Neither this recipe nor the SampleApp snapshot is imported into the starter automatically.
