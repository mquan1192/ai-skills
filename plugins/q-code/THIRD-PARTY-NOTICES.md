# Third-party notices — code plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). Since 4.0.0 it holds text of one third-party work, BeautifulRust (MIT): seven files are copied as published, each with one added line, and the Rust rule files follow it closely. Its copyright and permission notice are reproduced below. Five of the seven files are digests of guides by other owners; the section "Upstream works of the digests" names each work and its licence. One of them, `rust-design-patterns.md`, is passed on under the MPL-2.0. The other works supplied **ideas only**, rewritten in this plugin's own words and code, so no licence text has to be reproduced for them.

| Source | Licence (as reported) | What is used | Plugin files |
|---|---|---|---|
| BeautifulRust v1.6.0 (Morgan Linton), https://github.com/morganlinton/BeautifulRust | MIT, Copyright (c) 2026 Morgan Linton; read from LICENSE of the studied copy, 2026-12-22 | **Copied as published:** five digests of public Rust guides (each with one added line below the title that names the source work and its licence) and two lint files (each with one added header line that names the source and licence). Its sixth digest, of *Effective Rust*, is not included | `skills/rust/references/guides/rust-api-guidelines.md`, `rust-design-patterns.md`, `microsoft-rust-guidelines.md`, `google-rust-style-guide.md`, `bevy.md`; `skills/rust/assets/lints.toml`, `clippy.toml` |
| BeautifulRust v1.6.0, as above | as above | **Adapted:** the rules of its skill `rust-best-practices` (65 of the 93 Rust rules name it as a source) and its lint names, rewritten as one sentence per rule with this plugin's codes, levels and checks; the three mapping tables and the porting notes of its skill `rust-port` | `shared/rules/rust.rules.tsv`; `skills/rust/SKILL.md`, `skills/rust/references/rust-*.md`; `skills/port/references/port-to-rust.md` |
| rust-skills 1.7.0 (Leonardo Maldonado) | MIT, Copyright (c) 2025 Leonardo Maldonado; as recorded in the study of 2026-12-18 | Ideas only: which Rust rules are worth a code (34 of the 93 Rust rules name it as a source); no sentence or example copied | `shared/rules/rust.rules.tsv`, `skills/rust/references/rust-*.md` |
| claude-skills 0.6.1 | MIT; its LICENSE says "Copyright (c) 2025" and names no owner (the author's name is only in the manifest), so ideas only | Ideas only: topics for the Go and C++ rules (8 of the 35 Go rules and 10 of the 39 C++ rules name it as a source); no sentence or example copied. Its lock-free stack example is wrong and was not used | `shared/rules/go.rules.tsv`, `cpp.rules.tsv`; `skills/go/references/`, `skills/cpp/references/` |
| cc-skills-golang (samber), https://github.com/samber/cc-skills-golang | MIT, as recorded in the study of 2026-12-22 | Ideas only: one of the Go rules names it as a source; no sentence or example copied | `shared/rules/go.rules.tsv` |
| The Go blog and documentation, https://go.dev | Text CC BY 4.0, code BSD-3-Clause | Ideas only: module compatibility, `synctest`, fuzzing, error wrapping; rewritten in this plugin's own words | `shared/rules/go.rules.tsv` |
| Google Go Style Guide, https://google.github.io/styleguide/go/ | CC BY 3.0 | Ideas only: interfaces at the consumer, messages of a failed test; rewritten in this plugin's own words | `shared/rules/go.rules.tsv` |
| Rattle and AnTT (Anthropic), https://github.com/anthropics/rattle, commit 3237c149 | Apache-2.0, Copyright 2026 Anthropic PBC; read from LICENSE and NOTICE, 2026-12-22 | Facts and command lines from its documents, in this plugin's own words; no text or example copied. The skill sends the reader to the project's own two skills | `skills/rattle/SKILL.md`, `skills/rattle/references/antt-only.md` |
| agent-skills (Vercel) | README and package.json say MIT; the studied copy has no LICENSE file, so ideas only | A debug report names a cited cause and what was not investigated | `skills/debug/scripts/check_report.py`, `skills/debug/SKILL.md` |

## Upstream works of the digests

The five digests in `skills/rust/references/guides/` condense works of other owners. The licences and copyright lines below were read from the licence files of the source projects on 2026-12-22.

| Digest file | Work and owner | Source | Licence of the work | Copyright line |
|---|---|---|---|---|
| `rust-api-guidelines.md` | Rust API Guidelines (rust-lang) | https://github.com/rust-lang/api-guidelines | MIT or Apache-2.0, at the user's choice | Copyright (c) 2017 The Rust Project Developers |
| `rust-design-patterns.md` | Rust Design Patterns (rust-unofficial) | https://github.com/rust-unofficial/patterns | MPL-2.0, https://mozilla.org/MPL/2.0/ | none in the licence file |
| `microsoft-rust-guidelines.md` | Pragmatic Rust Guidelines (Microsoft), version 2026.6 | https://github.com/microsoft/rust-guidelines | MIT | Copyright (c) Microsoft Corporation. |
| `google-rust-style-guide.md` | Google Rust Style Guide (Google) | https://google.github.io/styleguide/rustguide.html, https://github.com/google/styleguide | Text CC-BY 3.0, https://creativecommons.org/licenses/by/3.0/ ; code samples Apache 2.0 | none in the licence file |
| `bevy.md` | Bevy API documentation and migration guides (Bevy) | https://github.com/bevyengine/bevy, https://github.com/bevyengine/bevy-website | MIT or Apache-2.0; the website MIT | Copyright (c) 2020 Bevy Engine (website) |

`rust-design-patterns.md` holds material from a work under the Mozilla Public License 2.0. This one file is passed on under the MPL-2.0, not under MIT or the Apache License 2.0 of the plugin; a changed copy of it stays under the MPL-2.0.

`google-rust-style-guide.md` is a summary of a work under CC-BY 3.0: the rules were selected, shortened and reworded. No endorsement by Google is implied.

Not included: the digest of *Effective Rust* by David Drysdale, https://www.lurklurk.org/effective-rust/ . The online edition of the book is reported as CC BY-NC-ND 4.0, which does not allow derived works, so the plugin names the book and holds no digest of it.

## BeautifulRust: MIT License

MIT License

Copyright (c) 2026 Morgan Linton

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
