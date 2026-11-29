# Establish the target project's design contract

Read approved design notes, local instructions, semantic tokens, component primitives, fonts and previous owner decisions before choosing values. Prefer these sources to any Q-WebDesign starter or worked example. A reference is not authorization to migrate a project's palette, font, radius or motion.

When an approved design exists, name its source and map only the requested component/state. If sources conflict, inspect ownership, scope and revision; ask only when the decision cannot be resolved from authorized project context. A user-authorized redesign may change an approved baseline, but the change and owner decision must be explicit.

If no approved direction exists, ask for the missing palette/font/design preference or propose a small set of suitable options with contrast receipts. Let the owner choose before applying the direction. If the user has already delegated that choice, document the chosen option and receipt and proceed; do not request routine confirmation again.

## Record values as parameters

Capture the page type (`app` | `landing`; landing relaxes only the rules in [landing](landing.md) § 6); role→mode pairs; font roles/delivery/fallback metrics; spacing/type/radius/elevation scales; control size/targets; layout/content widths; responsive breakpoints; focus geometry; glass alpha/blur/backdrop/fallback; motion duration/easing/stagger/reduced-motion path; modality; optional publication/versioning rules. Components consume aliases, not raw reference literals. Parameter values come from the target's approved system or an explicitly adopted proposal.

For an adoption note record: target and scope, approved source/revision, selected principle, parameter mapping, owner decision or delegated choice, preserved behavior, evidence/contrast receipt and rollback where relevant. Do not impose an enterprise publish API, currency model or immutable revisions on an unrelated UI task.

## Evidence labels

VERIFIED requires direct source file/DOM/measurement evidence with scope and revision. A supplied document that calls something VERIFIED remains a **reported VERIFIED claim** until you read the underlying source. DECIDED records an owner decision and its source. RULE records a process policy and the project that owns it. OBSERVED, INFERRED, PROPOSED and UNKNOWN remain useful for research and new designs. A contrast calculation can verify a modeled pair without verifying the deployed application.

Read [SampleApp worked example](worked-examples/sample-app.md) only when explicitly requested or when a concrete example of governance helps. It is optional and does not override the target design.
