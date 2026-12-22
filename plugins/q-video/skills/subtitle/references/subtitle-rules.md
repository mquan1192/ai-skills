# Subtitle rules (subtitle skill)

The limits are common practice used as defaults, not a standard of one broadcaster. A client guide that says otherwise wins: check the file against its numbers by hand, and say in the hand-over which T05, T07, T08 or T10 lines you left because of it.

## 1. Limits the checker uses

| Item | EN | VI | JA | Level |
|---|---|---|---|---|
| Cue duration | 1 to 7 s | 1 to 7 s | 1 to 7 s | FAIL (T05) |
| Lines per cue | at most 2 | at most 2 | at most 2 | FAIL (T07) |
| Characters per line | 42 | 42 | 16 | FAIL (T08) |
| Reading speed, characters per second | at most 17 | at most 17 | 4 to 8 | CHECK (T10) |

Counting: EN and VI count every character of the cue including spaces (lines joined by one space); JA counts characters without spaces. Tags (`<i>`, `<v Name>`, `<c.red>`) are not counted; in WebVTT `&amp;` counts as one character. A JA cue below 4 characters per second is flagged only when it lasts 2 s or more.

## 2. All codes

| Code | Level | Meaning |
|---|---|---|
| T01 | FAIL | SRT cue numbers are missing, skip or repeat |
| T02 | FAIL | timing line missing or unreadable; or the file has no cue. WebVTT must write `HH:MM:SS.mmm`: a dot, then exactly 3 digits; a player drops a cue with a comma |
| T02 | CHECK | an SRT time written with a dot; some players want the comma |
| T03 | FAIL | cue ends at or before it starts |
| T04 | FAIL in SRT, CHECK in WebVTT | cue starts before the previous one ends. The WebVTT standard allows it (two speakers); look whether it is meant |
| T05 | FAIL | cue shorter than 1 s or longer than 7 s |
| T06 | FAIL | cue has no text |
| T07 | FAIL | more than 2 lines |
| T08 | FAIL | line longer than the limit of the language |
| T09 | FAIL | text is not in Unicode NFC |
| T10 | CHECK | reading speed out of range |
| T11 | CHECK | a Japanese line (`--lang ja`) starts with a mark that belongs to the line before (`、。」』）！？`), a small kana or `ー` |

## 3. Writing and translating cues

- Break at a phrase boundary; keep an article with its noun, a name or a number on one line. In Japanese, move a closing mark or a small kana from the start of a line to the end of the line before (T11).
- Keep the same terms as the glossary or the narration. Do not translate product names or commands.
- Vietnamese is longer than English by roughly 10 to 20 %; when a cue is too long, cut words of the sentence, not the meaning, or split it at a pause.
- When a speaker changes inside a cue, put each speaker on a line starting with a dash.
- A cue that only sounds ("[music]") is optional text; use one style across the file.

## 4. Format notes

- SRT: number line, `HH:MM:SS,mmm --> HH:MM:SS,mmm`, text, blank line. No styling tags needed.
- WebVTT: first line `WEBVTT`, a blank line, then cues with `HH:MM:SS.mmm` (hours may be left out). Cue numbers are optional; `NOTE` blocks are skipped by the checker.
- Save as UTF-8 with LF line endings; the checker also reads CRLF and a BOM.
- Putting the file on a video: `burn-in.md`.

## 5. Times from an audio file

Only when the user already has whisper.cpp and a model:

`whisper-cli -m MODEL -f audio.wav -l ja --output-srt`

- Always set `-l` (`vi`, `en`, `ja`); the default is `en`. Recent versions also read flac, mp3 and ogg. For a video, take the sound out in the form every version reads: `ffmpeg -n -i in.mp4 -vn -ar 16000 -ac 1 -c:a pcm_s16le audio.wav`.
- A model is a download of 75 MiB (tiny) to 2.9 GiB (large-v3). Never fetch the program or a model; ask.
- The result is a draft: check names, numbers and cue lengths, and delete text over music or silence, where the program can invent sentences. Then run the check.
- No such program: ask for the times.
