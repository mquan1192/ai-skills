# Implementation workflow

1. Identify the affected component and its callers, state, handlers and design tokens. Read existing tests and UI primitives before choosing code. Record preserved behavior, e.g. invoice sort order, validation and submit contract.
2. Make acceptance concrete: specified theme/viewports, focus path, empty/error states and reduced motion. For new UI sketch hierarchy and choose a suitable variant; for existing UI use its established visual language.
3. Map tokens locally. If the project already has --surface or Tailwind semantic classes, adapt names instead of adding a second parallel design system. Keep component APIs stable.
4. Implement the smallest usable slice. Use CSS for state feedback, the host's dialog/dropdown primitives, responsive content-driven breakpoints and existing icon/chart libraries. Confirm permission before adding consequential dependencies or external services.
5. Verify browser behavior against baseline: theme reload, keyboard, mobile overflow, transient overlays, animation interruption, reduced motion and console errors. Run relevant lint/typecheck/tests required by the repository. Do not claim checks that did not run.
6. Review the diff for accidental data/handler/routing changes. For a structural migration, retain old implementation or a commit baseline and give a direct rollback procedure. Do not automatically commit, push, install globally or deploy.

## Common adaptations
React: preserve controlled values, key identity, refs and effect cleanup. Type script events/props and do not disable lint to hide stale closures. Theme init must happen before first paint using the host SSR/CSP approach.
Plain HTML/CSS: semantic elements and event listeners; abort/remove listeners when views are removed. Native dialog reduces focus implementation risk.
Tailwind: use existing config/version; map colors to CSS semantic variables. Version 3 uses theme.extend, version 4 uses @theme where appropriate. Do not paste a v4 configuration into a v3 project. See ../examples/integration.md.
Other frameworks: keep theme resolution outside component rerenders; map state to tokens; preserve the framework's route/data lifecycle. Examples are references, not drop-in rewrites for every app.

## Removing an effect

An effect that listens or keeps time must undo itself when its element leaves the page; otherwise it keeps running for a view that is gone. Undo these in the place where they were set up:

- listeners added to `window` or `document` (a listener on an element inside the removed part goes with it);
- `setInterval`, and every `setTimeout` still waiting;
- `requestAnimationFrame` loops;
- `ResizeObserver`, `IntersectionObserver`, `MutationObserver`;
- `matchMedia` change listeners (theme, reduced motion).

Collect the undo steps in one list as they are created and run the whole list on removal. A value shown on screen has one owner: the script writes it to the DOM or the framework state does, never both. Keep `.q-fx-*` rules as plain CSS under their class names; rewritten as utility classes they lose their durations and easings.

| Host | Set up | Undo | Checked |
|---|---|---|---|
| Plain HTML | when the part is added | when it is removed; one `AbortSignal` passed to every `addEventListener` removes them together | used by `examples/micro-interactions.js` |
| React | `useEffect` | the function the effect returns | API as documented; not run in a project |
| Vue | `onMounted` | `onBeforeUnmount` | API as documented; not run in a project |
| Svelte | `onMount` | the function `onMount` returns | API as documented; not run in a project |

The functions in `examples/micro-interactions.js` do this in `destroy()`: the markup returns to rest and what the user has done stays.

Test: add and remove the part twice; nothing may run double and no timer may fire afterwards. React's development `StrictMode` does this by itself: it mounts a component twice, so a missing undo shows as doubled behaviour. In the report, list the effects used, what was changed in them and what could not be checked.
