# Render notes (render skill)

## 1. Plan and cost

- Frames = sum of `duration x fps` over the scenes. Each frame is one browser start: expect roughly 1 to 3 seconds per frame on an ordinary computer, so a 10 s clip at 30 fps (300 frames) takes minutes. Say the number before `--run`; lower the fps (24, 15) or split the work when it is large.
- The encode step is fast compared with the capture.
- The frames stay in the work folder (default `render-frames`) so a failed run can be looked at; delete it when you are done.

## 2. The browser

- Looked up in this order: `--browser` (alias `--chrome`), the standard install folders (Microsoft Edge and Google Chrome under Program Files on Windows, the usual application folders on macOS, `/usr/bin` on Linux), then PATH.
- The command always passes `--headless --disable-gpu --no-first-run` and a new temporary `--user-data-dir` (removed after the run), `--window-size`, `--hide-scrollbars`, `--force-device-scale-factor=1`, `--virtual-time-budget=600` and a rule that makes every host name fail to resolve.
- Not found: exit code 3 and a message. Install Microsoft Edge or Google Chrome, or pass `--browser` with the path of the program. A browser that runs as root or in a container may need `--no-sandbox`.
- Time limits: 180 s for the first frame, 60 s for each later one. The first start of a browser reads the whole program from the disk; 10 to 27 s were measured on GitHub's Linux machines, and less than 1 s for the starts after it. After the limit the run stops with exit code 1; run it once more before you change the browser.
- A frame whose PNG size is not the window size stops the run (a browser that ignored `--window-size`).
- One frame by hand: `BROWSER --headless --disable-gpu --hide-scrollbars --force-device-scale-factor=1 --window-size=1280,720 --virtual-time-budget=600 "--host-resolver-rules=MAP * ~NOTFOUND" --screenshot=f_000001.png "file:///.../scene.html?t=0.0000&frame=1&fps=30"`.

## 3. ffmpeg

```text
ffmpeg -n -framerate FPS -i f_%06d.png -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" -c:v libx264 -crf 18 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -r FPS -movflags +faststart OUT.mp4
```

- With `--audio FILE`: `-i FILE` after the frames and `-c:a aac -af apad -shortest` before `-movflags`. The video keeps its full length; a shorter sound ends in silence, a longer one is cut at the last frame.
- The BT.709 filter and tags keep the colours of the page. Without them a red `#DD3333` came back as `#EA412F` when read as BT.709; with them as `#DB3031`.
- `-crf 18` is a choice from experience, not a rule: a higher number makes a smaller file. `yuv420p` plays almost everywhere and needs even sizes. `+faststart` lets a web player start before the whole file is loaded.
- ffmpeg never overwrites (`-n`); a second run needs a new `--out`. To change only the encoding, run the line above on the frames that are still in the work folder.

## 4. Other tools

- A video library built on browser rendering is optional. This plugin does not depend on one and never installs it.
- Remotion (`LICENSE.md` in github.com/remotion-dev/remotion, read 2026-12-22) is free for individuals, for non-profit organisations and for companies with up to 3 employees, and for a trial without commercial use; other companies need its Company License. From version 5.0 contractors and founders count too: a company with a headcount of 4 or more needs the licence. Read the current text before you use it.
- Ideas shared with such tools: a scene as a function of time, frames captured by a browser, encoded by ffmpeg.

## 5. Typical problems

| Symptom | Cause | Fix |
|---|---|---|
| every frame the same | scene ignores `?t=` | read `t` as in the contract (CHECK R04) |
| blank frame | scene waits for a network resource | use a local file (FAIL R03) |
| a part of the scene is missing, no error | `<script type="module" src>` is blocked on `file://` | use classic scripts (`scene-contract.md` § 2) |
| colours differ from the page | file made without the BT.709 filter and tags | encode the frames again with § 3 |
| wrong letters | font without the diacritics | load a local font with `@font-face` |
| browser failed on frame 1 | sandbox or a locked profile | try `--no-sandbox`; close other browser windows of the same program |
| frame size mismatch | window size not honoured | use another browser with `--browser` |
