# Effects: status and assistant

Section 7 of the [effects catalog](effects-catalog.md): saving, loading and the steps of an AI assistant. RM and Cost are defined there. All values PROPOSED. **F** = 120 ms, **C** = 180 ms, **D** = 280 ms (starter scale); enter ease-out, exit ease-in. Classes: `examples/micro-interactions.css`; states are set by `examples/micro-interactions.js`. Teardown: `destroy()` puts the markup back at rest and keeps what the user has done; see [implementation](implementation-workflow.md) § Removing an effect. All rows of this section run in `examples/micro-demo.html` (layout only: `micro-demo.css`), with a failure to simulate and the words that are announced.

For every row: the state is also said in words, never by colour or movement alone; nothing shakes or bounces; a change is announced once through one `role="status"` region, never per tick, per key or per chunk.

Busy signs follow R-ST2 ([design rules](design-rules.md)): show a ring or a skeleton only after about 300 ms, then keep it at least 500 ms. One loop runs at a time, and it pauses while its element is off screen or the tab is hidden. A waiting loop is not a state change, so R-MO2 does not limit it.

## 7. Status and assistant effects

| ID | Class | Effect and purpose | Timing | Keyboard, touch | RM | Cost |
|---|---|---|---|---|---|---|
| E-SAVE-1 | `.q-fx-swap--end`, `.q-fx-ring` | Autosave line: "Saving…" → "Saved at 09:41" → "Not saved, offline" → "Syncing…". "Saved" is written only after the server confirmed | icon F; ring 1 s per turn | status region; no repeat per keystroke | still icon, words change | Low |
| E-SAVE-2 | `.q-fx-dock`, `.q-fx-ring` | A bar "2 unsaved changes · Discard · Save" shows on the first edit; Save shows busy, then "Saved", and the bar leaves; edits made meanwhile stay counted; leaving the page highlights the bar once and moves focus to it | in C, out F, highlight C | after the form in Tab order; must not cover the last button | instant | Low |
| E-RTY-1 | `.q-fx-swap--block` | A failed block shows "Could not load, next try in 8 s" and "Try now"; each wait is longer and automatic tries stop after a few; on success the content returns without replaying a chart entrance | swap C; content C | announce the failure and the recovery, not the seconds; focus on "Try now" moves to the content | instant | Low |
| E-SK-2 | `.q-fx-swap--block` (with E-SK-1) | The skeleton has the place and size of the real content and cross-fades to it once, as one block; content that arrives before the skeleton is due shows directly; a failed load, or data that cannot be shown, gets its own face with words | C | `aria-busy` on the region, removed on success, failure and teardown | still skeleton, instant swap | Low |
| E-AI-1 | `.q-fx-link`, `.q-fx-ring`, `.q-fx-fold`, `.q-fx-fold-mark`, `.q-fx-word`, `.q-fx-dock`, `.q-fx-swap--start` | Steps of an agent in a vertical list: the running step has a ring, a finished one a check and a short result, the connecting line fills downwards; Stop ends the run after the current step at the latest and marks the rest "not started"; the end is a one-line summary; the list can be folded | check F; line C; result F | Stop button reachable by Tab; announce the start of a step and the final result | still icon and "running" | Mid |
| E-AI-2 | `.q-fx-sweep`, `.q-fx-fold`, `.q-fx-fold-mark`, `.q-fx-word`, `.q-fx-swap--start` | "Thinking…" line with a light sweep; it opens to show the notes; when done the sweep stops, the text becomes "Thought for 4 s" and the block folds unless the user opened it | sweep 1.4 s loop; open D, fold C | button with `aria-expanded`; announce once when done | still text | Mid, small area |
| E-AI-3 | `.q-fx-caret`, `.q-fx-word`, `.q-fx-dock` | A streamed answer grows by chunks with a caret at the end; Send becomes Stop in the same place and size; the page follows only while the user is at the bottom, otherwise a "Jump to latest" bar shows | chunk F; icon F; caret 1 s | `aria-busy` while streaming, read when finished; Esc stops while focus is in the input | still caret, no fade | Mid (text reflow) |
| E-AI-4 | `.q-fx-rise`, `.q-fx-fold`, `.q-fx-ring`, `.q-fx-swap--start` | Approval card for a command of an agent: Allow folds the body to one line with a ring, then the result and a check, or the reason and a warning sign; Deny writes "Denied" in words; the next card waits for this decision | in C; fold C; check F | never takes focus from a field being typed in; both buttons reachable by Tab | instant | Mid |

Not taken from the idea source: bouncing dots, words that fly in one by one, a glowing border that runs around the input, a turning star, relative times that keep counting ("10 s ago").

## Where the ideas come from

The behaviours in sections 6 and 7 were chosen from the catalogue of lucian-uxui-prompt (MIT) and written again to the rules of this skill: no code, class name, colour value, duration or easing of that project is used. See [source findings](source-findings.md) § 5.
