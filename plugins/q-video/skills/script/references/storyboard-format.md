# Storyboard format (script skill)

A storyboard is a Markdown file. `q video storyboard-check` reads it; a person reads it too.

## 1. Layout

```text
# Title of the video
Target: 0:15
Language: en

## Scene 1
Duration: 8s
Visual: close-up of the dashboard, cursor moves to Export
Narration: Exporting a report takes one click.
On-screen: Export in 1 click

## Scene 2
Duration: 0:07
Visual: slow pan over the finished file
Narration: no narration
On-screen: Done
```

- A scene starts with a heading `## Scene <n>` (`## Cảnh <n>`, `## シーン<n>` also work, with or without a title after the number: `## シーン1導入`). Numbers run 1, 2, 3 without gaps.
- Header lines before the first scene: `Target:` (target length) and `Language:` (`en`, `vi`, `ja`).
- Scene lines: `Duration:`, `Visual:`, `Narration:`, `On-screen:`. Narration may continue on the next lines until the next key or blank line.
- Vietnamese and Japanese keys are accepted: `Thời lượng`, `Lời dẫn`, `Chữ trên màn hình`, `Hình ảnh`, `尺`, `ナレーション`, `テロップ`, `映像`.
- Duration and Target are `8`, `8s`, `8.5 s`, `0:08`, `0:08.5` or `1:05`. Write seconds, not `1 minute` or `1 phút`: a target that cannot be read is a FAIL.
- A scene without voice writes `Narration: no narration` (`không lời`, `なし`).

## 2. Checker codes

| Code | Level | Meaning |
|---|---|---|
| S01 | FAIL | scene numbers skip or repeat |
| S02 | FAIL | scene has no readable duration, or it is 0; or `Target:` is not readable, so the total was not checked (`--target SECONDS` overrides it) |
| S03 | FAIL | scene has no Narration line (write `no narration` if silent) |
| S04 | FAIL | no scene found |
| S05 | FAIL / CHECK | total differs from Target: more than 10 % FAIL, more than 5 % CHECK |
| S06 | CHECK | narration needs more time than the scene lasts (estimate, with 10 % slack) |

## 3. Speaking speed (estimates)

| Language | Unit | Per minute |
|---|---|---|
| English | words | 150 |
| Vietnamese | syllables (words split by spaces) | 160 |
| Japanese | characters without spaces | 300 |

These are common planning figures, not measurements. A slow, careful voice is about 20 % slower; a brisk one about 20 % faster. Read the scene aloud once before you trust the figure.

## 4. Short clips

Up to 30 seconds: one message, 3–5 scenes, hook in the first 3 seconds, the ask in the last scene, on-screen text readable without sound.

## 5. Scene block checklist

- Does the picture show what the narration says at that moment?
- Is the number in the narration the same as on screen?
- Is every asset (footage, screen, music, logo) available and allowed?
