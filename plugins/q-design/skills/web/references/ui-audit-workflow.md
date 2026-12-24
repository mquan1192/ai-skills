# UI audit workflow

## Establish evidence
Read project instructions and current design tokens. Capture the requested routes at the same content/viewport/theme. Inventory repeated component variants and actual states. Find the semantic role before comparing color literals. When browser access is absent, label static findings and give a reproducible browser check. Run `q design ui-lint` on the relevant CSS / HTML / JSX as a first static pass; treat its hits as leads to confirm, not as findings.

## Find and prioritize
P1: blocks a task, loses focus/data, unreadable text, hidden primary action or unreachable mobile navigation. P2: repeated inconsistency causing scanning/action errors, overflow, theme-specific control failures or distracting motion. P3: isolated polish. Confirm frequency and user impact rather than counting CSS declarations. Use [anti-patterns](anti-patterns.md) (including the product-swap test) and [design rules](design-rules.md) as checklists and cite their IDs.

Always check on web UI: light and dark both exist (R-CO5); the switch shows auto, light and dark; the colour lock is in `<head>`; running text follows R-TY5 and R-TY6; the space at 1920 and 2560 px is used (R-SP7).

For every actionable finding include route/component, trigger, expected behavior, observed behavior, evidence path, confidence, impact, smallest fix and regression check. Example: at 390px a table pushes the document 240px wider; wrap only the table and preserve keyboard access, then compare total page width and row actions. Do not issue unsupported source accessibility scores from screenshots.

## Critique frame (optional)
When the owner asks for a design critique rather than a defect list, walk the screen through Nielsen's ten usability heuristics as a frame: visibility of system status; match with the real world; user control and freedom; consistency and standards; error prevention; recognition rather than recall; flexibility and efficiency; aesthetic and minimalist design; help users recognize, diagnose and recover from errors; help and documentation. For each heuristic note what works, what does not, and the smallest change. Do not give scores or grades; the frame structures observations, it does not measure quality. Heuristic list: NN/g (prior knowledge, not re-opened 2026-11-11).

## Eye tests and the review pass (3.0.1)
Three quick looks before any finding list or hand-over; each takes a minute and needs only a screenshot.
- **Grey test**: view the screen in greyscale (DevTools rendering emulation, or a desaturated screenshot). Order of importance, states and every status must still read; a difference that disappears was carried by colour alone (fix with text, icon, weight or position).
- **Blur test**: blur or squint at the screenshot. One or two elements should still stand out, and they should be the primary content or action. If everything is equal, or a decoration wins, fix the hierarchy before the details.
- **Named review pass**: (1) write the promise of the page in one sentence: who uses it and for what; (2) look at it once as a stranger, with no notes, and record what you understood in the first seconds; (3) make the **cut list first** (what can go) and only then the fix list; (4) also look at the screens few people check: error, empty, loading, the last page of a list, a printout. Cutting comes before polishing.

## Redesign contract (before changing an existing page)
Before a redesign, record what the page does now, in `redesign-contract.md` next to the work or in the report:
- every link (visible text and target);
- every form field (name, type, label, required) and every submit / action control;
- every heading (level and text), plus page title and landmarks;
- the primary action on each screen.

After the change, compare item by item. A link, field, action or heading that disappeared, changed target or changed level without an approved reason = fail. Content moves and restyling are allowed; losing a path to a task is not. A removal is acceptable only if the owner approved it and it is listed in the report. Tell the three scopes apart before starting: restyle (tokens only), redesign (layout and style, same content and wiring), audit only (no edits).

## Fresh-context reviewer (FULL QA level only)
Use one sub-agent that has not seen the build conversation. Give it only the screenshots (all widths and themes asked for) or the rendered output, plus the page's one-line purpose. Do not give the code, the notes or the earlier findings. Ask for:
- one verdict: `ship` or `fix`;
- at most 5 findings, each with where it is, what is wrong and the smallest fix;
- no praise, no score, and stop after the fifth finding.

Judge the findings yourself: confirm each against the real page before acting, and cite AP-IDs when they apply. Run it once per FULL round; do not use it at the QUICK or LIGHT level. The review side (a command for the q-review:design skill) is a proposal for the owner of that skill.

## Deliver and scope
For audit-only requests, deliver prioritized findings without applying edits. If implementation is authorized, fix a coherent subset and preserve the baseline. Distinguish host constraints, source observations and proposed redesign. A discrepancy with the optional Web Design palette is not automatically a defect in the product.
