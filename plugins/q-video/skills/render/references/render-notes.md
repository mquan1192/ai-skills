# Render notes (render skill)

## 1. Plan and cost

- Frames = sum of `duration x fps` over the scenes. Each frame is one browser start: expect roughly 1 to 3 seconds per frame on an ordinary computer, so a 10 s clip at 30 fps (300 frames) takes minutes. Say the number before `--run`; lower the fps (24, 15) or split the work when it is large.
- The encode step is fast compared with the capture.
- The frames stay in the work folder (default `render-frames`) so a failed run can be looked at; delete it when you are done.

## 2. The browser

- Looked up in this order: `--browser` (alias `--chrome`), the standard install folders (Microsoft Edge and Google Chrome under Program Files on Windows, the usual application folders on macOS, `/usr/bin` on Linux), then PATH.
- The script always passes `--headless --disable-gpu --no-first-run` and a new temporary `--user-data-dir` (removed after the run), `--window-size`, `--hide-scrollbars`, `--force-device-scale-factor=1`, `--virtual-time-budget=600` and a rule that makes every host name fail to resolve.
- Not found: exit code 3 and a message. Install Microsoft Edge or Google Chrome, or pass `--browser` with the path of the program. A browser that runs as root or in a container may need `--no-sandbox`.
- A frame whose PNG size is not the window size stops the run (a browser that ignored `--window-size`).

## 3. ffmpeg

`-framerate FPS -i f_%06d.png -c:v libx264 -pix_fmt yuv420p -r FPS OUT` and, with `--audio`, `-c:a aac -shortest`. `yuv420p` plays everywhere and needs even sizes. ffmpeg never overwrites (`-n`); a second run needs a new `--out`.

## 4. Other tools

- A video library built on browser rendering (for example Remotion) is optional: it is under a company licence for larger organisations, so check its licence before you use it yourself. This plugin does not depend on it and never installs it.
- Ideas shared with such tools: a scene as a function of time, frames captured by a browser, encoded by ffmpeg.

## 5. Typical problems

| Symptom | Cause | Fix |
|---|---|---|
| every frame the same | scene ignores `?t=` | read `t` as in the contract (CHECK R04) |
| blank frame | scene waits for a network resource | use a local file (FAIL R03) |
| wrong letters | font without the diacritics | load a local font with `@font-face` |
| browser failed on frame 1 | sandbox or a locked profile | try `--no-sandbox`; close other browser windows of the same program |
| frame size mismatch | window size not honoured | use another browser with `--browser` |
