# Changelog — q-research

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Changed
- Bundle version 4.0.0.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- No other change in this plugin.

## [3.0.0] - not released (ships as 3.0.1)

### Added
- New plugin `q-research`, research with evidence. Four typed skills (`disable-model-invocation: true`, so none adds to the always-on description budget):
  - `docs`: research from local documents and folders the user names; read-only (`Read`, `Grep`, `Glob`); file and place cited; facts, inferences and recommendations kept apart; conflicts reported, never resolved silently.
  - `web`: research on the open web with the host's `WebSearch` and `WebFetch`; no script, no key, no cookie; outbound check before every query; sources with URL and date; a "not verified" list. Needs the network.
  - `compare`: options side by side; criteria stated first; each cell backed by a source or marked `unknown`; a verdict with evidence; "not compared and why".
  - `brief`: findings into a one-page decision brief (conclusion, evidence, risks, not verified, next step, sources) in the user's language; `scripts/brief_check.py` checks the shape (rules BC01–BC13).
- Ideas only from last30days-skill (MIT, mvanhorn); no code or text copied (`THIRD-PARTY-NOTICES.md`).
- Tests: `tests/test_research.py`; red proof `tests/red_proof_research.py`; trigger cases in `evals/`.
