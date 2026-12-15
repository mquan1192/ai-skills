# ffmpeg notes for cutting (cut skill)

## 1. Exact or fast

| Mode | Command shape | Result |
|---|---|---|
| Default (re-encode) | `-ss IN -i SRC -t DURATION -c:v libx264 -c:a aac OUT` | frame-accurate start; slower; quality set by the encoder defaults |
| `--copy` | `-ss IN -i SRC -t DURATION -c copy -avoid_negative_ts make_zero OUT` | very fast, no quality loss, but the start snaps to a keyframe, so the part can begin a little early or show a frozen first frame |

`-ss` before `-i` seeks in the input; `-t` is the length (out minus in), so the cut list's `out` is never used as a raw `-to`.

## 2. Safety

- `-n` makes ffmpeg stop instead of overwriting an existing output.
- `-hide_banner -loglevel error` keeps the screen short; remove `-loglevel error` to see details when something fails.
- The scripts never run a command through a shell; each command is an argument list.
- No network is used. Hardware encoders, filters from the web and downloaded presets are outside this skill.

## 3. Common follow-ups (typed by the user)

- Audio only: `-vn -c:a aac out.m4a`.
- Change size: `-vf scale=1280:-2`; the `-2` keeps an even height, which H.264 needs.
- Burn subtitles: `-vf subtitles=file.srt`; the font must contain the letters (Vietnamese, Japanese).
- Check a result: `ffmpeg -hide_banner -i out.mp4` prints duration and streams; play the joins.

## 4. When a cut looks wrong

- A black or frozen first frame with `--copy`: use the default re-encode.
- Audio and picture drift after a join: the parts have different frame rates or sample rates; re-encode all parts with the same settings.
- Duration differs by a fraction of a second: normal for re-encode with frame rounding; compare with the frame rate.
