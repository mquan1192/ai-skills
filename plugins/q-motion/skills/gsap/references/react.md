# GSAP in React

## Contents
1. Install 2. useGSAP 3. gsap.context in useEffect 4. Events and timers 5. Strict Mode and routes 6. SSR

## 1. Install
- Use the project's own installed packages (`gsap`, and `@gsap/react` for the hook). Do not add or upgrade a package without the user's say; pin the version in the lock file.

## 2. useGSAP
- `useGSAP(() => { gsap.to(".box", { x: 100 }); }, { scope: containerRef })` creates a context, scopes selectors to the container and reverts everything on unmount. Register it once: `gsap.registerPlugin(useGSAP)`.
- Pass dependencies in the config (`{ scope, dependencies: [value] }`) when the animation must re-run; leave them out for a one-time intro.

## 3. gsap.context in useEffect
When the hook is not available:
```jsx
useEffect(() => {
  const ctx = gsap.context(() => {
    gsap.from(".item", { opacity: 0, y: 12, stagger: 0.05 });
  }, rootRef);
  return () => ctx.revert();
}, []);
```
Use `useLayoutEffect` when the start state must be set before the first paint, to avoid a flash. The checker (rule G04) reports an effect that animates but returns no cleanup.

## 4. Events and timers
- A tween made later (click handler, timeout) lives outside the context and is not reverted. Wrap the handler with `contextSafe` (from `useGSAP`) or call `ctx.add(() => …)`.
- Remove listeners and clear timers in the same cleanup.

## 5. Strict Mode and routes
- In development React runs effects twice; an effect with cleanup is correct under it, one without shows doubled animation. Treat doubled animation as a missing cleanup, not as a Strict Mode problem.
- Do not animate state through React state on every frame; animate the DOM node with GSAP and keep React state for the logical state (open / closed).

## 6. SSR
- Touch `window`, `document` and ScrollTrigger only inside effects or the hook, never at module top level in a server-rendered app.
- The first server render must be visible without script; start states are set in the effect.
