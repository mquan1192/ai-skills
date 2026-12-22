# Scene contract (render skill)

A scene is one HTML file that shows one moment of the video for the time it is given. The same time always gives the same picture, so a frame can be taken at any time, in any order.

## 1. The URL

The command opens `file:///.../scene.html?t=1.2000&frame=37&fps=30`:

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

- Draw everything from `t` only. No `setTimeout`, no `requestAnimationFrame` loops, no animation that runs on its own clock. CSS animation and GSAP are fine when `t` drives them (table below).
- No `Math.random()` or clock reading (`Date.now()`); a random look uses a fixed seed.
- Every font, image and script is a file next to the scene, used by a relative path. The browser runs with name resolution off, so a network address shows nothing, and `q video render-plan` reports it as FAIL R03. A normal link (`<a href>`) is not reported.
- Use fonts that contain the letters of the language (Vietnamese diacritics, Japanese); a local font file is loaded with `@font-face` and a relative `src`.
- Use classic scripts. `<script type="module" src>` does not load from `file://`; the frame is captured without it and no error is shown.
- The page size is the window size: 1280x720 by default, 1080x1920 for a portrait video (`--width 1080 --height 1920`); lay out for it with no scroll bars.
- Look at one frame from the middle before the full render.
- Easing: write it as a function of `t`, for example `p = Math.min(1, t / 0.6); eased = 1 - (1 - p) * (1 - p)`.

Drive an animation from `t` (put this in the last script of the page):

| Animation | Code |
|---|---|
| CSS animation, Web Animations | `document.getAnimations().forEach(function (a) { a.pause(); a.currentTime = t * 1000; });` |
| one CSS animation, no loop over all | `animation-play-state: paused` in the CSS, and `el.style.animationDelay = -t + "s";` |
| GSAP | `var tl = gsap.timeline({ paused: true }); /* tl.fromTo(...) */ tl.seek(t);` |

- Set `animation-fill-mode: both`; without it an element jumps back to its first look when its animation is over.
- GSAP: load `gsap.min.js` from a file next to the scene, put every tween on that one timeline, and prefer `fromTo`, which states both ends.

## 3. Static or slow scenes

A scene that never changes needs one frame, not hundreds: set a low `--fps` (for example 2) and the real duration; ffmpeg repeats the frame rate you give. A scene that never reads `t` is reported as CHECK R04 so the choice is deliberate.

## 4. Several scenes

Pass the files in order with `--durations 3,5,2`. Frames are numbered once for the whole video; `t` restarts at 0 for each scene. A cross-fade is made inside a scene (draw both pictures for the last second), not by the command.

## 5. Codes of `q video render-plan`

| Code | Level | Meaning |
|---|---|---|
| R01 | FAIL | scene file cannot be read |
| R03 | FAIL | scene loads something from a network address (`src`, `href`, `srcset`, `url()`, `@import`, `fetch`, `import`) |
| R04 | CHECK | scene never reads the time from the URL |
| R05 | CHECK | ffmpeg not found |
