# Changelog — q-motion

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
- New plugin `q-motion` with one skill, `gsap`: how to write GSAP animation (tweens, timelines, ScrollTrigger, easing, reduced motion, cleanup, performance) for plain HTML / JS and React.
- `scripts/gsap_lint.py`: rules G01–G08 (layout properties, reduced motion, unregistered ScrollTrigger, React cleanup, CDN or `@latest`, endless repeat, long duration, leftover markers).
- Tests: `tests/test_gsap.py`; red proof `tests/red_proof_gsap_lint.py`; trigger cases in `evals/gsap.triggers.json`.
