# ffmpeg notes for cutting (cut skill)

## 1. Exact or fast

| Mode | Command shape | Result |
|---|---|---|
| Default (re-encode) | `-ss IN -i SRC -t DURATION -c:v libx264 -pix_fmt yuv420p -c:a aac OUT` | frame-accurate start; slower; quality set by the encoder defaults |
| `--copy` | `-ss IN -i SRC -t DURATION -c copy -avoid_negative_ts make_zero OUT` | very fast, no quality loss, but the part starts at a keyframe |

`-ss` before `-i` seeks in the input; `-t` is the length (out minus in), so the cut list's `out` is never used as a raw `-to`.

With `--copy` the part starts at the keyframe before the in point, so it can be longer than asked by up to one keyframe interval (often several seconds). List the keyframes first and offer the nearest one:

`ffprobe -v error -select_streams v:0 -skip_frame nokey -show_entries frame=pts_time -of csv=p=0 CLIP`

Seen: keyframes at 0 s and 3 s, 1.5 s asked from 1.5 s on, 3.07 s written; with the in point on the keyframe (3 s), 1.57 s. After a `--copy` cut, compare the real duration with the cut list (CHECK C07).

## 2. Safety

- `-n` makes ffmpeg leave an existing output alone. It still exits with 0, so commands typed by hand look done in a used folder; `--run` refuses such a folder.
- `-hide_banner -loglevel error` keeps the screen short; remove `-loglevel error` to see details when something fails.
- `q video cut-commands` never runs a command through a shell; each command is an argument list.
- No network is used. Hardware encoders, filters from the web and downloaded presets are outside this skill.

## 3. Common follow-ups (typed by the user, or run after a yes)

- Audio only: `-vn -c:a aac out.m4a`.
- Change size: `-vf scale=1280:-2`; the `-2` keeps an even height, which H.264 needs.
- Portrait 9:16 from the middle of a wide clip: `-vf "crop=ih*9/16:ih,scale=1080:1920,setsar=1"`. Look at one frame: the subject may stand outside the middle. (`--size 1080x1920` pads with bars instead of cropping.)
- Loudness, two passes. The target comes from the platform or the client: ask, do not guess. First pass, writes nothing: `ffmpeg -i in.mp4 -af loudnorm=I=T_I:TP=T_TP:LRA=T_LRA:print_format=json -f null -` with the target numbers as `T_I`, `T_TP`, `T_LRA`. Second pass, with the numbers it printed: `-c:v copy -af "loudnorm=I=T_I:TP=T_TP:LRA=T_LRA:measured_I=input_i:measured_TP=input_tp:measured_LRA=input_lra:measured_thresh=input_thresh:offset=target_offset:linear=true" -ar 48000 -c:a aac`. Without `-ar` the filter can write 192 kHz sound.
- Subtitles (selectable track or burned in, fonts for Vietnamese and Japanese): `references/burn-in.md` of the `subtitle` skill in this plugin.
- Check a result: `ffmpeg -hide_banner -i out.mp4` prints duration and streams; play the joins.

## 4. When a cut looks wrong

- A black or frozen first frame with `--copy`: use the default re-encode.
- Audio and picture drift or stop early after a join: the parts have different streams; run again with `--size` and `--fps` (`cutlist-format.md` § 4).
- Duration differs by a fraction of a second: normal for re-encode with frame rounding; compare with the frame rate.
