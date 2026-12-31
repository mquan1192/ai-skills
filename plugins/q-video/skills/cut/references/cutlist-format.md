# Cut list format (cut skill)

## 1. One cut per line

```text
# source | in | out | label
interview.mp4 | 00:00:05 | 00:00:12.5 | intro
interview.mp4 | 1:00 | 1:30 | answer
broll.mp4 | 3 | 9.5
```

- Fields are separated by `|`; the label is optional; `#` starts a comment; blank lines are ignored.
- The source is read relative to the folder of the cut list (or `--base-dir`). Use `/` or `\` as your system does.
- The order of the lines is the order of the result.

## 2. Timecodes

`SS`, `SS.mmm`, `MM:SS`, `MM:SS.mmm`, `HH:MM:SS`, `HH:MM:SS.mmm`. At most 3 decimals; seconds below 60; with hours given, minutes below 60.

## 3. Codes

`q video cutlist-check` (exit code 1 when there is a FAIL):

| Code | Level | Meaning |
|---|---|---|
| C01 | FAIL | source file not found (reported once per file) |
| C02 | FAIL | `out` is not later than `in` |
| C03 | FAIL | the cut starts inside the cut right before it and goes on after it: the join jumps back and shows the shared time twice (touching, out = next in, is allowed) |
| C03 | CHECK | a part of the same source is shown again elsewhere in the list: right for an opening or a repeat |
| C04 | FAIL | timecode not readable |
| C05 | FAIL | line is not `source | in | out [| label]` |
| C08 | FAIL | `in` is at or after the end of the source: the part would be empty |
| C08 | CHECK | `out` is more than 0.5 s after the end of the source: the part would be shorter than asked |

C08 needs ffmpeg on PATH (`cut-commands`: the one of `--ffmpeg`); without it the length is not checked and the summary says so.

`q video cut-commands` (CHECK, exit code 0):

| Code | Meaning |
|---|---|
| C06 | the cuts come from several files and `--size`, `--fps` are missing (plan only; `--run` compares the files itself) |
| C07 | the finished file is more than 0.5 s longer or shorter than the cut list asks |

## 4. Joining, and the output of `q video cut-commands`

- One command per cut, writing `cut_001.mp4`, `cut_002.mp4` ... into `--out-dir` (default `cuts`), then a `concat.txt` and one concat command for the final file (`--final`, default `final.mp4`; a bare name goes into `--out-dir`, a name with a folder part such as `./short.mp4` goes exactly there). One cut without `--size` writes the final file directly.
- The join copies streams. It needs parts with the same size, frame rate, pixel format, sample rate, channels and the same streams. Re-encoding alone does not make them equal: three different clips joined that way ended with 3.7 s of sound under 6 s of picture, and ffmpeg reported no error.
- Before joining clips from different files, compare them:
  `ffprobe -v error -show_entries stream=codec_type,width,height,r_frame_rate,pix_fmt,sample_rate,channels -of csv CLIP`
- They differ: give `--size WxH --fps N` (always together, never with `--copy`). Every part is scaled to fit, padded with black bars, set to that frame rate, `yuv420p` and 48 kHz stereo; a clip without sound gets silence.
- Without the two options `--run` compares the files first. When they differ it prints what each one holds, writes nothing and exits with 1.

By hand, the same for one part:

```text
ffmpeg -n -ss IN -i CLIP -t LENGTH -vf "scale=W:H:force_original_aspect_ratio=decrease,pad=W:H:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=FPS,format=yuv420p" -c:v libx264 -c:a aac -ar 48000 -ac 2 PART
```

A clip without sound: add `-f lavfi -i anullsrc=r=48000:cl=stereo` after `-i CLIP`, and `-map 0:v:0 -map 1:a:0` before `-vf`.

Join by hand: `concat.txt` holds one line per part, `file 'cut_001.mp4'`; then `ffmpeg -n -f concat -safe 0 -i concat.txt -c copy -movflags +faststart final.mp4`.

After a join, compare the length of the picture and of the sound: `ffprobe -v error -show_entries stream=codec_type,duration -of csv OUT`. A few hundredths of a second is normal; a larger gap means a bad join.
