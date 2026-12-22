# Changelog — q-video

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
- New plugin `q-video`, off by default (turn it on only when you make videos). Four skills:
  - `script`: script and storyboard (scenes, narration, on-screen text, timing); `storyboard_check.py` checks numbering, duration, narration, total length and an estimated speaking time (EN 150 words, VI 160 syllables, JA 300 characters per minute).
  - `cut`: cut list for existing clips; `cutlist_check.py` checks it, `cut_commands.py` prints the ffmpeg commands and runs them only with `--run`.
  - `subtitle`: `srt_check.py` checks SRT and WebVTT (numbering, overlap, cue length, lines, line length, reading speed, NFC) for VI, EN, JA.
  - `render`: `render_plan.py` turns HTML scenes into PNG frames with an installed Edge or Chrome (headless) and encodes MP4 with ffmpeg; plan by default, `--run` to execute; exit code 3 when no browser is found.
- Tests in `tests/` with a red proof for each checker; trigger cases in `evals/`.
- Remotion is not used. It is under a company licence; check it before you use it yourself.
