# Third-party notices — review plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). Since 3.0.0 one part follows a third-party work closely: the five scoring dimensions and the 35 / 50 threshold in `skills/doc/references/report-format.md` come from stop-slop (MIT); its copyright and permission notice are reproduced below. Since 3.0.1 the rules of `skills/doc/references/tech-docs.md` are adapted from the Google developer documentation style guide (CC BY 4.0); see "Attribution" below. Since 4.0.0 the brief of axis L and merge rule M11 in `skills/code/references/axis-l.md` are adapted from the skill `rust-review` of BeautifulRust (MIT); its copyright and permission notice are reproduced below. The other works below supplied **ideas only**, rewritten in this plugin's own words and code, so no licence text has to be reproduced for them.

| Source | Licence (as reported) | Idea used | Plugin files |
|---|---|---|---|
| supabase-postgres-best-practices (Supabase) | MIT — read from LICENSE of the studied copy, 2026-12-11 | One rule per entry with an impact level and a wrong / right pair; an index ranked by impact | `skills/code/references/axis-briefs.md` |
| agent-skills (Vercel) | README and package.json say MIT; the studied copy has no LICENSE file, so ideas only | A finding without a citation is dropped; a "not investigated" section | `q review design-check-report`, `q review code-check-report`, `skills/design/references/report-format.md` |
| hallmark (Hallmark contributors) | MIT — read from LICENSE of the studied copy, 2026-12-11 | A fresh-context reviewer that sees only screenshots and gives at most five findings | `skills/design/SKILL.md` |
| stop-slop (Hardik Pandya), https://github.com/hardikpandya/stop-slop | MIT, Copyright (c) 2025 Hardik Pandya — read from LICENSE of the studied copy, 2026-12-13 | Five scoring dimensions (directness, rhythm, trust, authenticity, density) and the 35 / 50 threshold, kept close to the source; the questions, the finding rule and the Vietnamese / Japanese phrase tables are this plugin's own (3.0.0) | `skills/doc/references/report-format.md`, `skills/doc/references/writing-signals.md` |
| humanizer v4.0.0 (Siqi Chen), https://github.com/blader/humanizer | MIT, Copyright (c) 2025 Siqi Chen — read from LICENSE of the studied copy, 2026-12-13; full notice also in the writing-style plugin | Groups of AI-writing signs, ideas only (3.0.0) | `skills/doc/references/writing-signals.md` |
| skills collection of Wondel.ai (studied copy `skills-main`, 2026-12-15; book-summary skills) | MIT, Copyright (c) 2025 Wondel.ai sp. z o.o. — read from LICENSE of the studied copy, 2026-12-15; the summarised methods belong to the books' authors, so ideas only, no wording, examples or titles | First pass before the viewpoints (promise in one sentence, read as a stranger, cut list first, rarely read parts); outsider test with a list of undefined terms; vague amounts replaced by numbers (3.0.1) | `skills/doc/references/doc-checklist.md` |
| Google developer documentation style guide (Google), https://developers.google.com/style, as adapted in the `technical-documentation` skill of the same Wondel.ai collection | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) — as stated in the collection's README, 2026-12-15 | Document types with the reader's question and what each must not contain; step-by-step procedure rules; release notes and migration guide order. Rewritten and shortened, not copied (3.0.1) | `skills/doc/references/tech-docs.md` |
| BeautifulRust v1.6.0 (Morgan Linton), https://github.com/morganlinton/BeautifulRust | MIT, Copyright (c) 2026 Morgan Linton; read from LICENSE of the studied copy, 2026-12-22 | **Adapted** from its skill `rust-review`, rewritten for Rust, Go and C++, no sentence copied: from § 1 the scope questions (the changed lines and what they break; library or application; the lowest supported version); from § 3 the reading order (soundness, error handling, public API, idiom, docs and tests); from § 4 the rules for a finding (a fix limited to the lines that change, one row for a repeated fault, stated intent kept as a low-level remark, a list in proportion to the change). The rule codes, the levels, the candidate scan and the beta table are this plugin's own (4.0.0) | `skills/code/references/axis-l.md` (brief of axis L, merge rule M11) |
| claude-skills 0.6.1 | MIT; its LICENSE says "Copyright (c) 2025" and names no owner (the author's name is only in the manifest), so ideas only | Ideas only: a finding names one concrete failure; what the reviewer could not check lowers the level and never raises it. No sentence or example copied (4.0.0) | `skills/code/references/axis-l.md` (brief of axis L, merge rules M8 and M9) |
| Google Engineering Practices, https://github.com/google/eng-practices | CC BY 3.0; read from LICENSE, 2026-12-22 | Ideas only: a verdict that small remarks do not block, size of a change that one reviewer can take, a test must fail when the code is broken, comments speak about the code (4.0.0) | `skills/code/references/axis-briefs.md`, `skills/code/references/report-format.md`, `skills/*/references/review-record.md` |
| superpowers (Jesse Vincent), https://github.com/obra/superpowers | MIT; read from LICENSE, 2026-12-22 | Ideas only: the merge base as the start of a review, a clear verdict (4.0.0) | `skills/code/SKILL.md`, `skills/code/references/report-format.md` |
| claude-skills 0.7.1 (Jeffallan), https://github.com/jeffallan/claude-skills, commit 2a77592 | MIT, "Copyright (c) 2025" without a name; read from LICENSE, 2026-12-24 | Ideas only, no sentence copied (4.1.0): from `the-fool` the strongest version first, kinds of challenge, few objections and then a question; from `spec-miner` observed and inferred statements apart, a gate before writing, EARS sentences; from `code-reviewer` the purpose of a change in one sentence, requirements before quality; from `security-reviewer` fields of a finding, written permission before a test | `skills/challenge/`, `skills/spec-mine/`, `skills/code/`, `skills/security/` |
| CVSS (FIRST.Org, Inc.), https://www.first.org/cvss/ ; CWE (The MITRE Corporation), https://cwe.mitre.org/ | Names, numbers and vector notation used as references; no text copied | How a security finding states its severity and kind (4.1.0). CVSS is owned by FIRST and used by permission | `skills/security/references/code-findings.md` |
| `code-review` plugin of Claude Code (Anthropic) and the Claude Code documentation, https://code.claude.com/docs/en/ | Apache-2.0 (plugin, read from its LICENSE, 2026-12-22); the documentation: ideas only | Ideas only: older faults kept apart, a rule file counts for its own folder, a second agent checks a serious finding (4.0.0) | `skills/code/references/axis-briefs.md` |
| OWASP Application Security Verification Standard 5.0, https://github.com/OWASP/ASVS | CC BY-SA 4.0; read from LICENSE.md, 2026-12-22 | Requirement numbers only, as references. No requirement text is copied or adapted; the questions are this plugin's own (4.0.0) | `skills/code/references/security-pass.md`, `skills/security/` |
| OWASP Cheat Sheet Series, https://github.com/OWASP/CheatSheetSeries | CC BY-SA 4.0; read from LICENSE.md, 2026-12-22 | Ideas only: which kinds of changed code deserve a security look. No text copied (4.0.0) | `skills/code/references/report-format.md` (sensitive surface), `skills/code/references/security-pass.md`, `skills/security/references/threat-model.md` |
| getsentry/skills, `gha-security-review`, https://github.com/getsentry/skills | Apache-2.0; read from LICENSE, 2026-12-22 | Ideas only: a concrete attack path for each finding, a short list of what not to report. No text copied (4.0.0) | `skills/security/SKILL.md` |
| arc42 template, https://github.com/arc42/arc42-template | CC BY-SA 4.0; read from LICENSE.txt, 2026-12-22 | Ideas only: topics of a system-level design (context, deployment, decisions, risks). No text copied (4.0.0) | `skills/design/references/system-level.md` |
| MADR, https://github.com/adr/madr | MIT OR CC0-1.0; read from LICENSE, 2026-12-22 | Ideas only: what a recorded decision holds (options, reason, consequence) (4.0.0) | `skills/design/references/system-level.md` |


## Attribution (CC BY 4.0)

`skills/doc/references/tech-docs.md` is adapted from the Google developer documentation style guide by Google, https://developers.google.com/style, licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), via the `technical-documentation` skill of the Wondel.ai skills collection (MIT). Changes: the rules were selected, rewritten as review checks, shortened and mapped to this plugin's viewpoints. The table of document types is the collection's own summary, not part of the original guide. No endorsement by Google is implied.

---

## stop-slop

https://github.com/hardikpandya/stop-slop

MIT License

Copyright (c) 2025 Hardik Pandya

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

---

## BeautifulRust

https://github.com/morganlinton/BeautifulRust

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
