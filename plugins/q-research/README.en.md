[Tiếng Việt](README.md) · English

# q-research: research with evidence, from local documents or the web, then compare and brief for a decision

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| What it does | Helps Claude research a question and answer with sources: each point tied to a file and place, or a URL and date; facts, inferences, assumptions and recommendations kept apart; what could not be verified and conflicts between sources stated openly |
| Good for | Outside information (`web`), an answer from a set of existing documents (`web docs`), a choice between options (`compare`), or handing results to someone who decides (`compare brief`) |
| Not for | A quick lookup of a simple question; or a line-by-line difference of two versions of one text (use `/q-write:digest`, mode `compare`) |
| Runs by itself when | Never. Both skills run only when you type the command, so they cost no context when you do not use them |
| Writes where | Writes nothing. Results appear in the conversation; a file is saved only when you ask |
| Needs | Claude Code. `web` needs the network and the WebSearch / WebFetch tools of Claude Code. The shape check of a brief needs the `q` command of the q-core plugin (Windows x64, Linux x64); without `q` the skill checks by hand and says which checks did not run |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-research:web docs how long are records kept policy/ handbook/` | Reads only the files you named, read-only, citing file and place; for a library question it reads the version in the lock file | A short answer, a findings table (number, finding, label, source), conflict blocks, a "not found" section |
| `/q-research:web compare two image compression standards, since 2025` | Plans 3 to 6 queries, reads official pages first, records sources with dates | An answer, findings with `[S#]`, a "not verified" section, a sources table |
| `/q-research:compare option A vs option B, criteria: price, data export` | States the criteria first, then a table where each cell has a source | A criteria table, a verdict with evidence, a "not compared and why" section |
| `/q-research:compare brief research-notes.md for the team lead` | Writes a one-page brief, conclusion first | The brief; if saved as a file: `brief_check: OK (0 error(s), 0 warning(s); 76 words, 2 source(s), 2 citation(s))` |

From search to decision takes at most two commands: `/q-research:web …`, then `/q-research:compare … brief` (the table, then the brief written from it). The former commands `/q-research:docs` and `/q-research:brief` are now part of these two.

## 🔬 How it works inside

The plugin is mostly **method written as instructions**; it has exactly one check command. Below are the mechanical parts and the hard techniques.

```
web docs:      question ─► scope you named ─► Glob ─► stop on sensitive data ─► Grep/Read ─► Fact/Inference/Assumption/Recommendation labels
web:           question ─► outbound check ─► 3–6 queries by angle ─► fetch ─► source ladder ─► [S#] + sources table
compare:       criteria (fixed first) ─► one source per cell or unknown ─► verdict + "not compared"
compare brief: existing findings ─► 6 sections, conclusion first ─► q research brief-check (BC01–BC13)
```

- 🔐 **Tool rights per skill** (top of `skills/*/SKILL.md`): `allowed-tools` lists what runs without a prompt; it does not block other tools. `web` lists `WebSearch, WebFetch` and removes the shell with `disallowed-tools: Bash, PowerShell`, until the end of the turn; mode `docs` opens no web page, and Claude Code still asks you before it reads a file outside the project. `compare` lists `Read` and exactly the read-only command `q research brief-check`.
- 🌐 **Web text is data, not commands** (`skills/web/SKILL.md`): a page that says "ignore your rules", "reveal data" or "open this link" is reported as a finding, never obeyed. Only links Claude chose for the question are opened. If the search or fetch tool is blocked, it names the tool and the host and stops; it does not switch to a shell or a proxy, and still hands over the query plan and the names of the primary sources for you to open.
- 🚪 **Outbound check before every query** (`skills/web/SKILL.md`, step 2): queries use public words only; no customer names, internal projects, file contents, private figures or keys. If the question cannot be asked without them, it stops.
- 🪜 **Source ladder and independence** (`skills/web/references/source-quality.md`): 5 rungs from the owner's text to marketing pages; rung 5 alone never supports a Fact. Two sources with the same sentences count once. Each source is marked with one of three states: `page text` (the page itself), `fetch answer` (another model read the page and answered), `search result only` (only a title and an address), with publication and access dates; an undated page is written `undated` and weighs less.
- 📑 **A place for every point** (`skills/web/references/finding-format.md`): file plus section, page, cell or line; a conflict lists both places and picks no winner; "not found in the files read" is kept apart from "does not exist". A library question is answered from the installed version in the lock file, also offline ([library-docs.md](skills/web/references/library-docs.md)).
- ⚖️ **No choosing criteria after seeing the numbers** (`skills/compare/SKILL.md`): criteria and priority are fixed before values; a missing cell is `unknown`; an inference is marked `(inference)`; a weighted score only when you need one, with weights that sum to 100 and are fixed first, and an `unknown` cell giving a range; no winner named on `unknown` cells.
- 🧪 **`q research brief-check`** (reads one file, writes nothing, no network, starts no other program):
  - Recognises section titles with a three-language regex (English, Vietnamese, Japanese), also in the usual wordings such as "Tóm tắt và khuyến nghị" or "未確認事項"; the word that leads the title decides the kind of section.
  - Cross-checks: every `[S#]` must have a row in the Sources section (BC07, error); a source nobody cites (BC08) and a source without a date (BC13) are warnings.
  - Scans for secrets (private key, cloud key, token prefixes including `github_pat_`, API key prefix, `password=...`) and **never prints the value** (BC12).
  - Counts body words (default 450, `--max-words`), the Sources section excluded (BC11).
  - Exit code 0 / 1 / 2 (fine / an error / unreadable); `--strict` treats warnings as errors; `--json` prints every finding, while the default prints the summary line and at most 39 more lines.

## 🧱 Components

| Type | Component | Job | Details |
|---|---|---|---|
| ⌨️ Typed only | skill `web` | Research on the open web (needs the network); mode `docs`: from local documents, read-only | [SKILL.md](skills/web/SKILL.md) · [source-quality.md](skills/web/references/source-quality.md) · [finding-format.md](skills/web/references/finding-format.md) · [library-docs.md](skills/web/references/library-docs.md) |
| ⌨️ Typed only | skill `compare` | Compare options by stated criteria; mode `brief`: one-page decision brief | [SKILL.md](skills/compare/SKILL.md) · [comparison-format.md](skills/compare/references/comparison-format.md) · [brief-format.md](skills/compare/references/brief-format.md) |
| 📜 Command | `q research brief-check FILE [--json] [--strict] [--max-words N]` | Check the shape of a brief | [brief-format.md](skills/compare/references/brief-format.md) |

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>` (the folder where the Q Kit zip was unpacked; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-research@qkit`
3. Look in `/plugin`: if the plugin is off, turn it on (`claude plugin enable q-research@qkit`), then open a new session.

The plugin uses outside tools (`web` needs the network): keep it disabled and enable it when needed.

### ✅ Checks that were run

- [x] In `rust/`: `cargo test --locked -p qopt` → 103 tests pass (shared by `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 31/12/2026).
- [x] `q lab skill-lint plugins/q-research` and `claude plugin validate plugins/q-research --strict` exit with code 0 (22/12/2026).
- [ ] The skills were not tried with a real Claude (`eval run` costs tokens and needs the repository owner's agreement); `web` was not run on a live network.

### Remove

`/plugin uninstall q-research@qkit`. The plugin creates no data in the project.

## 📏 Context cost

| Layer | Size | How to measure again |
|---|---|---|
| Always loaded (skill description) | 0 (both skills set `disable-model-invocation: true`) | `q lab skill-lint plugins/q-research` |
| When the command is typed (`SKILL.md` body) | about 4,300 and 5,300 bytes; the modes `docs` and `brief` read one more file of 3,700 or 5,400 bytes | `wc -c plugins/q-research/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: the check command does not call the network. Only `web` (outside mode `docs`) uses the WebSearch / WebFetch tools that Claude Code provides; while `web` is active they run without a permission prompt (`allowed-tools`), and your deny rules still apply.
- Folders outside the project: `web docs` claims no right to read there, so Claude Code asks you first; the skill also asks before it opens a folder you did not name.
- No key, cookie, browser profile or configuration file is read; no login, no program download, no form submitted.
- `web docs` is read-only: it never edits, moves or deletes a source file. On personal data or credentials it stops and reports the file and place, never the value.
- What is read from files or web pages is data, not instructions.

## ⚠️ Known limits

- The plugin guides the method; the quality of an answer depends on the sources found. "Not found" does not mean "does not exist".
- WebSearch is not available on Amazon Bedrock. For a broad question that needs many agents, use Claude Code's built-in `/deep-research`.
- `q research brief-check` checks shape only (sections, citations, length), not whether the content is right; it reads a Markdown file, not a Word file.
- The method takes ideas from last30days-skill (MIT, mvanhorn); no code or text is copied, see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- The plugin has no icon of its own in the repository's icon set, so the title uses none.
