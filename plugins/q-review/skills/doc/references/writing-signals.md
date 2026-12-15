# Writing signals

Used in step 4 of `SKILL.md` (language and style). These are signs that a text was produced on autopilot. A signal is a reason to look, never proof: report it only when it costs the reader something (time, trust, a lost meaning), and quote the passage. `scripts/doc_scan.py` marks some of the plain ones as hints.

## Signals that cost the reader time

| Signal | Example | What to propose |
|---|---|---|
| Opener that announces instead of saying | "It is worth noting that…", "Here is the thing:", "Let me explain…" | State the point |
| Section that announces itself | "In this section we will look at…", "As we will see below" | Delete; the heading does this |
| Stack of hedges or boosters | "may possibly perhaps", "really", "truly", "fundamentally" | Keep one hedge where the evidence is weak; drop the boosters |
| Empty importance claim | "This is a game-changer", "a key pillar", "plays a vital role" | Say what changes, for whom, by how much |
| Vague declarative | "The implications are significant." | Name the implication |
| Summary that repeats the body line by line | A closing section that restates every heading | One sentence with the decision or next step |
| Padding by definition | Defining a term every reader of this audience knows | Cut, or move to a glossary |

## Signals of one template used for everything

| Signal | Example | What to propose |
|---|---|---|
| Same sentence shape again and again | "Not only X, but also Y" in every paragraph; "not X, but Y" reversals | Say Y directly; vary the shape |
| Lists of exactly three | Every list has three items, some padded | Use the real count |
| Even rhythm | Several sentences of the same length in a row; every paragraph ends on a one-line punch | Mix lengths; end where the point ends |
| Abstract subject doing a human verb | "The data tells us", "the decision emerges" | Name the person or team who decides |
| Emphasis marks in bulk | Bold on every other phrase; many dashes; many exclamation marks | Keep emphasis for the one thing the reader must not miss |
| Headings with a colon or a slogan in every line | "Speed: the new baseline" | Use plain, specific headings |

## Signals in Vietnamese and Japanese texts

| Language | Signal | Example |
|---|---|---|
| Vietnamese | Calque from English structure; filler openers; stacked "việc … của …" nouns | "Điều đáng chú ý là…", "Thực hiện việc triển khai của hệ thống" → "Triển khai hệ thống" |
| Vietnamese | Mixed forms of address or register in one document | "chúng tôi" and "chúng ta" for the same group |
| Japanese | Mixed 敬体 and 常体; stacked の; empty openers | 「〜と言えるでしょう」の連続、「〜することができる」の多用 |
| Japanese | Translation-like subject in every sentence; katakana for words the reader would write in kanji | 「私たちは〜」「あなたは〜」を毎文で使う |

## What is not a finding

- A phrase the project's rules or a template require (fixed legal or customer wording).
- A pattern used once, in a place where it reads naturally.
- Correct, plain text that merely resembles a list above.
- A quotation, a product name or a term of art.

Ideas in this file follow published checklists of AI-writing signs (stop-slop and humanizer, both MIT licensed); the wording, the groups and the Vietnamese and Japanese rows are this plugin's own.
