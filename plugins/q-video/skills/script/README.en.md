[Tiếng Việt](README.md) · English

# script: video script and storyboard

Plugin `q-video` · since version 3.1.0 · called by the model or typed by the user · the plugin is off by default

## 1. What the skill does, when to use it

`script` turns a topic, notes or a document into a storyboard: each scene has a duration, narration, on-screen text and a picture. Cutting existing clips is `cut`, subtitles are `subtitle`, turning HTML scenes into a video is `render`.

**Use it** for an intro, how-to or teaser video script, or to check a storyboard that exists. Examples (from `evals/script.triggers.json`):

- "Write a 30-second teaser script with scenes, narration and on-screen text."
- "Viết kịch bản video hướng dẫn dài 60 giây từ ghi chú này, chia cảnh, có lời dẫn và chữ trên màn hình."

| Install | Call |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:script [topic or file] [--lang vi\|en\|ja] [--length 60s]` |

## 2. How it works

1. Ask what is missing: viewer, purpose, length, language, available material.
2. Write the one-sentence message, then split into scenes: a hook, one idea per scene, the ask at the end.
3. Write a Markdown file as in `references/storyboard-format.md`, run `storyboard_check.py`, hand over.

## 3. Machine check

`scripts/storyboard_check.py` (Python standard library, no network, writes nothing) checks 6 codes S01–S06: scene numbers, duration, narration, total against target and estimated speaking time (EN 150 words, VI 160 syllables, JA 300 characters per minute; estimates only). Exit code 1 when there is a FAIL.

## 4. Tests

- `python -I -B tests/test_script.py`: the checker and the structure of the whole plugin.
- `python -I -B tests/red_proof_storyboard_check.py`: mutants of the script; each must make the tests FAIL.
