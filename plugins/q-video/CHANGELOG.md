# Changelog — q-video

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Changed
- `subtitle` comes by itself with a `.srt` or `.vtt` file, once per context. `/q-video:subtitle` works as before.
- `cut`: `q video cut-commands` prints the CHECK lines of the cut list before the commands.
- `cut`: from a transcript with times and a goal ("under 45 s, drop the stumbles") the skill chooses the parts and lists the reason for each.

### Fixed
- **`cut`: a list that shows a part of the main clip again as its opening was refused** (0:02-0:03, then 0:00-0:04). C03 is a FAIL only where a cut starts inside the cut right before it and goes on after it; a part shown again elsewhere is a CHECK, and the commands run.
- `cut`: an in or out point after the end of the source was found only after rendering. `cutlist-check` and `cut-commands` read the length of the sources first (C08: an empty part is a FAIL, a part shorter than asked a CHECK).
- `cut`: the finished file landed in the folder of the parts even when it was asked for elsewhere. `--final` with a folder part (`./short.mp4`) now writes exactly there; a bare name still goes into `--out-dir`.

## [4.3.0] - 2026-12-31

### Changed
- Bundle version 4.3.0.
- No change in what the skills do.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Changed
- Bundle version 4.1.0.
- No change in what the skills do. Each skill has a new key `metadata.tier`, for maintainers.

## [4.0.0] - 2026-12-22

### Changed
- **[BREAKING]** The Python scripts are now `q video …` commands. Python is not needed. `q` comes with `q-core`; without it each skill says what to check by eye. Old and new names: `UPGRADING.en.md` at the repository root.
- `cut`: joining clips from different files is safe now. `--size WxH --fps N` brings every part to one shape; without them `--run` compares the files and refuses when they differ. The finished length is compared with the cut list.
- `render`: colours match the page (BT.709), a short sound file no longer cuts the video, and the MP4 starts faster on the web. The first frame may take 180 seconds (was 60): the first start of a browser can be slow.
- `subtitle`: a VTT time with a comma is a FAIL, overlapping VTT cues are only a CHECK, tags are not counted, and a Japanese line that starts with a closing mark is a CHECK (T11).
- `script`: a target length that cannot be read is a FAIL; `0:08.5` and `## シーン1導入` are read correctly.
- Bundle version 4.0.0.

### Added
- `subtitle`: how to add a selectable track or burn subtitles in, and how to see that ffmpeg used the right Vietnamese or Japanese font; times from an audio file with a whisper.cpp that is already installed.
- `render`: how to drive CSS animation and GSAP from the time in the URL; portrait video.
- `cut`: portrait crop, loudness in two passes, real accuracy of `--copy`.
- Licence notes for Remotion and ffmpeg.

### Not checked
- The whisper.cpp steps, and the skills with a live Claude. On Windows only on a GitHub machine: cut, join and one rendered scene.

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
