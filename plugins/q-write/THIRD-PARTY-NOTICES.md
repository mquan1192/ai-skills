# Third-party notices: q-write

The plugin itself is licensed under the Apache License 2.0 (`LICENSE` at the repository root). The files below contain material adapted from third-party works under the MIT License, the Apache License 2.0 (pyramid-principle) and the Creative Commons Attribution 4.0 licence (unslop). The MIT License requires the copyright notice and the permission notice to be kept in all copies or substantial portions; both are reproduced in full below. The Apache-2.0 and CC BY 4.0 notices are in the sections "pyramid-principle" and "unslop" (3.0.0).

A `q …` command named below is implemented in `rust/crates/qwrite`.

| Plugin file | Material used | Source work |
|---|---|---|
| `skills/edit/references/ng-vocab-ja.md` | Japanese word groups to drop or replace, Japanese self-check (selected and adapted) | `japanese-tech-writing` (which adapts the word list of `stop-ai-slop-jp`) |
| `skills/edit/references/style-guide-principles.md` (§ 0), `style-guide-ja-en.md` (§ 2) | Writing principles (rigour, named actor, one term per concept, paragraph structure, no dramatisation, no repetition) — restated in our own words. The paragraph on Japanese spacing was rewritten in 4.0.0 from other guides, see "Ideas only" | `japanese-tech-writing` |
| `skills/edit/references/ai-tells-a-b.md`, `ai-tells-c-f.md`, `ai-tells-exceptions.md`; `voice-profile.md` § 2 ("short sample" part) | Groups and strength order of AI-writing patterns, the "when not to act" and "keep the writer's voice" rules — restated in Vietnamese with new VI / JA examples | `humanizer` (v4.0.0) |
| `skills/edit/references/plain-language-general.md`, `plain-language-languages.md`, `plain-language-templates.md`, `ng-vocab-en.md` § "Plain swaps" | Plain-English rules (procedural vs descriptive, sentence limits, can / will / must, condition before command), use-case patterns, word swaps — selected and adapted | `SimpleEnglish` (v2.1.2) |
| `skills/present/references/storyline.md`, `headlines.md` § 1, `audit.md` (3.0.0) | Storyline method (SCQA and its four faults, headline track, grouping checks, four orders), six headline rules, audit checklist and three verdict levels — restated in our own words and shortened; Vietnamese / Japanese tables and the deck templates are new | `pyramid-principle` (Apache-2.0) |
| `skills/present/SKILL.md` Rule 6 and rule S14 of `q write storyline-check`; `skills/report/SKILL.md` Rule 5 and rule R10 of `q write report-lint`; `skills/translate/references/ui-text.md` § 1, § 3; `skills/mail/references/frame.md` § 3, `skills/mail/SKILL.md` Rule 5, rules M07, M08 of `q write mail-lint` (3.0.0) | "An unverifiable claim is asked about or dropped and listed", "a changed number names its baseline", no exclamation marks or promotional words, interface-copy and CJK notes — restated for slides, reports, mails and translation, with new examples and Vietnamese / Japanese forms; machine checks added | `unslop` (CC BY 4.0) |
| `skills/edit/references/vietnamese-register-address.md`, `vietnamese-register-terms.md` | Register matrix, B2B address, code-switching rule, calque list, NFC and tone-mark rules, localisation notes — selected and adapted | `vietnamese-language-skill` |

General idea only, no text: `skills/edit/references/voice-profile.md` shares the idea of building a reusable voice profile from several of the author's texts with `writing-dna-skill` (https://github.com/larashero3-dotcom/writing-dna-skill); its five parts, questions and template were written for this plugin. The "when not to act" and voice rules in the `ai-tells-*.md` files are adapted from `humanizer` (MIT), not from `writing-dna-skill` or its `lieflat-less-ai-tone` skill. That work is under the PolyForm Noncommercial License 1.0.0, which is not compatible with this plugin's license, so no sentence, template or file of it is included.

The MIT notices of `humanizer`, `SimpleEnglish` and `vietnamese-language-skill` are reproduced below and also in `skills/edit/NOTICES.md`, which is installed with the skill.

The rules of `japanese-tech-writing` are based on k16shikano, 「日本語技術文書の文章規範」 (gist). Only ideas are used from that work; no sentence of it is copied into this plugin.


---

## japanese-tech-writing

https://github.com/hikimay/japanese-tech-writing (version 1.1.0)

MIT License

Copyright (c) 2026 Yasunari Hikima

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

## stop-ai-slop-jp

https://github.com/iKora128/stop-ai-slop-jp

Copyright (c) 2026 Daichi Nagashima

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

## humanizer

https://github.com/blader/humanizer

MIT License

Copyright (c) 2025 Siqi Chen

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

---

## SimpleEnglish

https://github.com/AminBlg/SimpleEnglish

MIT License

Copyright (c) 2026 AminBlg

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

---

## vietnamese-language-skill

https://github.com/trussary/vietnamese-language-skill

MIT License

Copyright (c) 2026 vietnamese-language-skill contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

---

## pyramid-principle

https://github.com/tyroneross/pyramid-principle (Tyrone Ross, Jr.; copy downloaded 2026-12-13)

Licensed under the Apache License, Version 2.0. The studied copy has no NOTICE file and no copyright line. The full licence text is the same as the `LICENSE` file at the repository root, which is also placed in each plugin zip.

Changes made (Apache-2.0 section 4 b): the material listed in the table above was restated in this plugin's own words and shortened; examples with figures were removed; Vietnamese and Japanese tables and a training deck template were added. Not used: `docs/source-anchors.md` (quotes from a book under its own copyright), `workspace/`, `commands/`.

---

## unslop

https://github.com/heydamir/unslop by Damir Sokolovsky (@heydamir)

Licensed under the Creative Commons Attribution 4.0 International licence (CC BY 4.0), https://creativecommons.org/licenses/by/4.0/. It is not under the MIT License.

Based on ideas and text from unslop (`skills/unslop/SKILL.md` § 4 "Copy", `references/signs.md` "Copy", `references/cjk.md` "Copy" and "Fonts"). Changes: the rules for interface text were restated for slides, reports, mails and translation; new examples and Vietnamese / Japanese forms were added; machine checks were added; no passage is copied word for word. Each skill that uses it also carries the credit in its own `NOTICES.md` (`present`, `report`, `translate`, `mail`). This use does not imply endorsement by the author. The scripts of unslop are not used.

## Ideas only (2.4.0, extended in 3.0.0 and 4.0.0)

The works below supplied ideas only, rewritten in this plugin's own words and code; no text or code is copied, so no licence text is reproduced.

| Plugin file | Idea used | Source work and licence |
|---|---|---|
| `q write fact-check` (`--mode summary`), `skills/digest/SKILL.md` | A mechanical check that numbers, file names and quoted text of generated text occur in the source | agent-skills (Vercel): README and package.json say MIT; the studied copy has no LICENSE file |
| `skills/translate/references/ui-text.md` § 2, `skills/translate/SKILL.md` Workflow step 4 (3.0.0) | Full-width punctuation in prose and half-width in code, bilingual headings, three passes for a long translation | kyoten-skills (shino369), `skills/translation/translation-expertise/SKILL.md`; MIT, Copyright (c) 2026 shino369 (full MIT text also in `skills/translate/NOTICES.md`); its hooks are not used |
| `skills/present/SKILL.md` Workflow step 2 (3.0.0) | The main point must be a claim someone could disagree with | minto-skill (damianof): the studied copy has no LICENSE file (its README says MIT), so ideas only |
| `q write pptx-check` (`--text`) | Body text size bands for a slide frame (18 / 22 / 28 px on a 1280 px canvas, restated in points) | ppt-master (Hugo He), MIT — read from LICENSE of the studied copy, 2026-12-11 |
| `skills/report/references/frames-project.md` § 1 (4.0.0) | Parts of an incident report: impact, timeline, causes, actions | `dastergon/postmortem-templates`, CC0 1.0 |
| `skills/translate/references/translation-review.md` (4.0.0) | Error categories of a translation review (MQM); the level Critical and the definitions of the levels are this plugin's own | `google/wmt-mqm-human-evaluation`, Apache-2.0 |
| `skills/edit/references/style-guide-ja-en.md` § 2, `skills/translate/references/ui-text.md` § 2, `skills/glossary/references/terms.md` § 3 (4.0.0) | Spacing between Japanese and Latin text, character width, the long vowel mark in katakana words | JTF日本語標準スタイルガイド（翻訳用）第4.0版, CC BY 4.0; the Microsoft Japanese style guide is named as the opposite choice on spacing |
| `skills/mail/references/frame.md` § 3 (4.0.0) | Name the time zone of a meeting time or deadline | Microsoft Writing Style Guide, CC BY 4.0 |

Published by state bodies, rules only: 敬語の指針 (文化審議会答申, 2007), 公用文作成の考え方 (文化審議会建議, 2022) and Decree 30/2020/NĐ-CP. The files that use them name them.

The books, essays and guides behind `skills/edit/references/craft-vi.md`, `craft-en.md` and `craft-ja.md` (4.0.0) are listed at the end of each of these files.

