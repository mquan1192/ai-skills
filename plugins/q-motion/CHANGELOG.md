# Changelog — q-motion

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.3.0] - 2027-01-01

### Changed
- `gsap` comes by itself, once per context, with a file that imports or calls GSAP, or when your message says "gsap" or "ScrollTrigger". GSAP in `package.json` alone does not bring it, nor does a message that refuses or removes GSAP or asks for its licence. `/q-motion:gsap` works as before.
- `gsap`: rules for what a pinned scroll scene shows: the subject drawn large, a visible change at each step, one scale with the real quantity. In a blind comparison the scenes written with the skill looked plainer than those written without it.
- `gsap`: sizes for the texts of a pinned scene (the step is the largest), no default serif, sections with different grounds.
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Changed
- Bundle version 4.1.0.
- `gsap`: one table says when to open each reference file. No other change in what the skill does.

## [4.0.0] - 2026-12-22

### Changed
- **[BREAKING]** The lint script is now the command `q motion gsap-lint`. Python is not needed. `q` comes with `q-core`; without it the skill says what to check by eye. Old and new names: `UPGRADING.en.md` at the repository root.
- The lint also reads `.vue` and `.svelte`. ScrollTrigger registered in a shared module is a CHECK, not a FAIL; a link to the GSAP documentation and a long `duration` with `scrub` are no longer reported. The call no longer asks for permission.
- One reveal, a progress bar or a light parallax on scroll goes to CSS first.
- `ignoreMobileResize`: the note now says that it is already on for touch-only devices.
- Bundle version 4.0.0.

### Added
- Accessibility rules with their WCAG numbers: pause control for motion over 5 seconds (2.2.2), flashing (2.3.1), motion from interaction (2.3.3).
- How to split Japanese and Vietnamese text with SplitText, and what screen readers get.
- The licence of the GSAP library (its own "no charge" licence, not MIT).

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
