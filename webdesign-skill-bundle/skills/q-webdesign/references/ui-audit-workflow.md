# UI audit workflow

## Establish evidence
Read project instructions and current design tokens. Capture the requested routes at the same content/viewport/theme. Inventory repeated component variants and actual states. Find the semantic role before comparing color literals. When browser access is absent, label static findings and give a reproducible browser check. If `scripts/ui_lint.py` is present, run it on the relevant CSS/HTML as a first static pass; treat its hits as leads to confirm, not as findings.

## Find and prioritize
P1: blocks a task, loses focus/data, unreadable text, hidden primary action or unreachable mobile navigation. P2: repeated inconsistency causing scanning/action errors, overflow, theme-specific control failures or distracting motion. P3: isolated polish. Confirm frequency and user impact rather than counting CSS declarations. Use [anti-patterns](anti-patterns.md) and [design rules](design-rules.md) as checklists and cite their IDs.

For every actionable finding include route/component, trigger, expected behavior, observed behavior, evidence path, confidence, impact, smallest fix and regression check. Example: at 390px a table pushes the document 240px wider; wrap only the table and preserve keyboard access, then compare total page width and row actions. Do not issue unsupported source accessibility scores from screenshots.

## Critique frame (optional)
When the owner asks for a design critique rather than a defect list, walk the screen through Nielsen's ten usability heuristics as a frame: visibility of system status; match with the real world; user control and freedom; consistency and standards; error prevention; recognition rather than recall; flexibility and efficiency; aesthetic and minimalist design; help users recognize, diagnose and recover from errors; help and documentation. For each heuristic note what works, what does not, and the smallest change. Do not give scores or grades; the frame structures observations, it does not measure quality. Heuristic list: NN/g (prior knowledge, not re-opened 2026-11-11).

## Deliver and scope
For audit-only requests, deliver prioritized findings without applying edits. If implementation is authorized, fix a coherent subset and preserve the baseline. Distinguish host constraints, source observations and proposed redesign. A discrepancy with the optional Q-WebDesign palette is not automatically a defect in the product.
