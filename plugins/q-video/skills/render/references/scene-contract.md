# Scene contract (render skill)

A scene is one HTML file that shows one moment of the video for the time it is given. The same time always gives the same picture, so a frame can be taken at any time, in any order.

## 1. The URL

The script opens `file:///.../scene.html?t=1.2000&frame=37&fps=30`:

| Parameter | Meaning |
|---|---|
| `t` | seconds from the start of this scene (a number with decimals) |
| `frame` | frame number in the whole video, from 1 |
| `fps` | frames per second |

## 2. Minimal scene

```html
<!doctype html>
<meta charset="utf-8">
<body style="margin:0;background:#fff">
<div id="box" style="position:absolute;top:80px;width:80px;height:80px;background:#d33"></div>
<script>
  var t = parseFloat(new URLSearchParams(location.search).get("t") || 0);
  document.getElementById("box").style.left = (t * 200) + "px";   // 200 px per second
</script>
```

Rules for a scene:

- Draw everything from `t` only. No `setTimeout`, no `requestAnimationFrame` loops, no CSS animation that runs on its own clock; if you use a CSS animation, pause it and set `animation-delay` to `-t s`.
- No `Math.random()` or clock reading (`Date.now()`); a random look uses a fixed seed.
- Every font, image and script is a file next to the scene, used by a relative path. The browser runs with name resolution off, so a network address shows nothing, and `render_plan.py` reports it as FAIL R03.
- Use fonts that contain the letters of the language (Vietnamese diacritics, Japanese); a local font file is loaded with `@font-face` and a relative `src`.
- The page size is the window size: 1280x720 by default; lay out for it with no scroll bars.
- Easing: write it as a function of `t`, for example `p = Math.min(1, t / 0.6); eased = 1 - (1 - p) * (1 - p)`.

## 3. Static or slow scenes

A scene that never changes needs one frame, not hundreds: set a low `--fps` (for example 2) and the real duration; ffmpeg repeats the frame rate you give. A scene that never reads `t` is reported as CHECK R04 so the choice is deliberate.

## 4. Several scenes

Pass the files in order with `--durations 3,5,2`. Frames are numbered once for the whole video; `t` restarts at 0 for each scene. A cross-fade is made inside a scene (draw both pictures for the last second), not by the script.

## 5. Checker codes of `render_plan.py`

| Code | Level | Meaning |
|---|---|---|
| R01 | FAIL | scene file cannot be read |
| R03 | FAIL | scene refers to a network address |
| R04 | CHECK | scene never reads the time from the URL |
| R05 | CHECK | ffmpeg not found |
