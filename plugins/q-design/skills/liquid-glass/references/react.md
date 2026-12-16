# Path B: bundled React components (experimental)

**Experimental: not compiled or run yet** (§ 6). Path A is the default; use path B only after the user has heard this and still wants it.

Contents: 1. Check the stack · 2. Copy · 3. The four components · 4. Other components · 5. Traps · 6. Not checked here

Source: Liquid Glass UI by Bilal Abdullah Gürşen, https://github.com/bilalgursen/liquid-glass, MIT, archive received 2026-12-16. Full licence chain: `THIRD-PARTY-NOTICES.md` of the plugin.

## 1. Check the stack

React 19, Tailwind CSS 4 and an `@/` alias to the source folder. If one is missing, use path A; do not upgrade a project for an effect. Adding about 570 KB of TypeScript source (uncompressed) is a real cost: say so before copying.

## 2. Copy

1. Copy the folder `assets/react/liquid-glass/` to `components/liquid-glass/` **unchanged, with `LICENSE` and `THIRD-PARTY-LICENSES.txt`**. Never edit, shorten, translate or re-implement these files; the look depends on their constants.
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

## 6. Not checked here

The bundled files are byte-identical to the archive (hashes in the plugin's tests). They were not compiled or run when this skill was made: no Node and no package download was available. After copying, run the project's own type check and build, then look at the page.
