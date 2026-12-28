# Third-party notices — code plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). Since 4.0.0 it holds text of one third-party work, BeautifulRust (MIT): seven files are copied as published, each with one added line, and the Rust rule files follow it closely. Its copyright and permission notice are reproduced below. Five of the seven files are digests of guides by other owners; the section "Upstream works of the digests" names each work and its licence. One of them, `rust-design-patterns.md`, is passed on under the MPL-2.0. The other works supplied **ideas only**, rewritten in this plugin's own words and code, so no licence text has to be reproduced for them.

| Source | Licence (as reported) | What is used | Plugin files |
|---|---|---|---|
| BeautifulRust v1.6.0 (Morgan Linton), https://github.com/morganlinton/BeautifulRust | MIT, Copyright (c) 2026 Morgan Linton; read from LICENSE of the studied copy, 2026-12-22 | **Copied as published:** five digests of public Rust guides (each with one added line below the title that names the source work and its licence) and two lint files (each with one added header line that names the source and licence). Its sixth digest, of *Effective Rust*, is not included | `skills/rust/references/guides/rust-api-guidelines.md`, `rust-design-patterns.md`, `microsoft-rust-guidelines.md`, `google-rust-style-guide.md`, `bevy.md`; `skills/rust/assets/lints.toml`, `clippy.toml` |
| BeautifulRust v1.6.0, as above | as above | **Adapted:** the rules of its skill `rust-best-practices` (65 of the 107 Rust rules name it as a source) and its lint names, rewritten as one sentence per rule with this plugin's codes, levels and checks; the three mapping tables and the porting notes of its skill `rust-port` | `shared/rules/rust.rules.tsv`; `skills/rust/SKILL.md`, `skills/rust/references/rust-*.md`; `skills/port/references/port-to-rust.md` |
| rust-skills 1.7.0 (Leonardo Maldonado) | MIT, Copyright (c) 2025 Leonardo Maldonado; as recorded in the study of 2026-12-18 | Ideas only: which Rust rules are worth a code (34 of the 107 Rust rules name it as a source); no sentence or example copied | `shared/rules/rust.rules.tsv`, `skills/rust/references/rust-*.md` |
| rust-skills 2.0.9 (ZhangHanDong), https://github.com/actionbook/rust-skills; another project than the rust-skills 1.7.0 above | MIT as stated in its `metadata.json`, plugin manifest and README; the studied zip of branch main (SHA-256 037345f2cf93ac215db7a26c72c071c0e61f93263e9cbc058c26807b5498bf98, read 2026-12-28) holds no LICENSE file and no copyright line. Its `unsafe` rules follow a Rust coding guideline named in its `coding-guidelines` skill, whose licence is not in the zip. So ideas only | Ideas only: which `unsafe`, FFI and lock rules are worth a code (14 of the 107 Rust rules name it as a source, short name `ARS`), and seven short notes (channel end, retries, error replies, money, order of settings, two error codes). No sentence or example copied: its examples do not build in edition 2024, and every example here was written and run anew. Its hooks, agents, commands and MCP settings are not used | `shared/rules/rust.rules.tsv`; `skills/rust/references/rust-unsafe.md`, `rust-unsafe-ptr.md`, `rust-ffi.md`, `rust-async.md`, `rust-errors.md`, `rust-cli.md`, `rust-ownership.md` |
| claude-skills 0.6.1 | MIT; its LICENSE says "Copyright (c) 2025" and names no owner (the author's name is only in the manifest), so ideas only | Ideas only: topics for the Go and C++ rules (8 of the 35 Go rules and 10 of the 39 C++ rules name it as a source); no sentence or example copied. Its lock-free stack example is wrong and was not used | `shared/rules/go.rules.tsv`, `cpp.rules.tsv`; `skills/go/references/`, `skills/cpp/references/` |
| cc-skills-golang (samber), https://github.com/samber/cc-skills-golang | MIT, as recorded in the study of 2026-12-22 | Ideas only: one of the Go rules names it as a source; no sentence or example copied | `shared/rules/go.rules.tsv` |
| Rattle and AnTT (Anthropic), https://github.com/anthropics/rattle, commit 3237c149 | Apache-2.0, Copyright 2026 Anthropic PBC; read from LICENSE and NOTICE, 2026-12-22 | Facts and command lines from its documents, in this plugin's own words; no text or example copied. The skill sends the reader to the project's own two skills | `skills/rattle/SKILL.md`, `skills/rattle/references/antt-only.md` |
| agent-skills (Vercel) | README and package.json say MIT; the studied copy has no LICENSE file, so ideas only | A debug report names a cited cause and what was not investigated | `q code check-report`, `skills/debug/SKILL.md` |
| superpowers (Jesse Vincent), https://github.com/obra/superpowers | MIT; LICENSE opened 2026-12-22 | Ideas only: a result has to come from a run after the last edit, a new test counts once it was seen failing, look at each boundary of a chain, stop after three fixes that did not hold; no sentence copied | `skills/change/SKILL.md`, `skills/debug/SKILL.md`, `skills/debug/references/narrowing.md` |
| claude-skills 0.7.1 (Jeffallan), https://github.com/jeffallan/claude-skills, commit 2a77592 | MIT, "Copyright (c) 2025" without a name; read from LICENSE, 2026-12-24 | Ideas only, no sentence copied (4.1.0): from `legacy-modernizer` tests that pass on the unchanged source, a named person and conditions for the way back, growing shares of traffic; from `cli-developer` terminal detection, messages on stderr, a path without questions, options as a contract; from `test-master` (which adapts obra/superpowers, MIT) mistakes in tests | `skills/port/references/live-switch.md`, `skills/script/SKILL.md`, `skills/change/references/test-mistakes.md` |
| claude-skills (Jeffallan), skill `debugging-wizard` | MIT; as recorded in the study of 2026-12-22 | Ideas only: ways to narrow a failure; no sentence copied | `skills/debug/references/narrowing.md` |
| Git documentation, `git-bisect` | GPL-2.0 | Facts only: the meaning of the exit codes of `git bisect run`; no sentence copied | `skills/debug/references/narrowing.md` |
| PowerShell documentation (Microsoft), https://github.com/MicrosoftDocs/PowerShell-Docs: `about_Character_Encoding`, `about_PowerShell_exe`, `about_Preference_Variables`, `about_Wildcards` | Text CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ | Adapted: facts on encodings, exit codes and preferences, rewritten and shortened. No endorsement by Microsoft is implied | `skills/script/references/powershell.md` |
| awesome-copilot (GitHub), `shell.instructions.md`, `powershell.instructions.md` | MIT, Copyright GitHub, Inc.; LICENSE opened 2026-12-22 | Ideas only: which topics a shell page needs; no sentence copied | `skills/script/references/bash.md`, `powershell.md` |
| Go documentation (go.dev): Diagnostics, Go 1.27 release notes; Python documentation, `profiling.sampling`; Node.js documentation, command-line options | Go text CC BY 4.0; Node.js MIT; Python PSF License (by general knowledge, licence file not opened) | Facts only: names of profiles and options; no sentence copied | `skills/perf/references/profilers.md` |
| Rattle and AnTT (Anthropic), https://github.com/anthropics/rattle, commit 3237c149 | Apache-2.0, Copyright 2026 Anthropic PBC; read from LICENSE and NOTICE, 2026-12-22 | Facts and command lines from its documents, in this plugin's own words; no text or example copied. The skill sends the reader to the project's own two skills | `skills/rattle/SKILL.md`, `skills/rattle/references/antt-only.md` |
| Go documentation (go.dev): blog posts on module compatibility and on testing with `synctest`, the fuzzing guide | CC BY 4.0; as recorded in the study of 2026-12-22 | Facts and ideas only: names, versions, steps; no sentence copied | `skills/go/references/go-project.md`, `go-core.md`, `go-concurrency.md` |
| Go Style Guide (Google), https://google.github.io/styleguide/go/ | CC BY 3.0; as recorded in the study of 2026-12-22 | Ideas only: what a useful test failure message holds; no sentence copied | `skills/go/references/go-project.md` |
| Clang and clang-tidy documentation (LLVM); CMake manuals (Kitware) | Apache-2.0 with LLVM exception; CMake BSD-3-Clause (by general knowledge, licence files not opened) | Facts only: option, check and variable names; no sentence copied | `skills/cpp/references/cpp-build.md`, `cpp-core.md` |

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
