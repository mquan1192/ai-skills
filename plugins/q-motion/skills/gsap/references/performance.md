# Performance and reduced motion

## Contents
1. Cheap and expensive properties 2. Layout thrash 3. will-change and layers 4. Reduced motion 5. Ticker and visibility 6. Measure

## 1. Cheap and expensive properties
- Cheap (compositor): `x`, `y`, `scale`, `rotation`, `opacity`. Costly: `width`, `height`, `top`, `left`, margin, padding, font size, box-shadow blur on many elements, `filter: blur` on large areas.
- To change size, animate `scale`, or use Flip (measure, change the layout once, animate the difference with transforms).

## 2. Layout thrash
- Do not read layout (`offsetHeight`, `getBoundingClientRect`) and write styles in turn inside a tick or a loop; read all first, then write.
- Do not create tweens per scroll or mouse event; use `quickTo` or a trigger.
- Keep the number of simultaneously moving elements low; animate a wrapper instead of every child when the look allows.

## 3. will-change and layers
- GSAP applies 3D transforms where useful; adding `will-change: transform` everywhere uses memory and can blur text.
- Set `will-change` only on an element that is about to animate for a long time, and remove it after (`clearProps: "willChange"`). Never put it in a global rule.

## 4. Reduced motion
```js
const mm = gsap.matchMedia();
mm.add({
  motion: "(prefers-reduced-motion: no-preference)",
  reduce: "(prefers-reduced-motion: reduce)",
}, (context) => {
  const { reduce } = context.conditions;
  if (reduce) { gsap.set(".card", { opacity: 1, y: 0 }); return; }
  gsap.from(".card", { opacity: 0, y: 24, stagger: 0.05 });
});
// on cleanup: mm.revert()
```
- Animations made inside `mm.add` revert when the query stops matching, so a user who changes the setting mid-session is handled.
- Under `reduce`: no scrub, no pin, no parallax, no loops; keep at most an opacity change of 0.2 s or none.
- Never make a function depend on an `onComplete` that does not fire under reduce.
- Motion triggered by interaction, scroll effects included, can be turned off unless it is essential (WCAG 2.3.3, level AAA); `gsap.matchMedia` with `prefers-reduced-motion` is our way to do it.

## 5. Ticker and visibility
- Motion that starts by itself, lasts more than 5 seconds and runs next to other content needs a control the user can see to pause, stop or hide it (WCAG 2.2.2, level A): a button that calls `tl.pause()` / `tl.play()`. Reduced motion alone does not meet this.
- Nothing flashes more than three times in any one second (WCAG 2.3.1, level A); check fast `yoyo` opacity loops and strobing colours.
- An endless animation also stops by itself: pause on `document.hidden`, off-screen (ScrollTrigger `onToggle`) and on unmount.
- Do not add heavy work to `gsap.ticker`.

## 6. Measure
- Say what was measured. In the browser: performance panel for a real interaction, frame rate on a mid-range phone, long tasks. A passing lint is not a measurement of smoothness.
