# Third-party notices

The repository is licensed under the Apache License 2.0 (see `LICENSE`). Each plugin that uses third-party
material keeps its own notices file next to its code, so the notice travels with the plugin zip:

| Plugin | Notices file | What it covers |
|---|---|---|
| `q-design` | `plugins/q-design/THIRD-PARTY-NOTICES.md` | Skill `liquid-glass` (3.1.0) **includes code**: 11 source files of Liquid Glass UI (MIT, Bilal Abdullah Gürşen; rim light that follows the pointer turned off), with parts of five more MIT works (Distortion Waves, glimm, Glisse, Glass HQ liquid-glass, Liquid Glass Studio); motion-primitives is named there as a reference work. Licence texts: `LICENSE` and `THIRD-PARTY-LICENSES.txt` in `plugins/q-design/skills/liquid-glass/assets/react/liquid-glass/`; for Distortion Waves at the top of its two files there. Skill `extract` (3.0.0) adapts wording from design-extract (MIT) and playwright-cli (Apache-2.0), texts in `skills/extract/references/`. The other works supplied ideas only, with the CC BY 4.0 attribution for unslop (2.4.0). No font or image is copied |
| `q-write` | `plugins/q-write/THIRD-PARTY-NOTICES.md` | Material adapted from works under the MIT License (notices reproduced in that file), the Apache License 2.0 (pyramid-principle) and CC BY 4.0 (unslop, credit and changes stated; 3.0.0); since 2.4.0 also works that supplied ideas only |
| `q-review` | `plugins/q-review/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only (2.4.0); since 3.0.0 the stop-slop scoring scale under the MIT License, notice reproduced in that file; since 3.0.1 rules adapted from the Google developer documentation style guide (CC BY 4.0, attribution in that file) |
| `q-code` | `plugins/q-code/THIRD-PARTY-NOTICES.md` | Since 4.0.0 text and lint settings copied or adapted from BeautifulRust (MIT, notice reproduced in that file), one of its digests under the MPL-2.0; other works supplied ideas only |
| `q-lab` | `plugins/q-lab/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only |
| `q-research` | `plugins/q-research/THIRD-PARTY-NOTICES.md` | One work that supplied ideas only |
| `q-core` | `plugins/q-core/THIRD-PARTY-NOTICES.md` | The source contains no third-party material; what the program `q` is built from |
| `q-motion` | no notices file; `plugins/q-motion/skills/gsap/references/gsap-skills/LICENSE` | Skill `gsap` **includes text**: 8 GSAP notes and `llms.txt` of greensock/gsap-skills (MIT, Copyright (c) 2026 GreenSock); only the frontmatter was removed |
| `q-lang` | no notices file; `plugins/q-lang/skills/typescript/references/typescript-project.md`, section 7 | One work that supplied ideas only: typescript-skills (MIT, Copyright (c) Microsoft Corporation) |

`q-flow`, `q-kb` and `q-video` have no notices file: they contain no third-party material.

The program `q` is built from `rust/`. It contains the Rust standard library, SQLite and the crates named with their
versions in `rust/Cargo.lock`, and on Linux musl libc; the repository holds no copy of their source. Their licence
texts are in `THIRD-PARTY-LICENSES.txt` on the GitHub Release of the same version.

The files outside `plugins/` (`rust/`, `shared/`, `tools/`, `docs/`) were written for this repository; ideas for the
plugin layout, the installer rules and the checks were studied from public Claude Code plugin repositories and the
Claude Code documentation, and no code or text was copied from them. The sources of the rule packs are listed in
`shared/rules/SOURCES.md`.

The comparison table in `README.md` and `README.en.md` states facts about three public skill sets
(obra/superpowers, Fission-AI/OpenSpec, anthropics/skills) and gives their licences as read from their licence
files. It quotes a few words (for example a skill description) as a source reference and copies no code, file or
longer text from them. The SVG figures in `docs/img/` name the fonts Segoe UI and Yu Gothic UI; no font file is
included.

When a change copies a file, or a substantial part of one, from another project: add it to the notices file of
that plugin (or to this file for `shared/` and `tools/`) with its source, licence and the files that contain it,
and ask the repository owner first.
