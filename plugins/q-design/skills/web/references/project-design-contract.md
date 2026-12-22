# Establish the target project's design contract

Read approved design notes, local instructions, semantic tokens, component primitives, fonts and previous owner decisions before choosing values. Prefer these sources to any Web Design starter or worked example. A reference is not authorization to migrate a project's palette, font, radius or motion.

When an approved design exists, name its source and map only the requested component/state. If sources conflict, inspect ownership, scope and revision; ask only when the decision cannot be resolved from authorized project context. A user-authorized redesign may change an approved baseline, but the change and owner decision must be explicit.

If no approved direction exists, ask for the missing palette/font/design preference or propose a small set of suitable options with contrast receipts. Let the owner choose before applying the direction. If the user has already delegated that choice, document the chosen option and receipt and proceed; do not request routine confirmation again.

The user has a live site but no design notes: suggest `/q-design:extract <url>` once (the user types it); use its `design-tokens.md` as evidence (OBSERVED), not as approval.

## Record values as parameters

Capture the page type (`app` | `landing`; landing relaxes only the rules in [landing](landing.md) § 6); role→mode pairs; font roles/delivery/fallback metrics; spacing/type/radius/elevation scales; control size/targets; layout/content widths; responsive breakpoints; focus geometry; glass alpha/blur/backdrop/fallback; motion duration/easing/stagger/reduced-motion path; modality; optional publication/versioning rules. Components consume aliases, not raw reference literals. Parameter values come from the target's approved system or an explicitly adopted proposal.

For an adoption note record: target and scope, approved source/revision, selected principle, parameter mapping, owner decision or delegated choice, preserved behavior, evidence/contrast receipt and rollback where relevant. Do not impose an enterprise publish API, currency model or immutable revisions on an unrelated UI task.

## Supported browsers (one policy line)
Record one line in the contract: the browser target, for example "Baseline Widely available, plus the customer's oldest browser versions: <list>". A feature released as Baseline Newly available, or missing in one engine of that list, is allowed only as an enhancement with a written fallback (see `oklch()` / `light-dark()` in [light-dark themes](light-dark-themes.md), `:has()` in [layout](layout-responsive.md), `content-visibility` in [performance](performance.md)). Check support data on the day of the work; do not quote it from memory. If the customer's browser list is not known, ask before using a feature that is not Widely available.

## Evidence labels

VERIFIED requires direct source file/DOM/measurement evidence with scope and revision. A supplied document that calls something VERIFIED remains a **reported VERIFIED claim** until you read the underlying source. DECIDED records an owner decision and its source. RULE records a process policy and the project that owns it. OBSERVED, INFERRED, PROPOSED and UNKNOWN remain useful for research and new designs. A contrast calculation can verify a modeled pair without verifying the deployed application.

Read [SampleApp worked example](worked-sample-app.md) only when explicitly requested or when a concrete example of governance helps. It is optional and does not override the target design.
