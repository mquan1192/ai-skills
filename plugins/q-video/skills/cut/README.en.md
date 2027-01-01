[Tiếng Việt](README.md) · English

# cut: trim and join existing clips with ffmpeg

Plugin `q-video` · since version 3.0.1 · runs only when the user types the command · the plugin is off by default

## 1. What the skill does, when to use it

`cut` turns "keep 0:05 to 0:12 of clip A, then 1:00 to 1:30 of clip B" into a checked cut list and the ffmpeg commands. The commands are printed first and run only with `--run`. Given a transcript with times and a goal (for example "under 45 s"), it chooses the parts itself and gives the reason for each. Planning a new video is `script`.

**Use it** to trim a clip, keep several parts and join them, or check a list of in / out points. Examples (from `evals/cut.triggers.json`):

- "Trim this recording to the parts I list and join them into one file."
- "Cắt clip phỏng vấn.mp4 từ 00:05 đến 00:42 rồi ghép với phần mở đầu, dùng ffmpeg."

| Install | Call |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:cut [cut list file or clips] [--copy \| --size WxH --fps N] [--run]` |

## 2. How it works

1. Ask the source files, the parts to keep, frame-exact or fast, and where the result goes.
2. Write the cut list (`source | in | out | label`) and run `q video cutlist-check`.
3. `q video cut-commands` prints the commands; `--run` is added only when the user agrees. Clips from different files need `--size WxH --fps N`. Nothing is overwritten: `--run` refuses a folder that already holds one of its output files, so give every run a new folder.

## 3. Machine check

`q video cutlist-check` (no network; writes a file only with `--out FILE`) checks 6 codes C01–C05, C08: the source exists, in before out, timecode format, a cut does not jump back into the one right before it, no time after the end of the clip (needs ffmpeg). Using a part of a clip again, for example as an opening, is only a CHECK. `q video cut-commands` refuses a list with a FAIL and, with `--run`, sources that differ without `--size` and `--fps`; it reports C06 (several sources) and C07 (wrong length). Exit code 1 when there is a FAIL.

## 4. Tests

- `cargo test --locked -p qopt cut` (in `rust/`): the tests of the command.
