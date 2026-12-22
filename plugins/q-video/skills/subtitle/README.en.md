[Tiếng Việt](README.md) · English

# subtitle: make and check SRT / VTT subtitles

Plugin `q-video` · since version 3.1.0 · runs only when the user types the command · the plugin is off by default

## 1. What the skill does, when to use it

`subtitle` makes subtitles from a transcript, a storyboard or a translation, and checks an SRT / WebVTT file before it goes into a video: timing, lines, line length, reading speed, Unicode form. Writing the script is `script`.

**Use it** to make Vietnamese, English or Japanese subtitles or to check a subtitle file that exists. Examples (from `evals/subtitle.triggers.json`):

- "Check this SRT file for overlapping cues and lines that are too long."
- "Soát file phụ đề SRT này: có dòng nào quá dài hoặc đọc quá nhanh không?"

| Install | Call |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:subtitle [subtitle file or transcript] [--lang vi\|en\|ja]` |

## 2. How it works

1. Ask language, format and the source of the times (times are never guessed).
2. Split into cues of 1 to 7 seconds, at most 2 lines, broken at phrase boundaries.
3. Write a UTF-8 file, run `q video srt-check`, fix every FAIL, hand over.
4. On request: add the file to the video as a selectable track, or burn it in (`references/burn-in.md`).

## 3. Machine check

`q video srt-check` (no network; writes a file only with `--out FILE`) checks 11 codes T01–T11: numbering, timing, overlap, cue length, lines, line length (EN 42, VI 42, JA 16 characters), NFC; reading speed (EN and VI 17 characters/s, JA 4 to 8), overlap in VTT and a wrong mark at the start of a Japanese line are only a CHECK. Exit code 1 when there is a FAIL.

## 4. Tests

These files test the earlier Python version of the commands.

- `python -I -B tests/test_subtitle.py`: every code of the script, SRT and VTT.
- `python -I -B tests/red_proof_srt_check.py`: mutants of the script; each must make the tests FAIL.
