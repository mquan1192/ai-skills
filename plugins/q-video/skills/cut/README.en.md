[Tiếng Việt](README.md) · English

# cut: trim and join existing clips with ffmpeg

Plugin `q-video` · since version 3.0.1 · called by the model or typed by the user · the plugin is off by default

## 1. What the skill does, when to use it

`cut` turns "keep 0:05 to 0:12 of clip A, then 1:00 to 1:30 of clip B" into a checked cut list and the ffmpeg commands. The commands are printed first and run only with `--run`. Planning a new video is `script`.

**Use it** to trim a clip, keep several parts and join them, or check a list of in / out points. Examples (from `evals/cut.triggers.json`):

- "Trim this recording to the parts I list and join them into one file."
- "Cắt clip phỏng vấn.mp4 từ 00:05 đến 00:42 rồi ghép với phần mở đầu, dùng ffmpeg."

| Install | Call |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:cut [cut list file or clips] [--copy] [--run]` |

## 2. How it works

1. Ask the source files, the parts to keep, frame-exact or fast, and where the result goes.
2. Write the cut list (`source | in | out | label`) and run `cutlist_check.py`.
3. `cut_commands.py` prints the commands; add `--run` only when the user agrees. ffmpeg never overwrites (`-n`).

## 3. Machine check

`scripts/cutlist_check.py` (Python standard library, no network, writes nothing) checks 5 codes C01–C05: the source exists, in before out, no overlap, timecode format. `scripts/cut_commands.py` refuses a list with a FAIL. Exit code 1 when there is a FAIL.

## 4. Tests

- `python -I -B tests/test_cut.py`: every code, the printed commands, a run with ffmpeg when it exists (skipped otherwise).
- `python -I -B tests/red_proof_cutlist_check.py`: mutants of the script; each must make the tests FAIL.
