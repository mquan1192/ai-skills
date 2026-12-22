# GSAP core: tweens, timelines, easing

## Contents
1. Tweens 2. Timelines 3. Easing and timing 4. Stagger 5. Selecting and scoping 6. State at the start 7. Splitting text

## 1. Tweens
- `gsap.to(target, {…})` animates from the current value to the given one; `gsap.from` the other way round; `gsap.fromTo` sets both ends and is the safest when the start must not depend on the current state.
- Prefer the transform shortcuts `x`, `y`, `xPercent`, `yPercent`, `scale`, `rotation` over a CSS `transform` string, and `autoAlpha` (opacity plus visibility) to fade something that must also leave the tab order.
- `gsap.set` sets values at once; use it for a start state, not for a long chain.
- Use `gsap.quickTo` or `quickSetter` for a value that follows the pointer; do not create a new tween on every mouse event.

## 2. Timelines
- Make one timeline per scene: `const tl = gsap.timeline({ defaults: { duration: 0.4, ease: "power2.out" } })`.
- Place steps with the position argument: `"<"` (with the previous start), `">"` (after the previous end), `"+=0.2"` (gap), `"label"` (named point). Avoid computing start times by hand.
- Keep the timeline in a variable or a ref so it can be paused, reversed or killed. Nest a timeline for a part that is reused.
- A timeline of paused steps controlled by state (play on open, reverse on close) reverses smoothly from the current frame; a new tween on every click does not.

## 3. Easing and timing
| Moment | Ease | Duration |
|---|---|---|
| enter | `power2.out`, `power3.out` | 0.3 to 0.6 s |
| leave | `power2.in` | shorter than enter (about 70 %) |
| move inside the screen | `power2.inOut` | 0.3 to 0.5 s |
| feedback (press, hover) | `power1.out` | 0.1 to 0.2 s |
- No `elastic` or `bounce` in business UI; `back.out` only for one deliberate accent.
- More than 2 s on a UI element is too long; if a scene needs it, say why in a comment.
- A duration the project already defines (token, variable) is used instead of these defaults.
- Pick motion values by purpose (small feedback, panel, page-level), not by a fixed number; closing is usually quicker than opening and has no delay; overshoot belongs on entrances only.

## 4. Stagger
- `stagger: 0.04` to `0.08` for small items; keep the whole sequence under about 0.5 s; limit to a handful of children and animate the rest at once.
- Use `stagger: { each: 0.05, from: "start" }` for control; do not stagger lists that update often.

## 5. Selecting and scoping
- In a component, select inside its root (`gsap.context(fn, rootRef)` or `useGSAP({ scope })`), never a global class that other components also use.
- Keep targets as elements or refs when you have them; selector strings are for plain HTML.

## 6. State at the start
- An element that fades in must be visible without script: hide it from the script (`gsap.set`) or with a class the script adds, not in the stylesheet, so a script failure never leaves the page blank.
- Under reduced motion the end state is the visible state (see `performance.md` § 4).

## 7. Splitting text
Seen with SplitText 3.15.1 in Chromium.
- **Japanese has no spaces.** `type: "words"` gives one block for a whole sentence, and so does `type: "lines"`, even when the text wraps over four lines. Insert break marks first, then split:

```js
const seg = new Intl.Segmenter("ja", { granularity: "word" });
SplitText.create(".lead", {
  type: "words,lines",
  wordDelimiter: "\u200b",
  prepareText: (text) => [...seg.segment(text)].map((s) => s.segment).join("\u200b")
    .replace(/\u200b(?=[、。，．」』）！？ー])/g, ""), // closing marks stay with the word before
});
```
  `type: "chars"` works without this, but then a line can break before `。`; use it only for text on one line.
- **Vietnamese** splits into whole letters, in NFC and in NFD. Keep the text in NFC all the same: comparing and counting it go wrong otherwise.
- Split after the fonts load (`document.fonts.ready`), or use `autoSplit: true` and create and return the animation inside `onSplit()`.
- Keep `aria: "auto"` (the element gets the full text as its label, the pieces are hidden). The text of a link inside is then hidden too: for text with links use `aria: "none"` plus a visually hidden copy.
- Call `revert()` on cleanup; it restores the original text.
