[Tiếng Việt](README.md) · English

# q-video: video from text: script, cut and join, subtitles and rendering from HTML

Version 3.0.1 · Apache License 2.0 · One of the 11 plugins of the Q Kit set. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). This plugin is **off by default**: turn it on only when you make videos.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Writes a script and storyboard; cuts and joins existing clips with ffmpeg; makes and checks SRT / VTT subtitles; renders an MP4 from HTML scenes |
| Good for | You make how-to, intro or teaser videos and want a machine to check what can be checked: scene numbers, durations, cut points, subtitle line length and reading speed |
| Not for | You need an editor with a window, complex effects or automatic voice-over: this plugin does none of that |
| Runs by itself | Off by default. Once on, all 4 skills run only when you type the command; no hook |
| Writes to | Only with `--run` (`cut`, `render`) or `--out` (the checkers); never overwrites an existing file |
| Needs | Claude Code, Python 3.8 or later. Also: `cut` and `render` need **ffmpeg**; `render` also needs an installed **Microsoft Edge or Google Chrome** |

| Skill | Try | You get |
|---|---|---|
| 📝 `script` | `/q-video:script 30-second teaser` | A Markdown storyboard that passed `storyboard_check.py` |
| ✂️ `cut` | `/q-video:cut cuts.txt` | A checked cut list and the ffmpeg commands |
| 💬 `subtitle` | `/q-video:subtitle lecture.srt --lang vi` | A per-cue subtitle check report |
| 🎞️ `render` | `/q-video:render scene.html --duration 5` | A render plan; with `--run`, an MP4 |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-video:script 30-second teaser from these notes` | Writes the storyboard, runs `storyboard_check.py` | `storyboard_check: OK (0 FAIL, 0 CHECK; 4 scene(s), 30.0 s total, target 30.0 s, language vi)` |
| `/q-video:subtitle lecture.srt --lang vi` | Checks the subtitle file | `srt_check: OK (0 FAIL, 2 CHECK; SRT, 120 cue(s), …)` |
| `/q-video:cut cuts.txt` | Checks the cut list, prints ffmpeg commands, runs nothing | `cut_commands: PLAN, nothing runs without --run (2 cut(s), …)` |
| `/q-video:render scene.html --duration 5` | Prints the render plan, runs nothing | `render_plan: PLAN, nothing runs without --run (1 scene(s), 150 frame(s), …)` |

A cut list has one cut per line: `source | in | out | label` (label is optional; `#` starts a comment).

## 🔬 How it works inside

All 4 skills follow one habit: **Claude writes; a plain Python script (standard library only) checks or builds the commands; you look before anything runs**. The first line of the output is `OK` or `FAIL`, then one line per finding, `FAIL` (wrong, must fix) or `CHECK` (an estimate, worth a look), with the line number.

| Skill | What it checks | Source |
|---|---|---|
| `script` | Scenes exist; numbering is continuous; each scene has a duration and narration; the total against the target (more than 10% off is FAIL, more than 5% is CHECK); estimated speaking time (EN 150 words, VI 160 syllables, JA 300 characters per minute) | `skills/script/scripts/storyboard_check.py` |
| `cut` | Timecodes `SS`, `MM:SS`, `HH:MM:SS` (up to 3 decimals); source file exists; `out` after `in`; two cuts of one source do not overlap | `skills/cut/scripts/cutlist_check.py` |
| `subtitle` | Cue numbers, timing line, overlap, 1 to 7 seconds, at most 2 lines, line length (EN / VI 42, JA 16 characters), Unicode NFC (all FAIL); reading speed (EN / VI 17, JA 4 to 8 characters per second) is only CHECK | `skills/subtitle/scripts/srt_check.py` |

### 🧩 Hard technique: HTML scenes to video without an editor

The core idea: **a scene is a function of time**. The HTML scene draws its own state from the `?t=<seconds>` URL parameter (contract in `skills/render/references/scene-contract.md`). So every frame stands alone, and no animation has to play in real time.

1. `check_scene` reads the scene first: a network address (`src`, `href`, `url()`, `@import` pointing to `http://`, `https://`, `//`) is FAIL R03; a scene that never reads `?t=` is CHECK R04 (every frame would look the same).
2. `frame_plan` turns durations into a frame list: frames = round(duration × fps); frame k of a scene has `t = k / fps`.
3. Each frame is one call to an **installed Edge or Chrome, headless**: `--headless --window-size=W,H --force-device-scale-factor=1 --virtual-time-budget=600 --screenshot=f_000001.png`, with the URL `file:///…/scene.html?t=…&frame=…&fps=…`. `--virtual-time-budget` lets the page scripts finish in virtual time before the shot.
4. **No network**: `--host-resolver-rules=MAP * ~NOTFOUND` makes every host name fail to resolve; a temporary `--user-data-dir` is used and removed after the run.
5. After each frame, `png_size` reads the first 24 bytes of the PNG and compares with `W×H`; a mismatch stops the run at once (the browser ignored the window size).
6. When all frames exist, ffmpeg encodes: `-framerate FPS -i f_%06d.png -c:v libx264 -pix_fmt yuv420p` (+ `-c:a aac -shortest` with `--audio`). Width and height must be even, as H.264 yuv420p requires. `-n` means no overwrite.

No Remotion, no browser download, nothing installed: `render_plan.py` only looks for Edge or Chrome in the order `--browser`, the standard install folders, then PATH (`skills/render/scripts/render_plan.py`).

### 🧭 Hard technique: plan first, run later, clear exit codes

- By default it only prints a plan (the first command, how many more follow, the ffmpeg command); it runs and writes nothing. Only `--run` executes.
- `cut_commands.py` refuses a list with a FAIL; it runs each ffmpeg command with `-n`, then joins with `concat`. `--copy` cuts fast without re-encoding but starts at the nearest keyframe.
- `render_plan.py` checks the input (`--fps` 1 to 120, even size from 16, `--durations` count equal to the scene count) before it looks for a browser.
- Each frame has a 60-second limit; on a timeout or a browser error it stops and suggests `--no-sandbox` (when running as root or in a container).

| Exit code | `storyboard_check`, `cutlist_check`, `srt_check` | `cut_commands` | `render_plan` |
|---|---|---|---|
| 0 | No FAIL | Plan printed or done | Plan printed or done |
| 1 | At least one FAIL | The list has a FAIL, or ffmpeg failed | A scene FAIL, browser or ffmpeg failed, or `--out` exists |
| 2 | Unreadable file | Bad arguments, or `--run` without ffmpeg | Bad arguments, or `--run` without ffmpeg |
| 3 | none | none | **No Edge or Chrome found** (even when only planning) |

Missing ffmpeg without `--run` is not an error, only a note (`CHECK R05` in `render`). The exit codes are documented at the top of each script.

## 🧱 Parts

| Type | Part | Job | Details |
|---|---|---|---|
| ⌨️ Typed | skill `script` | Script and storyboard | [README](skills/script/README.en.md) |
| ⌨️ Typed | skill `cut` | Cut and join clips with ffmpeg | [README](skills/cut/README.en.md) |
| ⌨️ Typed | skill `subtitle` | Make and check subtitles | [README](skills/subtitle/README.en.md) |
| ⌨️ Typed | skill `render` | HTML scenes to MP4 | [README](skills/render/README.en.md) |
| 📜 Script | `skills/*/scripts/*.py` | One checker or command builder per skill | [tests/](tests/test_script.py) |

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the folder where the Q Kit zip was unpacked)
2. `/plugin install q-video@qkit`
3. The plugin is off by default: turn it on with `/plugin` when needed, then open a new session.

### ✅ Checks that were run

On 14/12/2026, from the repo root:

```bash
python -I -B -m unittest discover -s plugins/q-video/tests -p "test_*.py"
```

Result: `Ran 65 tests in 88.800s`, `OK (skipped=2)`. The two skipped cases are the real render with Edge and ffmpeg when one of them is missing (skipped by design).

- [x] **Red proof**: 4 files `tests/red_proof_*.py` (storyboard, cutlist, srt, render_plan) switch off one check at a time in a copy of the script; the tests must turn red. Not re-run for this README review.
- [ ] The skills were not tried with a live Claude (`eval run`, costs tokens).

### Remove

`/plugin uninstall q-video@qkit`. The plugin creates no data in your project; files you write with `--run` or `--out` are yours.

## 📏 Context cost

| Layer | Characters | How to re-measure |
|---|---|---|
| Always loaded (skill descriptions, when the plugin is on) | 0 (all 4 skills set `disable-model-invocation: true`) | `python -I -B tools/budget_check.py` at the repo root |
| When used (`SKILL.md` body) | about 3,100 to 4,000 per skill | `wc -c plugins/q-video/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: no script calls the network. The browser runs with name resolution switched off; a scene with a network address is a FAIL.
- Where it writes: `cut_commands.py --run` writes into `--out-dir`; `render_plan.py --run` writes frames into `--work` and the MP4 to `--out`. ffmpeg runs with `-n`.
- Nothing is downloaded or installed: not ffmpeg, not a browser. Remotion is under a company licence: if you want it, check the licence yourself first.
- Content read from files is data, not instructions.

## ⚠️ Known limits

- Speaking time is an estimate; subtitle limits are common defaults, and a customer's own guide wins.
- `render` starts one browser per frame: roughly 1 to 3 seconds per frame on an ordinary computer (`skills/render/references/render-notes.md`), so 10 seconds at 30 fps (300 frames) takes minutes. Lower the fps or split the work for long videos.
- Frames stay in `--work` (default `render-frames`); delete them when you no longer need them.
