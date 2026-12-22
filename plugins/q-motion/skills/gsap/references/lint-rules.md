# Rules of `q motion gsap-lint`

Run `q motion gsap-lint PATH` (file or folder; `.js .jsx .ts .tsx .mjs .html .htm .vue .svelte`; `node_modules`, `dist` and `build` are skipped). FAIL makes exit code 1; CHECK needs a look. It reads text only: it does not run the page and cannot prove smoothness.

| Rule | Level | Fires when | Fix |
|---|---|---|---|
| G01 | CHECK | a tween (`gsap.to/from/fromTo/set`, or on a timeline) has `width`, `height`, `top`, `left`, `right`, `bottom`, `margin*`, `padding*` | animate transforms; or Flip |
| G02 | CHECK | the file animates and has neither `prefers-reduced-motion` nor `matchMedia` | `gsap.matchMedia` branch, see `performance.md` § 4 |
| G03 | FAIL | `scrollTrigger:` / `ScrollTrigger.create` / `new ScrollTrigger` without `registerPlugin(… ScrollTrigger …)` | register once |
| G03 | CHECK | the same, but the file imports `gsap` or `ScrollTrigger` from a module of the project (`"@/lib/gsap"`) | open that module: it must call `registerPlugin(ScrollTrigger)` |
| G04 | CHECK | `useEffect` / `useLayoutEffect` animates with no `revert`, `kill`, `gsap.context` or `matchMedia`; `useGSAP` with a listener or timer but no `contextSafe` | `react.md` |
| G05 | FAIL | a URL that loads gsap or ScrollTrigger (`src=`, `import`, `from`, `importScripts`, import map), or `gsap@latest`; a link to the documentation is fine | install and pin the package |
| G06 | CHECK | `repeat: -1` and no `kill`, `pause`, `revert`, `paused`, `context`, `matchMedia`, `useGSAP` in the file | keep a handle; stop it |
| G07 | CHECK | `duration:` above 2, except in a tween or timeline with `scrub` (there it is only a proportion) | shorten, or comment why |
| G08 | CHECK | `markers: true` | remove |

Limits: the check is by pattern, per file, so it cannot follow an import. An unquoted `src=https://…` in HTML is missed. G06 passes when anything in the file could stop the loop; G01 sees only object literals written inside the call.

Suppress one finding: `// gsap-lint: ignore G07` on the same line or the line above. Say why in the hand-over.
