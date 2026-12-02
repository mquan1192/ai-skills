# Actions by effect and risk

Determine the real operation and the host's approved policy. Visual variants communicate risk; they do not enforce permissions or prevent stale writes. Keep handlers, validation, server authorization and data contracts unchanged for a UI-only task.

| Variant | Meaning / interaction contract |
|---|---|
| Primary | Main constructive action; use action/onAction and a tested hover pair |
| Secondary | Supporting action with lower emphasis, semantic border/text roles |
| Quiet | Low-priority navigation or action; preserve a visible focus state |
| Warning outline | A risky but reversible operation when the project adopts that distinction |
| Quiet danger in row | A low-emphasis destructive entry point with an explicit object name; can open confirmation |
| Filled danger in confirmation | Explicit destructive choice at the point where the approved write is confirmed |
| Highlight | Attention without implying either danger or success |

SampleApp uses the row-quiet/confirm-filled distinction as a RULE. It is a useful worked policy, not a requirement to restyle every project's buttons. Names such as Archive, Replace or Force do not determine reversibility by themselves. Inspect what will actually change.

Every variant needs default/hover/pressed/focus-visible/disabled/busy states in both modes. Keep label contrast in every state. Focus indication must survive hover; suppress decorative lift during keyboard focus if the target design requires that. Status and completion messages use words plus icon/dot, never color alone. Action and success are separate semantic roles even if a project intentionally shares a hue.

Prefer native disabled when disabling an action. If using aria-disabled to retain discoverability, block mouse, keyboard and delegated form activation, preserve the correct semantics, and show the reason. aria-busy communicates pending work; it does not itself prevent duplicate writes. Preserve the host's concurrency guard and descriptive progress label.

An approval modal should state the object, current version, intended changes and risk in words, with reachable actions and an explicit cancel. When the host supports version checks, revalidate the request on open and before commit through existing services; handle mismatch visibly. Do not invent step-up authentication, a publish backend or rollback APIs without authorization. A non-modal detail panel is a landmark and should not trap focus; do not apply modal containment just because it slides in.

For an existing versioned workflow, preview must identify that it is not published and show relevant theme/viewport states. Preserve published revisions and exact rollback only if that is the product's actual contract. Report successful writes only after the host acknowledges completion; include object/version when available. Denied, empty, offline and error need different reasons and next actions. Do not manufacture success, urgency, reviews or live data.
