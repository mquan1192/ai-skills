# Path B: bundled React components

Path A is the default. Use path B for real bending of the page or a bundled component. What was tested, and what was not: § 6.

Contents: 1. Check the stack · 2. Copy · 3. The four components · 4. Other components · 5. Traps · 6. Tested

Source: Liquid Glass UI by Bilal Abdullah Gürşen, https://github.com/bilalgursen/liquid-glass, MIT, archive received 2026-12-16. Full licence chain: `THIRD-PARTY-NOTICES.md` of the plugin.

## 1. Check the stack

React 19, Tailwind CSS 4 and an `@/` alias to the source folder. The alias needs `"paths": { "@/*": ["./src/*"] }` in the tsconfig that includes the source, and the same alias in the bundler (Vite: `resolve.alias`). If React or Tailwind is missing, use path A; do not upgrade a project for an effect. Adding about 570 KB of TypeScript source (uncompressed) is a real cost: say so before copying.

## 2. Copy

1. Copy the folder `assets/react/liquid-glass/` to `components/liquid-glass/` **as bundled, with `LICENSE` and `THIRD-PARTY-LICENSES.txt`**. Never edit, shorten, translate or re-implement these files; the look depends on their constants.
2. Copy `assets/react/extras/use-solid-glass.ts` to `components/` and import `assets/react/extras/glass-fallback.css` once, after Tailwind.
3. Import each component from its own file. The upstream index is not bundled, because it also exports components that need packages.
4. `assets/react/extras/example.tsx` shows the card, the badge and the slide together. Its text is placeholder.

Needed by one component only: `glass-sweep.ts`, `glass-gather.ts`, `glass-wave-model.ts`, `glass-wave-renderer.ts` serve `GlassActionButton`. Leave them out when that button is not used.

## 3. The four components

| Component | For | Main props | Set it like this |
|---|---|---|---|
| `GlassActionButton` | One asynchronous action whose result shows on the button | `onAction` (return the real promise), `pendingLabel`, `successLabel`, `errorLabel`, `resetAfter`, `size` `sm` / `md` / `lg` | `material="tinted"` with `bg-*` and `text-*`; not inside other glass |
| `GlassSlideToConfirm` | A deliberate action that a stray tap must not start | `children` (a string), `onConfirm` (return the real promise), `pendingLabel`, `successLabel`, `errorLabel`, `size` | `shimmer={false}`, on an opaque panel |
| `GlassCard` | A small card of controls over an image or motion | `tint` 0–1, `blur` px, `live` when something moves behind it | `tint={solid ? 1 : 0.75}` |
| `GlassBadge` | One short word, about six letters | `tint`, `dotColor`, `speed` | `bg-*` and `text-*` that pass 4.5:1 |

`solid` comes from `useSolidGlass()`. A risky action still needs its own confirmation text and a way back; the slide is not a permission check.

## 4. Other components

Button, tabs, button group, select, menus, popover, dialog, accordion, toast, search, input, date reel, slider, switch and checkbox are **not bundled**: they need `@ui-sdk/core` and `@ui-sdk/react`, which upstream marks as beta (0.1.0-beta.13 in the archive).

Before anything is installed, tell the user in one message: which component, that it downloads files and two beta packages from the internet, that it may overwrite files in `components/liquid-glass/`, and the path A alternative. Run it only after a yes, or give the command to the user:

```bash
npx shadcn@4.24.1 add https://liquidglass.onemorethink.dev/r/<item>.json
```

`<item>` is the upstream name, for example `tabs`, `button-group`, `switch`. Keep the version numbers the install writes; never use `@latest`. The download may be newer than the bundled copy: let it replace the shared files as one set, do not mix two versions, and check the four components again. Without network, build the control with path A.

## 5. Traps

| Trap | Do |
|---|---|
| The default dark card (`tint` 0.62) gives 4.3:1 for white text over white content | `tint={0.75}`: at least 6.5:1 in both themes (`extras/contrast.json`) |
| The shimmer of the slide dims its label to about 2.2:1 (light) and 2.9:1 (dark) | `shimmer={false}`: at least 6.2:1 |
| The components handle reduced motion and missing WebGL2, not reduced transparency | `useSolidGlass()` and `tint` |
| In forced colours the canvas keeps its own colours | `glass-fallback.css` |
| Clear glass over one flat colour looks like a grey pill | `material="tinted"`, or the solid look |
| `sweep` turns the whole page behind a band of colour | Leave it off unless the user asks for it |
| A demo text or link ends up in the app | Write the user's own content |

## 6. Tested

The bundled files are those of the archive, with one change made after this test, on 2026-12-24: `cursorLight` is off in `glass-layer.tsx`, `glass-badge.tsx` and `glass-slide-to-confirm.tsx`, so the rim light does not follow the pointer (light at the point of a press stays). The four components, `use-solid-glass.ts`, `glass-fallback.css` and `example.tsx` were type-checked, built and run on 2026-12-22 in a new `react-ts` Vite project:

- react and react-dom 19.3.1, @types/react 19.3.4, TypeScript 7.1.2
- Vite 8.4.5, @vitejs/plugin-react 6.3.1, tailwindcss and @tailwindcss/vite 4.3.5
- Node 22.24.0; headless Chromium 159 on Linux with software WebGL; no console error

Extra steps that project needed:

- The `@/` alias of § 1.
- `GlassActionButton` only: `glass-wave-renderer.ts` uses a constructor parameter property, which `erasableSyntaxOnly` (on in that template) rejects with TS1294. Set it to `false`; do not edit the file. If the project must keep it on, do not copy `glass-action-button.tsx` and the four files of § 2 that serve it: a copied file is type-checked even when nothing imports it.
- Type check with `tsc -b` (or `tsc --noEmit -p tsconfig.app.json`): in that template a plain `tsc --noEmit` checks no file.

Emulated reduced motion, reduced transparency, more contrast, forced colours and no WebGL2 stayed readable. In forced colours the looping badge can show its word clipped and repeated.

Not tested: Safari, Firefox, real devices and GPUs, performance, server rendering, `sweep`, and the components of § 4. After copying, run the project's own type check and build, then look at the page.
