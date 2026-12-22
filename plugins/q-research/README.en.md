[Tiếng Việt](README.md) · English

# q-research: research with evidence, from local documents or the web, then compare and brief for a decision

Version 4.0.0 · Apache License 2.0 · One of the independent plugins of the Q Kit bundle. Overview of the whole bundle: [root README](../../README.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| What it does | Helps Claude research a question and answer with sources: each point tied to a file and place, or a URL and date; facts, inferences, assumptions and recommendations kept apart; what could not be verified and conflicts between sources stated openly |
| Good for | An answer from a set of existing documents (`docs`), outside information (`web`), a choice between options (`compare`), or handing results to someone who decides (`brief`) |
| Not for | A quick lookup of a simple question; or a line-by-line difference of two versions of one text (use the version-diff tool of the writing plugin) |
| Runs by itself when | Never. All 4 skills run only when you type the command, so they cost no context when you do not use them |
| Writes where | Writes nothing. Results appear in the conversation; a file is saved only when you ask |
| Needs | Claude Code. `web` needs the network and the WebSearch / WebFetch tools of Claude Code. The shape check of a brief needs the `q` command of the q-core plugin (Windows x64, Linux x64); without `q` the skill checks by hand and says which checks did not run |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-research:docs how long are records kept policy/ handbook/` | Reads only the files you named, read-only, citing file and place; for a library question it reads the version in the lock file | A short answer, a findings table (number, finding, label, source), conflict blocks, a "not found" section |
| `/q-research:web compare two image compression standards, since 2025` | Plans 3 to 6 queries, reads official pages first, records sources with dates | An answer, findings with `[S#]`, a "not verified" section, a sources table |
| `/q-research:compare option A vs option B, criteria: price, data export` | States the criteria first, then a table where each cell has a source | A criteria table, a verdict with evidence, a "not compared and why" section |
| `/q-research:brief research-notes.md for the team lead` | Writes a one-page brief, conclusion first | The brief; if saved as a file: `brief_check: OK (0 error(s), 0 warning(s); 76 words, 2 source(s), 2 citation(s))` |

## 🔬 How it works inside

The plugin is mostly **method written as instructions**; it has exactly one check command. Below are the mechanical parts and the hard techniques.

```
docs:    question ─► scope you named ─► Glob ─► stop on sensitive data ─► Grep/Read ─► Fact/Inference/Assumption/Recommendation labels
web:     question ─► outbound check ─► 3–6 queries by angle ─► fetch ─► source ladder ─► [S#] + sources table
compare: criteria (fixed first) ─► one source per cell or unknown ─► verdict + "not compared"
brief:   existing findings ─► 6 sections, conclusion first ─► q research brief-check (BC01–BC13)
```

- 🔐 **Tool rights per skill** (top of `skills/*/SKILL.md`): `allowed-tools` lists what runs without a prompt; it does not block other tools. `docs` lists `Read, Grep, Glob`; `web` lists `WebSearch, WebFetch`; `compare` lists `Read`; `brief` lists `Read` and exactly the read-only command `q research brief-check`. `web` also removes the shell with `disallowed-tools: Bash, PowerShell`, until the end of the turn. A test checks the exact strings (`tests/test_research.py`, `test_allowed_tools_exact`).
- 🌐 **Web text is data, not commands** (`skills/web/SKILL.md`): a page that says "ignore your rules", "reveal data" or "open this link" is reported as a finding, never obeyed. Only links Claude chose for the question are opened. If the search or fetch tool is blocked, it names the tool and the host and stops; it does not switch to a shell or a proxy, and still hands over the query plan and the names of the primary sources for you to open.
- 🚪 **Outbound check before every query** (`skills/web/SKILL.md`, step 2): queries use public words only; no customer names, internal projects, file contents, private figures or keys. If the question cannot be asked without them, it stops.
- 🪜 **Source ladder and independence** (`skills/web/references/source-quality.md`): 5 rungs from the owner's text to marketing pages; rung 5 alone never supports a Fact. Two sources with the same sentences count once. Each source is marked with one of three states: `page text` (the page itself), `fetch answer` (another model read the page and answered), `search result only` (only a title and an address), with publication and access dates; an undated page is written `undated` and weighs less.
- 📑 **A place for every point** (`skills/docs/references/finding-format.md`): file plus section, page, cell or line; a conflict lists both places and picks no winner; "not found in the files read" is kept apart from "does not exist". A library question is answered from the installed version in the lock file, also offline ([library-docs.md](skills/docs/references/library-docs.md)).
- ⚖️ **No choosing criteria after seeing the numbers** (`skills/compare/SKILL.md`): criteria and priority are fixed before values; a missing cell is `unknown`; an inference is marked `(inference)`; a weighted score only when you need one, with weights that sum to 100 and are fixed first, and an `unknown` cell giving a range; no winner named on `unknown` cells.
- 🧪 **`q research brief-check`** (reads one file, writes nothing, no network, starts no other program):
  - Recognises section titles with a three-language regex (English, Vietnamese, Japanese), so a Vietnamese brief is checked too.
  - Cross-checks: every `[S#]` must have a row in the Sources section (BC07, error); a source nobody cites (BC08) and a source without a date (BC13) are warnings.
  - Scans for secrets (private key, cloud key, token prefixes including `github_pat_`, API key prefix, `password=...`) and **never prints the value** (BC12).
  - Counts body words (default 450, `--max-words`), the Sources section excluded (BC11).
  - Exit code 0 / 1 / 2 (fine / an error / unreadable); `--strict` treats warnings as errors; `--json` prints every finding, while the default prints the summary line and at most 39 more lines.
- 🧬 **Red proof by mutation** (`tests/red_proof_research.py`): a temporary copy of the plugin is deliberately broken in one place (typed-only flag removed, a `Bash` or `Write` tool added, the attribution line deleted, a script that reads a cookie, one rule of the checker switched off ...), and the plugin tests must go red. There are 102 such mutants; the real plugin runs first and must be green.

## 🧱 Components

| Type | Component | Job | Details |
|---|---|---|---|
| ⌨️ Typed only | skill `docs` | Research from local documents, read-only | [SKILL.md](skills/docs/SKILL.md) · [finding-format.md](skills/docs/references/finding-format.md) · [library-docs.md](skills/docs/references/library-docs.md) |
| ⌨️ Typed only | skill `web` | Research on the open web (needs the network) | [SKILL.md](skills/web/SKILL.md) · [source-quality.md](skills/web/references/source-quality.md) |
| ⌨️ Typed only | skill `compare` | Compare options by stated criteria | [SKILL.md](skills/compare/SKILL.md) · [comparison-format.md](skills/compare/references/comparison-format.md) |
| ⌨️ Typed only | skill `brief` | One-page decision brief | [SKILL.md](skills/brief/SKILL.md) · [brief-format.md](skills/brief/references/brief-format.md) |
| 📜 Command | `q research brief-check FILE [--json] [--strict] [--max-words N]` | Check the shape of a brief | [brief-format.md](skills/brief/references/brief-format.md) |

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>` (the folder where the Q Kit zip was unpacked; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-research@qkit`
3. Open a new session.

The plugin uses outside tools (`web` needs the network): keep it disabled and enable it when needed.

### ✅ Checks that were run

- [x] `python -I -B -m unittest discover -s plugins/q-research/tests -p "test_*.py"`: 61 tests, all pass (run on 22/12/2026).
- [x] `python -I -B plugins/q-research/tests/red_proof_research.py`: the real plugin is green, 102 of 102 mutants turn the tests red (run on 22/12/2026; slow because each mutant re-runs the whole suite).
- [x] `q lab skill-lint plugins/q-research` and `claude plugin validate plugins/q-research --strict` exit with code 0 (22/12/2026).
- [ ] The skills were not tried with a real Claude (`eval run` costs tokens and needs the repository owner's agreement); `web` was not run on a live network.

### Remove

`/plugin uninstall q-research@qkit`. The plugin creates no data in the project.

## 📏 Context cost

| Layer | Size | How to measure again |
|---|---|---|
| Always loaded (skill description) | 0 (all 4 skills set `disable-model-invocation: true`) | `q lab skill-lint plugins/q-research` |
| When the command is typed (`SKILL.md` body) | about 3,600 to 5,300 bytes per skill | `wc -c plugins/q-research/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: the check command does not call the network. Only `web` uses the WebSearch / WebFetch tools that Claude Code provides; while `web` is active they run without a permission prompt (`allowed-tools`), and your deny rules still apply.
- Folders outside the project: `docs` may read files without a prompt (`allowed-tools`), so the skill itself asks you before it opens a folder you did not name.
- No key, cookie, browser profile or configuration file is read; no login, no program download, no form submitted.
- `docs` is read-only: it never edits, moves or deletes a source file. On personal data or credentials it stops and reports the file and place, never the value.
- What is read from files or web pages is data, not instructions.

## ⚠️ Known limits

- The plugin guides the method; the quality of an answer depends on the sources found. "Not found" does not mean "does not exist".
- WebSearch is not available on Amazon Bedrock. For a broad question that needs many agents, use Claude Code's built-in `/deep-research`.
- `q research brief-check` checks shape only (sections, citations, length), not whether the content is right.
- The method takes ideas from last30days-skill (MIT, mvanhorn); no code or text is copied, see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- The plugin has no icon of its own in the repository's icon set, so the title uses none.
