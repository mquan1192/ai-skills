# ScrollTrigger

## Contents
1. Setup 2. Common patterns 3. Pin and scrub 4. Refresh and layout 5. Cleanup 6. Mobile and accessibility

## 1. Setup
- Import the plugin from the installed package and register it once, before any use: `gsap.registerPlugin(ScrollTrigger)`. A project may do this once in a shared module; the lint then asks you to look there (G03).
- Prefer the `scrollTrigger` key of a tween or timeline for one scene; use `ScrollTrigger.create` only for a trigger with no tween (a class toggle, a callback).

## 2. Common patterns
- **Reveal once**: `scrollTrigger: { trigger: el, start: "top 85%", once: true }`; the tween runs a single time.
- **Toggle actions**: `toggleActions: "play none none reverse"` for a reveal that plays back when scrolling up.
- **Batch**: `ScrollTrigger.batch(items, { onEnter })` for many similar items; do not create hundreds of separate triggers.
- Start and end are written as `"<trigger position> <viewport position>"`, for example `"top 80%"`.

## 3. Pin and scrub
- `pin: true` holds the trigger while the scroll runs through `end`; give the pinned element a stable size and do not pin inside another transformed or pinned parent.
- `scrub: true` ties progress to the scroll; `scrub: 0.5` adds a short catch-up. Scrub tweens use `ease: "none"` so progress is linear to the scroll.
- Under reduced motion do not scrub or pin: show the end state and a normal scroll.

**What the pinned scene shows.** A pin takes the reader's scroll away for several screens; swapping one text for the next does not repay that. Before the code, answer three questions from the content:
- *What is the thing?* Draw the subject itself (the machine, the map, the dish, the data), large, as inline SVG or CSS shapes: about half of the screen or more on desktop, above the text on a phone.
- *What changes in it at each step?* Every step changes something the reader can see without the text: colour, amount, position, a part that appears. Take the changes from the words of the content ("smoke starts" shows smoke), never invent facts.
- *Where are we?* One quiet scale with the real quantity of the content (time, distance, temperature, amount), marked at the current step.

**Read from a distance.** In the pinned scene the name of the step is the largest text, about 32 px or more on a desktop, its facts 18 px or more; the section title stays smaller than the step. The page title is much larger than that (about 56 px or more on a desktop, two or three lines). Use one typeface with character whose file is in the project or can be added to it, also for Vietnamese; without one, the heavy weight of the sans, never the browser's default serif. Give the sections different grounds (light, dark, a colour of the subject) and let the other sections show the subject too, not only cards of text.

Take the colours and the type from the subject and use them for the whole page; starter tokens and a theme switch come after this, not instead of it. A step that has only text in the source stays a normal section: do not pin it.

## 4. Refresh and layout
- Positions are measured on load and on resize. After content that changes height (images, fonts, accordion, data) call `ScrollTrigger.refresh()` once, not in a loop.
- Do not animate layout inside a scene that other triggers measure; it moves their start and end.
- Set `invalidateOnRefresh: true` when a value depends on measured size.

## 5. Cleanup
- Keep each trigger or tween's handle, or create them inside `gsap.context` / `useGSAP`; on unmount call `revert()` (restores inline styles) or `kill()`.
- A route change in a single-page app must kill the triggers of the old page before the new page measures.
- Remove `markers: true` before hand-over (checker rule G08).

## 6. Mobile and accessibility
- Test on a real touch device: the address bar changes the viewport height. `ignoreMobileResize` skips such small changes. It is already on for touch-only devices; set it to `false` only when a scene must re-measure on small height changes.
- Never hide content until it scrolls in without a no-script and a reduced-motion path.
- Keyboard users must reach pinned or revealed content by Tab; keep focus order equal to reading order.
