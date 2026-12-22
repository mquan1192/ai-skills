[Tiếng Việt](README.md) · English

# render: video from HTML scenes

Plugin `q-video` · since version 3.1.0 · runs only when the user types the command · the plugin is off by default

## 1. What the skill does, when to use it

`render` builds a short video from HTML pages: each scene draws itself from the time in its URL (`?t=seconds`), an installed Edge or Chrome takes one PNG per frame, ffmpeg joins them into an MP4. The plan is printed first and runs only with `--run`. The scenes' content is written with `script`; trimming ready clips is `cut`.

**Use it** for animated titles, explainers and moving charts made with HTML / CSS / JS. Examples (from `evals/render.triggers.json`):

- "Render these HTML scenes to frames with headless Chrome and encode an MP4."
- "Dựng video 5 giây từ trang HTML này: chụp từng khung hình rồi mã hóa MP4 bằng ffmpeg."

| Install | Call |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:render [scene.html ...] [--duration S] [--fps N] [--run]` |

## 2. How it works

1. Ask the size (default 1280x720), fps, each scene's duration and an audio file if any.
2. Each scene is an HTML file as in `references/scene-contract.md`: it reads `?t=` and uses no network. CSS animation and GSAP are driven from that time.
3. `q video render-plan` prints the frame count and the commands; only `--run` captures and encodes. No Edge or Chrome found: exit code 3 and a how-to.

## 3. Machine check

`q video render-plan` checks the scenes: readable (R01), no network address (R03), reads the time (R04), ffmpeg found (R05). Exit codes: 0 done, 1 scene or command failure, 2 bad arguments, no ffmpeg or no audio file, 3 no browser.

## 4. Tests

These files test the earlier Python version of the commands.

- `python -I -B tests/test_render.py`: no real browser needed (paths are faked); one quick smoke test renders 1 second when Edge or Chrome and ffmpeg exist and is skipped otherwise.
- `python -I -B tests/red_proof_render_plan.py`: mutants of the script, the exit-code-3 path included.
