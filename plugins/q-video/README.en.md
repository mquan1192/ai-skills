[Tiếng Việt](README.md) · English

# q-video: video from text: script, cut and join, subtitles and rendering from HTML

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). This plugin is **off by default**: turn it on only when you make videos.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Writes a script and storyboard; cuts and joins existing clips with ffmpeg; makes and checks SRT / VTT subtitles; renders an MP4 from HTML scenes |
| Good for | You make how-to, intro or teaser videos and want a machine to check what can be checked: scene numbers, durations, cut points, subtitle line length and reading speed |
| Not for | You need an editor with a window, complex effects or automatic voice-over: this plugin does none of that |
| Runs by itself | Off by default. Once on, `subtitle` comes by itself with a `.srt` or `.vtt` file, through the `q-core` router; the other 3 run only when you type the command |
| Writes to | Only with `--run` (`cut`, `render`) or `--out` (the checkers). Existing files are never overwritten, except by a checker run with `--force` |
| Needs | Claude Code and the `q` command of the q-core plugin (Windows x64, Linux x64); without `q` the skill says what to check by hand. Also: `cut` and `render` need **ffmpeg**; `render` also needs an installed **Microsoft Edge or Google Chrome** |

| Skill | Try | You get |
|---|---|---|
| 📝 `script` | `/q-video:script 30-second teaser` | A Markdown storyboard that passed the check |
| ✂️ `cut` | `/q-video:cut cuts.txt` | A checked cut list and the ffmpeg commands |
| 💬 `subtitle` | `/q-video:subtitle lecture.srt --lang vi` | A per-cue subtitle check report; how to put the subtitles on the video |
| 🎞️ `render` | `/q-video:render scene.html --duration 5` | A render plan; with `--run`, an MP4 |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-video:script 30-second teaser from these notes` | Writes the storyboard, runs `q video storyboard-check` | `storyboard_check: OK (0 FAIL, 0 CHECK; 4 scene(s), 30.0 s total, target 30.0 s, language vi)` |
| `/q-video:subtitle lecture.srt --lang vi` | Checks the subtitle file | `srt_check: OK (0 FAIL, 2 CHECK; SRT, 120 cue(s), …)` |
| `/q-video:cut cuts.txt` | Checks the cut list, prints ffmpeg commands, runs nothing | `cut_commands: PLAN, nothing runs without --run (2 cut(s), …)` |
| `/q-video:render scene.html --duration 5` | Prints the render plan, runs nothing | `render_plan: PLAN, nothing runs without --run (1 scene(s), 150 frame(s), …)` |

A cut list has one cut per line: `source | in | out | label` (label is optional; `#` starts a comment). Clips from different files: add `--size 1280x720 --fps 30`.

## 🔬 How it works inside

All 4 skills follow one habit: **Claude writes; a `q video …` command checks or builds the commands; you look before anything runs**. The first line of the output is `OK` or `FAIL`, then one line per finding, `FAIL` (wrong, must fix) or `CHECK` (an estimate, worth a look), with the line number.

| Skill | What it checks | Command |
|---|---|---|
| `script` | Scenes exist; numbering is continuous; each scene has a duration and narration; the total against the target (more than 10% off is FAIL, more than 5% is CHECK); estimated speaking time (EN 150 words, VI 160 syllables, JA 300 characters per minute) | `q video storyboard-check` |
| `cut` | Timecodes `SS`, `MM:SS`, `HH:MM:SS` (up to 3 decimals); source file exists; `out` after `in` and not after the end of the clip; a cut does not jump back into the one before it | `q video cutlist-check` |
| `subtitle` | Cue numbers, timing line, overlap (CHECK in VTT), 1 to 7 seconds, at most 2 lines, line length (EN / VI 42, JA 16 characters), Unicode NFC (all FAIL); reading speed (EN / VI 17, JA 4 to 8 characters per second) and a Japanese line that starts with `。` and the like are only CHECK | `q video srt-check` |

### 🧩 Hard technique: HTML scenes to video without an editor

The core idea: **a scene is a function of time**. The HTML scene draws its own state from the `?t=<seconds>` URL parameter (contract in `skills/render/references/scene-contract.md`). So every frame stands alone, and no animation has to play in real time.

1. The scene is read first: loading from a network address (`src`, `href`, `srcset`, `url()`, `@import`, `fetch`, `import`) is FAIL R03; a scene that never reads `?t=` is CHECK R04 (every frame would look the same).
2. Durations are turned into a frame list: frames = round(duration × fps); frame k of a scene has `t = k / fps`.
3. Each frame is one call to an **installed Edge or Chrome, headless**: `--headless --window-size=W,H --force-device-scale-factor=1 --virtual-time-budget=600 --screenshot=f_000001.png`, with the URL `file:///…/scene.html?t=…&frame=…&fps=…`. `--virtual-time-budget` lets the page scripts finish in virtual time before the shot.
4. **No network**: `--host-resolver-rules=MAP * ~NOTFOUND` makes every host name fail to resolve; a temporary `--user-data-dir` is used and removed after the run.
5. After each frame the first 24 bytes of the PNG are read and compared with `W×H`; a mismatch stops the run at once (the browser ignored the window size).
6. When all frames exist, ffmpeg encodes: H.264 with `-crf 18`, converted and tagged as BT.709 so the colours match the page, `+faststart` for the web; with `--audio` the sound is filled with silence or cut, so the video keeps its length. Width and height must be even, as H.264 yuv420p requires. `-n` means no overwrite.

No Remotion, no browser download, nothing installed: `q video render-plan` only looks for Edge or Chrome in the order `--browser`, the standard install folders, then PATH.

### 🧭 Hard technique: plan first, run later, clear exit codes

- By default it only prints a plan (the first command, how many more follow, the ffmpeg command); it runs and writes nothing. Only `--run` executes.
- `q video cut-commands` refuses a list with a FAIL; it runs each ffmpeg command with `-n`, then joins with `concat`. `--copy` cuts fast without re-encoding but starts at the keyframe before the in point.
- Joining clips of different size, frame rate or sound gives a broken file, and ffmpeg reports no error. So `--run` refuses when the sources differ; `--size WxH --fps N` brings every part to one shape and gives a silent clip a silent track. After the run the length is compared with the cut list (C07).
- `q video render-plan` checks the input (`--fps` 1 to 120, even size from 16, `--durations` count equal to the scene count) before it looks for a browser.
- The first frame has a 180-second limit, because the first start of a browser reads the whole program from the disk; each later frame has 60 seconds. On a timeout or a browser error it stops and suggests `--no-sandbox` (when running as root or in a container).

| Exit code | `storyboard-check`, `cutlist-check`, `srt-check` | `cut-commands` | `render-plan` |
|---|---|---|---|
| 0 | No FAIL | Plan printed or done | Plan printed or done |
| 1 | At least one FAIL | The list has a FAIL, the sources differ, or ffmpeg failed | A scene FAIL, browser or ffmpeg failed, or `--out` exists |
| 2 | Unreadable file, or the `--out` file exists | Bad arguments, or `--run` without ffmpeg or onto a file that exists | Bad arguments, or `--run` without ffmpeg or the `--audio` file |
| 3 | none | none | **No Edge or Chrome found** (even when only planning) |

Missing ffmpeg without `--run` is not an error, only a note (`CHECK R05` in `render`).

## 🧱 Parts

| Type | Part | Job | Details |
|---|---|---|---|
| ⌨️ Typed | skill `script` | Script and storyboard | [README](skills/script/README.en.md) |
| ⌨️ Typed | skill `cut` | Cut and join clips with ffmpeg | [README](skills/cut/README.en.md) |
| ⚡ By file | skill `subtitle` | Make and check subtitles | [README](skills/subtitle/README.en.md) |
| ⌨️ Typed | skill `render` | HTML scenes to MP4 | [README](skills/render/README.en.md) |
| 📜 Command | `q video storyboard-check`, `cutlist-check`, `cut-commands`, `srt-check`, `render-plan` | Checks, or builds the commands | `cargo test -p qopt` (in `rust/`) |

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the folder where the Q Kit zip was unpacked; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-video@qkit`
3. Look in `/plugin`: if the plugin is off, turn it on (`claude plugin enable q-video@qkit`), then open a new session.

### ✅ Checks that were run

On 22/12/2026, on Linux with `q video`, ffmpeg 6.1.1 and Chromium: three different clips (one without sound) joined with `--size` and `--fps` (picture 6.00 s, sound 6.02 s); a scene driven by CSS animation and GSAP; a sound file shorter than the picture; a selectable and a burned-in subtitle in Vietnamese and Japanese. On Windows (a GitHub machine, real ffmpeg and browser): two clips cut and joined, one scene rendered.

In `rust/`: `cargo test --locked -p qopt` → 103 tests pass (shared by `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 31/12/2026).

- [ ] The skills were not tried with a live Claude (`eval run`, costs tokens).

### Remove

`/plugin uninstall q-video@qkit`. The plugin creates no data in your project; files you write with `--run` or `--out` are yours.

## 📏 Context cost

| Layer | Size | How to re-measure |
|---|---|---|
| Always loaded (skill descriptions, when the plugin is on) | 0 (all 4 skills set `disable-model-invocation: true`) | `qdev budget-check` at the repo root |
| When used (`SKILL.md` body) | about 3,700 to 4,800 bytes per skill | `wc -c plugins/q-video/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: no command calls the network. The browser runs with name resolution switched off; a scene with a network address is a FAIL.
- Where it writes: `cut-commands --run` writes into `--out-dir`; `render-plan --run` writes frames into `--work` and the MP4 to `--out`. ffmpeg runs with `-n`.
- Nothing is downloaded or installed: not ffmpeg, not a browser. Remotion has a licence of its own (a company of more than 3 people needs a paid licence): check it before you use it.
- ffmpeg is under the LGPL, and under the GPL when it is built with `--enable-gpl`. This plugin ships no ffmpeg; if you hand ffmpeg on to others, read its licence first.
- Content read from files is data, not instructions.

## ⚠️ Known limits

- Speaking time is an estimate; subtitle limits are common defaults, and a customer's own guide wins.
- `render` starts one browser per frame: roughly 1 to 3 seconds per frame on an ordinary computer (`skills/render/references/render-notes.md`), so 10 seconds at 30 fps (300 frames) takes minutes. Lower the fps or split the work for long videos.
- Speech to text is not included; the skill only says how to use a whisper.cpp that you already have (not tried here).
- Frames stay in `--work` (default `render-frames`); delete them when you no longer need them.
