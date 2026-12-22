# Third-party notices

The repository is licensed under the Apache License 2.0 (see `LICENSE`). Each plugin that uses third-party
material keeps its own notices file next to its code, so the notice travels with the plugin zip:

| Plugin | Notices file | What it covers |
|---|---|---|
| `q-design` | `plugins/q-design/THIRD-PARTY-NOTICES.md` | Skill `liquid-glass` (3.1.0) **includes code**: 11 unchanged source files of Liquid Glass UI (MIT, Bilal Abdullah Gürşen), with parts of five more MIT works (Distortion Waves, glimm, Glisse, Glass HQ liquid-glass, Liquid Glass Studio); motion-primitives is named there as a reference work. Licence texts: `LICENSE` and `THIRD-PARTY-LICENSES.txt` in `plugins/q-design/skills/liquid-glass/assets/react/liquid-glass/`; for Distortion Waves at the top of its two files there. Skill `extract` (3.0.0) adapts wording from design-extract (MIT) and playwright-cli (Apache-2.0), texts in `skills/extract/references/`. The other works supplied ideas only, with the CC BY 4.0 attribution for unslop (2.4.0). No font or image is copied |
| `q-write` | `plugins/q-write/THIRD-PARTY-NOTICES.md` | Material adapted from works under the MIT License (notices reproduced in that file), the Apache License 2.0 (pyramid-principle) and CC BY 4.0 (unslop, credit and changes stated; 3.0.0); since 2.4.0 also works that supplied ideas only |
| `q-review` | `plugins/q-review/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only (2.4.0); since 3.0.0 the stop-slop scoring scale under the MIT License, notice reproduced in that file; since 3.0.1 rules adapted from the Google developer documentation style guide (CC BY 4.0, attribution in that file) |
| `q-code` | `plugins/q-code/THIRD-PARTY-NOTICES.md` | Since 4.0.0 text and lint settings copied or adapted from BeautifulRust (MIT, notice reproduced in that file), one of its digests under the MPL-2.0; other works supplied ideas only |
| `q-lab` | `plugins/q-lab/THIRD-PARTY-NOTICES.md` | Works that supplied ideas only |
| `q-research` | `plugins/q-research/THIRD-PARTY-NOTICES.md` | One work that supplied ideas only |
| `q-core` | `plugins/q-core/THIRD-PARTY-NOTICES.md` | The source contains no third-party material; the built router `go/bin/q.exe` contains the Go runtime and standard library (BSD licence, text in that file and under "Go" below) |
| `q-motion` | no notices file; `plugins/q-motion/skills/gsap/references/gsap-skills/LICENSE` | Skill `gsap` **includes text**: 8 GSAP notes and `llms.txt` of greensock/gsap-skills (MIT, Copyright (c) 2026 GreenSock); only the frontmatter was removed |

`q-flow`, `q-kb` and `q-video` have no notices file: they contain no third-party material.

The repository holds no Python interpreter. The release package `qkit-v<version>-portable.zip` (Windows x64, built by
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

## Go

A release package can hold the router `plugins/q-core/go/bin/q.exe` (experimental; it is never committed to the
repository). It is built from the Go source in `plugins/q-core/go/` with Go 1.27.5 and uses only the Go standard
library, so the program contains the Go runtime and parts of that library under this licence (read from `LICENSE`
of the Go 1.27.5 distribution):

```text
Copyright 2009 The Go Authors.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * Neither the name of Google LLC nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
