[Tiếng Việt](README.md) · English

# digest: summarize documents, compare two versions, write meeting minutes

Plugin `writing-style` · added in version 2.1.0 · skill invoked by the model or typed by the user · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`digest` turns source material into something a reader can act on: a summary of one or more documents (`summary`), a
table of changes between two versions (`compare`), or meeting minutes from notes or a transcript (`minutes`). Every
statement comes from the sources. Information the sources lack is written "not stated"; what can only be inferred is
marked as an inference; where sources disagree, the conflict is shown and no side is picked silently.

**Use it** for a summary, a handover note, a list of changes between two versions, or meeting minutes. Examples (from
`evals/digest.triggers.json`):

- "Summarize the three spec files in docs/ into one overview with the decisions and open questions."
- "Compare release-plan-v3.md with release-plan-v4.md and list what was added, removed or changed."
- "Write meeting minutes from this call transcript: decisions, action items, owners and deadlines."

**Do not use it** to shorten or polish one pasted paragraph: that is the `summarize` or `polish` mode of the
`writing-style` skill. Not for UI design or general questions either.

| Install | Command |
|---|---|
| Plugin (`/plugin install writing-style@ai-skills`) | `/writing-style:digest summary \| compare \| minutes [file…]` |
| Folder install | Not available in 2.1.0 (the plugin has no `setup/install.py`). Inference: if added, the skill folder would be `writing-style-digest`, following the `<plugin>-<skill>` rule noted in `setup/rename-map.json` |

Examples from the plugin README: `/writing-style:digest summary docs/*.md`,
`/writing-style:digest compare spec_v1.md spec_v2.md`, `/writing-style:digest minutes transcript.txt`.

## 2. How it works

```mermaid
flowchart TD
    A["Request + source files"] --> B{"What does the user need?"}
    B -->|"summary, overview, handover"| S["summary<br/>read references/summary.md"]
    B -->|"what changed between versions"| C["compare<br/>read references/compare.md"]
    B -->|"minutes, decisions, actions"| M["minutes<br/>read references/minutes.md"]
    B -->|"not clear"| Q["Ask one question; do not guess"]
    S --> R["Read every source in full → fill the template → self-check"]
    C --> R
    M --> R
```

Only the reference file of the chosen mode is read (about 1.1 KB each).

**Rules for every mode** (`SKILL.md`):

1. Read every source in full before writing.
2. Sources only: no fact, owner, deadline, cause or number the sources lack; missing information is "not stated".
3. Mark inferences: start with `Inference:` (Vietnamese output `Suy luận:`, Japanese output `推測:`).
4. Report conflicts between sources, with which source says what.
5. Keep names, dates, numbers, units, IDs, versions and terms exactly. A project glossary or project rules, when the
   user has them, come first.
6. With several sources, name the source of each important point, e.g. `(spec_v2.pdf)`.
7. Do not change the sources. Answer in the chat unless the user wants a file; a new file goes next to the sources only
   when the user wants a file and names no place.
8. Output language: the one the user asks for, else the main language of the sources. Then check the wording with the
   core rules of the `writing-style` skill (correct > complete > clear > short > natural).

**Per mode** (`skills/digest/references/`):

| Mode | How | Output template |
|---|---|---|
| `summary` | Find purpose, main points, decisions, open questions, risks and actions; group repeated points once; the overview fits on one screen, complete beats short | `# Summary: <topic>`, Sources, Overview, Key points, Decisions, Open questions, Risks / issues, Action items, Notes / inferences |
| `compare` | Fix the order old → new (from file names, version numbers, dates; if unclear, ask or state the assumption); align by section, heading or ID, not by line position; classify: added, removed, changed requirement, changed number / date / condition / ID, wording only | `# Comparison: <old> → <new>`, table `# \| Section / ID \| Type \| Old \| New \| Possible impact`, wording-only list, unclear items |
| `minutes` | Write only what was said or recorded; automatic transcripts mishear names, numbers and terms: keep the transcript wording and add a "to confirm" note, never guess a correction | `# Meeting minutes: <title>`, date, participants, source, Summary, Decisions, table `# \| Action \| Owner \| Deadline \| Notes`, Open questions, Risks / follow-up |

In `compare`, the possible impact of a change is an inference and is marked; important changes quote the exact old and
new text; sections that cannot be matched go under "Unclear". In every template, an empty section is left out, not padded.

**Self-check before answering:** every number, date, name and ID in the result is in a source, unchanged; nothing
important is missing (decisions, open points, risks, conditions, exceptions); inferences are marked; conflicts are
listed; empty sections are left out.

## 3. Technologies used

- The skill is Markdown: `skills/digest/SKILL.md` (2,564 bytes) and 3 reference files `summary.md`, `compare.md`,
  `minutes.md` (1,113 to 1,173 bytes). The skill has no script and no hook of its own.
- Source files (Markdown, Word, PDF, transcripts) are read with Claude Code's own file tools; the skill ships no format
  converter. Inference: which formats can be read depends on the Claude Code session's tools, not on the plugin.
- The plugin's reminder hook `style_remind.py` (event `UserPromptSubmit`) may print a style reminder when the prompt has
  a keyword such as "minutes", "report" or "biên bản"; that hook belongs to the `writing-style` skill.
- Test: `tests/test_digest.py` (Python 3.8+; `json`, `os`, `re`, `unittest`).

## 4. Notable processing points

- **No guessing of the mode.** When the request fits no mode clearly, ask exactly one question.
- **No invented owners or deadlines** in minutes: write `not stated`; an owner or deadline that is implied but not said
  is marked as an inference.
- **Boundary with `writing-style`.** The trigger tests hold "near" cases (`near: writing-style`): shortening one
  paragraph belongs to `writing-style`, not to `digest` (`tests/test_digest.py`, `test_trigger_file`).
- **Project-neutral.** The test `test_no_project_specific_rules` checks that `SKILL.md` and the reference files do not
  name `kb/`, `CLAUDE.md`, `in/`, `out/` or a `q-doc-…` skill.
- **Context cost** (plugin README): the description always loaded is 188 characters; when used, `SKILL.md` adds 2,564
  bytes plus one reference file of at most about 1.2 KB.

## 5. Install

**The `writing-style` plugin alone** (`digest` ships with the `writing-style` skill and cannot be installed separately):

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.2.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install writing-style@ai-skills`
3. Open a new session. The skill list shows `writing-style:writing-style` and `writing-style:digest`.

The plugin writes nothing into the project; the skill needs no configuration of its own.

**With the other plugins.** No dependency. The output language follows rule 8 of the skill (the language the user asks
for, else the main language of the sources), not the `language` key.

**From version 1.** `setup/rename-map.json` has no row for `digest`: the skill is new in 2.1.0 and has no old name to
move. To move the plugin itself from version 1, see the README of the `writing-style` skill.

**Portable package (Windows x64).** `ai-skills-v2.2.0-portable.zip`: `install-all.cmd --target <project> writing-style`
(dry run), add `--apply`: it copies `skills/writing-style/` and `skills/digest/` into `.claude/skills/`. The `digest`
skill runs no Python, so it does not need the bundled Python.

## 6. Configuration, limits, troubleshooting, tests

**Configuration.** No keys of its own. A project glossary and project rules come first when the user has them (the
`writing-style` skill names the keys `glossary` and `project_rules` in `.writing-style/style.config.json`).

**Limits**

- `compare` works on two versions; with more than two, the user names the pair. Inference: the skill does not describe
  comparing three or more versions.
- Minutes are only as good as the transcript: the skill does not correct mishearings, it adds "to confirm" notes.
- There is no machine check (script) of the result; exact numbers and names rely on the model's self-check.

**Troubleshooting**

| Symptom | Fix |
|---|---|
| Claude uses `writing-style` instead of `digest` | Type `/writing-style:digest <mode> <file>` directly |
| Claude asks which mode | The request was unclear; name `summary`, `compare` or `minutes` |
| Old / new order reversed in a comparison | Put a version or date in the file names, or say which one is newer |
| Many "not stated" entries | The sources lack that information; add a source instead of asking Claude to fill it in |

**Tests** (from `plugins/writing-style/`):

```bash
python -I -B tests/test_digest.py
```

It checks the frontmatter (name, description Vietnamese first and English second, at most 600 characters, model-invocable),
one reference file per mode, the rules that keep a digest true to its sources, the output templates, the absence of
project-specific rules, and the trigger file (for each of vi / en / ja at least 5 prompts that must trigger and 3 that
must not). Run on 02/12/2026: 6 tests, OK. The trigger tests `evals/digest.triggers.json` run only with Claude Code.
