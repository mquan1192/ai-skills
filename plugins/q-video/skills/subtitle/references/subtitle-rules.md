# Subtitle rules (subtitle skill)

The limits are common practice used as defaults, not a standard of one broadcaster. A client guide that says otherwise wins; change the numbers at the top of `scripts/srt_check.py` and say so in the hand-over.

## 1. Limits the checker uses

| Item | EN | VI | JA | Level |
|---|---|---|---|---|
| Cue duration | 1 to 7 s | 1 to 7 s | 1 to 7 s | FAIL (T05) |
| Lines per cue | at most 2 | at most 2 | at most 2 | FAIL (T07) |
| Characters per line | 42 | 42 | 16 | FAIL (T08) |
| Reading speed, characters per second | at most 17 | at most 17 | 4 to 8 | CHECK (T10) |

Counting: EN and VI count every character of the cue including spaces (lines joined by one space); JA counts characters without spaces. A JA cue below 4 characters per second is flagged only when it lasts 2 s or more.

## 2. All codes

| Code | Level | Meaning |
|---|---|---|
| T01 | FAIL | SRT cue numbers are missing, skip or repeat |
| T02 | FAIL | timing line missing or unreadable; or the file has no cue |
| T03 | FAIL | cue ends at or before it starts |
| T04 | FAIL | cue starts before the previous one ends |
| T05 | FAIL | cue shorter than 1 s or longer than 7 s |
| T06 | FAIL | cue has no text |
| T07 | FAIL | more than 2 lines |
| T08 | FAIL | line longer than the limit of the language |
| T09 | FAIL | text is not in Unicode NFC |
| T10 | CHECK | reading speed out of range |

## 3. Writing and translating cues

- Break at a phrase boundary; keep an article with its noun, a name or a number on one line. In Japanese, avoid starting a line with a closing mark or a small kana.
- Keep the same terms as the glossary or the narration. Do not translate product names or commands.
- Vietnamese is longer than English by roughly 10 to 20 %; when a cue is too long, cut words of the sentence, not the meaning, or split it at a pause.
- When a speaker changes inside a cue, put each speaker on a line starting with a dash.
- A cue that only sounds ("[music]") is optional text; use one style across the file.

## 4. Format notes

- SRT: number line, `HH:MM:SS,mmm --> HH:MM:SS,mmm`, text, blank line. No styling tags needed.
- WebVTT: first line `WEBVTT`, a blank line, then cues with `HH:MM:SS.mmm` (hours may be left out). Cue numbers are optional; `NOTE` blocks are skipped by the checker.
- Save as UTF-8 with LF line endings; the checker also reads CRLF and a BOM.
- Burn-in to the picture (ffmpeg `subtitles` filter) re-encodes the video and needs a font that has the Vietnamese or Japanese letters; check one frame by eye.
