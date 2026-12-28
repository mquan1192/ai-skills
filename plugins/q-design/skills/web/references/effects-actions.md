# Effects: actions and forms

Section 6 of the [effects catalog](effects-catalog.md): small interactions for actions, lists and forms. RM and Cost are defined there. All values PROPOSED. **F** = 120 ms, **C** = 180 ms, **D** = 280 ms (starter scale); enter ease-out, exit ease-in. Classes: `examples/micro-interactions.css`; states are set by `examples/micro-interactions.js`. Teardown: [implementation](implementation-workflow.md) § Removing an effect.

For every row: the state is also said in words; nothing shakes or bounces; a second press reverses from the current value; a change is announced once through one `role="status"` region. A clock that follows the user (hold, time to undo) and a waiting loop are not state changes, so R-MO2 does not limit them.

## 6. Action and form effects

| ID | Class | Effect and purpose | Timing | Keyboard, touch | RM | Cost |
|---|---|---|---|---|---|---|
| E-ACC-1 | `.q-fx-fold`, `.q-fx-fold-mark` | A section opens and folds under its heading button | open D, fold C | `aria-expanded`; folded content cannot take focus | instant | Mid |
| E-ACC-2 | `.q-fx-fold` | A switch (E-SW-1) reveals its sub-options; their values stay when folded | open D, fold C | Space on the switch | instant | Mid |
| E-ACC-3 | `.q-fx-more`, `.q-fx-swap--start` | "Show more" grows a long text to its measured height; folding scrolls back to its start | open D (up to 400 ms above 600 px), fold C | focus stays on the button | instant | Mid; one block at a time |
| E-ALT-1 | `.q-fx-leave` | A dismissed notice fades and the page closes up; an error that needs action never closes itself | fade F, fold C | focus moves to the next notice or the region | instant | Mid |
| E-CPY-1 | `.q-fx-swap` | Copy icon turns into a check with "Copied" only after the write succeeded, back after 2 s; on failure the text is selected | F | focus stays; a repeat press only restarts the 2 s | instant | Low |
| E-DL-1 | `.q-fx-fetch`, `.q-fx-swap`, `.q-fx-dock` | Download button keeps its width, shows the real percentage and a Cancel, then "Saved" for 2 s | fill C linear per update | `role="progressbar"`; announce start and end only | steps | Low |
| E-UP-1 | `.q-fx-drop`, `.q-fx-bar-track`, `.q-fx-bar-fill`, `.q-fx-rise`, `.q-fx-swap--end` | Drop zone lights up; each file gets a row with its own bar, retry and remove | zone F; row C, step 40 ms, at most 6 | a real file input is always there (WCAG 2.5.7); touch uses it | no stagger | Low–Mid |
| E-PRG-1 | `.q-fx-pace`, `.q-fx-bar-track`, `.q-fx-bar-fill`, `.q-fx-swap--start` | The waiting bar becomes the real progress bar in the same element | loop 1.4 s; hand-over D; update C | no `aria-valuenow` while waiting | still stripes and "Waiting" | Low; pauses off screen |
| E-BTN-5 | `.q-fx-swap`, `.q-fx-ring` | After E-BTN-3 the ring turns into a check and "Saved" for 1.5–2 s; an error brings the label back with a message | F | `aria-busy`; result through the status region | still ring and text | Low |
| E-ROW-4 | `.q-fx-leave`, `.q-fx-dock`, `.q-fx-dock-clock` | A deleted row closes up; a bar offers Undo for 8 s, then the delete is final; Undo reopens the row in place (with E-ROW-3) | out F / C; back D | focus goes to the next row; the bar is reachable by Tab and its clock stops on hover and focus; no swipe | no clock line, same 8 s | Mid |
| E-DND-1 | `.q-fx-sort`, `.q-fx-sort-grip` | A dragged item lifts, the others make room, a slot marks where it will land | lift F; make room C | the grip is a button: Space lifts, arrows move, Esc cancels; Up / Down controls as well (WCAG 2.5.7); `touch-action: none` on the grip only | swap at once | Mid |
| E-ROW-5 | `.q-fx-travel` | Rows glide to their new place after a sort, all together, no stagger | D ease-in-out | header button with `aria-sort`; a new sort starts from where the rows are | instant; also above 20 rows | Mid |
| E-BULK-1 | `.q-fx-dock`, `.q-fx-dock-clock`, `.q-fx-swap--block` | A bar with bulk actions shows while rows are selected; the count changes at once | in C, out F | after the table in Tab order; never takes focus; must not cover the last row | instant | Low |
| E-PNL-1 | `.q-fx-side`, `.q-fx-swap--block` | A detail panel slides over the list; choosing another row only swaps its content | in D, out C, swap F–C | Esc closes and focus returns to the row; arrows act only while focus is in the list; below 768 px the panel is a full-screen `dialog` (E-SB-2) | instant | Low as an overlay |
| E-EDT-1 | `.q-fx-swap--start`, `.q-fx-ring` | Text turns into a field of the same size; Enter saves, Esc restores; the saved value flashes once (E-ROW-3) | F | edit icon always visible on touch; leaving the field saves | "Saved" text only | Low |
| E-NUM-1 | `.q-fx-swap--start` | Stepper: the old number slides out one notch and the new one in; totals change at once; at a limit the button is disabled with a reason | F | a real number field (arrows, typing); `tabular-nums`; fast presses jump to the latest value | instant | Low |
| E-PWD-1 | `.q-fx-swap--end`, `.q-fx-meter`, `.q-fx-rule` | Eye button shows or hides the password; each rule met gets a check; a four-step meter with a word | icon F; meter C | `aria-pressed`; paste and password managers work (WCAG 3.3.8); announce only a change of level | instant | Low |
| E-LEN-1 | `.q-fx-chars` | Character counter warns at 20 % left, marks the overflow and opens the error (E-INP-2) | colour F | announce at 10 left and at overflow, not per key | same | Low |
| E-CHIP-1 | `.q-fx-chip`, `.q-fx-rise--chip`, `.q-fx-swap--start`, `.q-fx-travel` | Enter or comma turns the text into a chip; Backspace marks the last chip, then removes it; at the limit the input is disabled with a reason | in F, out F | arrows move between chips, Delete removes; every remove button is labelled | instant | Low |
| E-ERR-1 | `.q-fx-fold` | An error summary opens above the form and takes focus at once; each item jumps to its field and leaves when fixed | open D, fold C | `role="alert"`, `tabindex="-1"` | instant, no smooth scroll | Mid |
| E-HOLD-1 | `.q-fx-hold` | Press and hold fills the button, letting go cancels; for frequent actions of medium risk | hold 1–1.5 s linear; release C | holding Space or Enter fills too; a plain press opens the usual confirm dialog | no fill; the dialog instead | Low |
| E-DEL-1 | `.q-fx-ring` (E-MOD-1, E-BTN-3) | In the dialog the Delete button turns on only when the typed name matches; for deletes that cannot be undone | colour C | Enter submits only on a match; paste allowed | instant | Low |

Not taken from the idea source: spring and bounce easings, shaking on error, numbers that roll or count, swipe as the only way to delete, a button that shrinks into a circle.
