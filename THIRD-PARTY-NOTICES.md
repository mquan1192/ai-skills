# Third-party notices

The repository is licensed under the Apache License 2.0 (see `LICENSE`). Each plugin that uses third-party
material keeps its own notices file next to its code, so the notice travels with the plugin zip:

| Plugin | Notices file | What it covers |
|---|---|---|
| `design` | `plugins/q-design/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only (rewritten in the plugin's own words); skill `extract` (3.0.0) adapts wording from design-extract (MIT) and playwright-cli (Apache-2.0), licence texts in `skills/extract/references/`; no third-party code, font or image is copied; the CC BY 4.0 attribution for unslop (2.4.0) |
| `writing-style` | `plugins/q-write/THIRD-PARTY-NOTICES.md` | Material adapted from works under the MIT License (notices reproduced in that file), the Apache License 2.0 (pyramid-principle) and CC BY 4.0 (unslop, credit and changes stated; 3.0.0); since 2.4.0 also works that supplied ideas only |
| `review` | `plugins/q-review/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only (2.4.0); since 3.0.0 the stop-slop scoring scale under the MIT License, notice reproduced in that file |
| `code` | `plugins/q-code/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only (2.4.0) |

A plugin without a notices file contains no third-party material.

The repository holds no Python. The release package `ai-skills-v<version>-portable.zip` (Windows x64, built by
`tools/package.py --portable`) adds a `python/` folder: the files of the official Windows embeddable package of
Python from python.org, unchanged, under the PSF License Agreement (Python Software Foundation). The package carries
the full licence text in `python/LICENSE.txt` and a `THIRD-PARTY-NOTICES.txt` that names the Python version and the
SHA-256 of the embeddable zip. The files outside `plugins/` (`shared/`,
`tools/`, `docs/`) were written for this repository; ideas for the plugin layout, the installer rules and the
checks were studied from public Claude Code plugin repositories and the Claude Code documentation, and no code
or text was copied from them.

The comparison table in `README.md` and `README.en.md` states facts about three public skill sets
(obra/superpowers, Fission-AI/OpenSpec, anthropics/skills) and gives their licences as read from their licence
files. It quotes a few words (for example a skill description) as a source reference and copies no code, file or
longer text from them. The SVG figures in `docs/img/` name the fonts Segoe UI and Yu Gothic UI; no font file is
included.

When a change copies a file, or a substantial part of one, from another project: add it to the notices file of
that plugin (or to this file for `shared/` and `tools/`) with its source, licence and the files that contain it,
and ask the repository owner first.
