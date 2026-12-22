# Frontend checklist

Numbers are plain numbers of this file, not codes of a rule pack: do not cite them in a review report that expects pack codes. "Source" is a key of the table at the end. "Run" names the version in which the row was proved with a tool; a row without it was only compared with its source.

## Server and browser

| No | Rule | How to check | Source |
|---|---|---|---|
| 1 | Access: every server action and route handler checks the caller and the record itself. The browser can call an action without the page that shows its button. | POST to the action without a session: refused. Run: Next.js 16.5 ran an unprotected action from `curl` | NEXT data-security; REACT use-server |
| 2 | Proxy or middleware is a first filter only. Check again next to the data. | Remove the proxy file for one test: the data stays closed | NEXT authentication |
| 3 | Props of a client component travel in the page, also the fields nobody shows. Select fields on the server. | Search the HTML for a hidden field. Run: a `passwordHash` in the object was in the HTML, Next.js 16.5 | NEXT data-security |
| 4 | A secret read inside a client component is missing from the script but is printed into the server HTML. Read it in server code and add `import 'server-only'`. | Search the HTML, not only the script. Run: Next.js 16.5 | NEXT environment-variables |
| 5 | A public variable is fixed at build time and must be written out in full: `process.env.NEXT_PUBLIC_X`. A computed name gives `undefined` in the browser. One image for several environments needs another way. | Search the code for `process.env[` | NEXT environment-variables |
| 6 | Vue and Nuxt on the server: state at the top of a module lives across requests and users. Use `useState` (Nuxt) or a store made for each request. | Load the page twice with `curl`. Run: the shared counter went up, `useState` did not, Nuxt 4.7 | VUE ssr; NUXT state-management |

## State and forms

| No | Rule | How to check | Source |
|---|---|---|---|
| 7 | Owner of each value: server data in the data library or loader, view state that a link should carry in the URL, form state in the form, the rest in the nearest component. | Search for an effect that only sets state. Run: `react-hooks` 7.1 reports it (`set-state-in-effect`) | "do not copy" REACT you-might-not-need-an-effect; the rest is general practice |
| 8 | A request in an effect drops the late answer (a flag or `AbortController` in the cleanup). | Two quick changes with a slow first answer. Run: the lint rules above do not report it | REACT you-might-not-need-an-effect |
| 9 | Validate on the server even when the browser did. | Send the request without the page | ASVS 2.2.2 |
| 10 | Keep what the user typed after an error. React resets uncontrolled fields when a form `action` returns without an error thrown, also when it returns a validation message. | Submit a wrong value, look at the other fields | REACT form; WCAG 3.3.7 |
| 11 | Do not block paste or the password manager, also in password and code fields. | Paste into each field | WCAG 3.3.8 |

## Versions

| No | From | What changed | How to check | Source |
|---|---|---|---|---|
| 12 | Next.js 15 | `fetch` and `GET` route handlers are not cached by default. | Call twice after a build. Run: `GET` gave a new value, 16.5 | NEXT version-15 |
| 13 | Next.js 16 | `params`, `searchParams`, `cookies()`, `headers()` are async only. Without `await` a field is `undefined`, with no error in a JavaScript build. | Run: 16.5 | NEXT version-16 |
| 14 | Next.js 16 | `next lint` is gone and `next build` does not lint. An old `lint` script fails with "no such directory". | Run: a build with an ESLint error ended with 0, 16.5 | NEXT version-16 |
| 15 | Next.js 16 | `middleware` is deprecated; use `proxy.ts` with an exported `proxy`. It runs on Node.js only, so an Edge middleware stays. Both files together stop the build. | Run: 16.5 | NEXT version-16 |
| 16 | Next.js 16 | `revalidateTag(tag, 'max')` needs the second argument. Use `updateTag` in a server action when the user must see the own change at once. | Type check | NEXT version-16 |
| 17 | React Compiler 1.0 | No `useMemo` or `useCallback` by habit; do not remove old ones without a test. The compiler skips a component in silence when it writes a ref during render or has an `eslint-disable` for a hooks rule. | Look for `compiler-runtime` in the output. Run: 1.0.0 | REACT react-compiler |
| 18 | Vue 3.5 | Destructured `defineProps` stays reactive; a destructured `reactive()` does not (use `toRefs`). `watch(total)` on a destructured prop does not compile: write `watch(() => total, …)`. | Run: 3.5.48 | VUE props, reactivity-fundamentals |
| 19 | Nuxt 3 and 4 | `$fetch` in `setup` runs on the server and again in the browser: use `useFetch` or `useAsyncData`. `$fetch` belongs in event handlers. | Count the calls. Run: 2 against 1, 4.7 | NUXT data-fetching |
| 20 | Nuxt 4 | `data` of `useFetch` is shallow: a changed nested field does not reach the screen. Replace the whole value, or set `deep: true`. | Run: 4.7 | NUXT use-fetch |
| 21 | Angular 21, 22 | Zoneless is the default from 21 and `OnPush` from 22. A plain field changed in a timer or a subscription does not update the view: use a signal. After an upgrade `Eager` keeps the old strategy; `Default` is deprecated. | Run: 22.3, timer | NG zoneless, skipping-subtrees, changelog |
| 22 | TypeScript 7 | It is the newest on npm, but `typescript-eslint` 8.77, `eslint-config-next` 16.5 and Angular 22 accept only versions below 6.1. | `npm view <package> peerDependencies` | registry |

## Speed

Targets are in `/q-design:web`, `references/performance.md`; they are not repeated here.

| No | Rule | How to check | Source |
|---|---|---|---|
| 23 | LCP: the image is in the first HTML, with high priority and never lazy. In Next.js 16 `priority` is deprecated; use `loading="eager"` with `fetchPriority="high"`. | Read the server HTML | NEXT image; WEB |
| 24 | INP: change the screen first, yield, then do the heavy work. | Trace of one click | WEB |
| 25 | CLS: reserve the space of images, ads and late blocks. | Trace of a load on a slow network | WEB |

## Tests

| No | Rule | How to check | Source |
|---|---|---|---|
| 26 | Playwright: `await expect(locator).toBeVisible()` waits; `expect(await locator.isVisible())` looks once. Without `await` the check stops when the test ends. | Lint rule `no-floating-promises`. Run: 1.66 | PW |
| 27 | Tests share no data and no order; accounts come from the project's fixtures. | Run one test alone | PW |

## Sources

All read on 2026-12-22; the sentences here are our own.

| Key | Source | Licence | Read at |
|---|---|---|---|
| NEXT | [next](https://github.com/vercel/next.js), docs inside the npm package | MIT | 16.5.3 |
| REACT | [react.dev](https://github.com/reactjs/react.dev) | CC BY 4.0 | 3d9862b |
| VUE | [vuejs/docs](https://github.com/vuejs/docs) | CC BY 4.0 | f66b582 |
| NUXT | [nuxt](https://github.com/nuxt/nuxt) | MIT | 994c1a8 |
| NG | [angular](https://github.com/angular/angular) | MIT | cf127ef |
| PW | [playwright](https://github.com/microsoft/playwright) | Apache-2.0 | 3e38e4b |
| WCAG | [WCAG 2.2](https://github.com/w3c/wcag) | W3C Document | d319a6c |
| ASVS | [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS) | CC BY-SA 4.0 | 55c2dab |
| WEB | [web.dev](https://github.com/GoogleChrome/web.dev), frozen in 2023 | CC BY 3.0 | a64d870 |
