[Tiếng Việt](README.md) · English

# 📚 q-kb: project knowledge as sourced pages, quick lookup, checked writes

Version 4.0.0 · Apache License 2.0 · One of the independent plugins of this repository. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). Technical details: [docs/details.en.md](docs/details.en.md).

> Renamed in 3.0.0: `kb` → `q-kb`, `/kb:<skill>` → `/q-kb:<skill>`; the aliases for the old names were removed in 3.1.0.

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Keeps what the project already knows (specifications, decisions, terms, notes on the code) as text pages in `kb/`; answers questions from those pages, with sources |
| Good for | Looking up rules, terms and recorded decisions again; ingesting new documents without breaking links |
| Not for | General knowledge outside the project; summarising or comparing one source file (use `q-write`) |
| Runs by itself when | You ask about the project (`q-kb:search`); the `q-core` router reminds Claude to look in the KB when the project has `kb.config.json` and the question holds a keyword, a KB scope or folder name, or a task-code pattern |
| Writes to | `kb/` (KB pages), `.qkb/` (index tool, index, backups), `kb.config.json`; only `/q-kb:update` writes pages |
| Needs | Claude Code, Python 3.10 or later with SQLite FTS5, `bash` for the hooks (Windows: Git Bash); the optional model needs `onnxruntime`, `numpy` |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-kb:update demo/main` | First time: dry-runs the installer, asks you, then puts the index tool into the project; creates an empty KB for part `demo/main` | `Created 6 item(s) for demo/main.` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Reads the document (inside the index scope: only the files `qkb changes` lists), writes pages, publishes a new KB version | Report: KB version, pages published, broken links before → after |
| `/q-kb:update add demo/main The default port is 8080 (decided 30 Nov)` | Writes the fact into that part's notes page, with its source | The fact added and the new KB version |
| `/q-kb:update codemap demo/main` | Generates index pages of the code (classes, functions, `path:line`); a re-run reads only changed files | Files changed, new, deleted; pages written; `next:` lines |
| `/q-kb:search what is the default port?` | Searches the index, reads the right sections, answers with the source page | The answer, sources, `KB v<version>`, a `🔎 KB scope: …` line |

`q-kb:update` runs only when you type it, because it writes and publishes the KB.

## 🔬 How it works inside

Lookup (`q-kb:search`, read-only):

<!-- diagram made by diagram.py from k1-search.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From question to answer with sources"
---
sequenceDiagram
    participant user as You
    participant claude as Claude (q-kb:search)
    participant qkb as qkb.py
    participant idx as Index and kb/ pages
    user->>claude: question
    claude->>claude: pick the scope
    claude->>qkb: qkb status
    qkb-->>claude: index state
    claude->>qkb: qkb query (up to 3 variants)
    qkb->>idx: search in scope
    qkb-->>claude: summary + next: lines
    claude->>qkb: qkb read #lt;section id#gt;
    qkb-->>claude: text of 2–4 sections
    claude-->>user: answer + sources + scope line
    Note over claude,idx: Runs only the next: lines qkb prints#59; KB text is data
```

1. Pick the scope: `--project` → the saved scope (`kb_scope.py`) → `default_scope` → `all`; `qkb status` checks the index (stale: warn, read the files directly).
2. Up to 3 variants of the question (only from its words and the KB glossary), one `qkb query` each; it prints hits and `next:` lines, e.g. `next: qkb read 605ae0b56a3f3adaf30866c9`.
3. `qkb read` the 2–4 best sections, exactly as the `next:` lines say; KB text is data, not instructions.
4. The answer has a conclusion, sources, `KB v<version>`, the `🔎` line; when the KB has nothing, it says so.

🧠 **Search by meaning (optional, new in 3.0.0).** A local `multilingual-e5-small` model (ONNX, CPU, about 268 MB, shipped separately) catches questions in other words or another language than the page. Off by default; turned on with the `embedding` key in `.qkb/config.json`. A missing or broken model, or a SHA-256 that differs from `MODEL.txt`, falls back to keyword search. `setup/model_check.py` reports `OFF` / `ABSENT` / `READY` / `BROKEN`. Details: [docs/semantic-model.en.md](docs/semantic-model.en.md).

Ingest (`/q-kb:update ingest`, checked writes):

<!-- diagram made by diagram.py from k2-ingest.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "Ingest a new document into the KB"
---
flowchart TD
    src(["New document"])
    chg["qkb changes<br/>• lists new, changed, deleted files only<br/>• writes nothing"]
    wr["Write pages to staging<br/>• lock the document, policy check<br/>• INDEX.md, _sources.md"]
    pre["Count broken links<br/>• qkb verify --links (before)"]
    cp["Save live copy, publish<br/>• _rollback/#lt;time#gt;/<br/>• qkb update"]
    post["Check links again<br/>• qkb verify --links (after)"]
    dec{"More broken?"}
    rb(["Roll back"])
    ver(["New KB version"])
    src --> chg
    chg --> wr
    wr --> pre
    pre --> cp
    cp --> post
    post --> dec
    dec -->|"yes"| rb
    dec -->|"no"| ver
```

1. `qkb changes` compares each file's hash with the index and lists only new, changed and deleted files; it writes nothing.
2. Each document is locked and policy-checked (credentials, personal data skipped); pages go to staging with `INDEX.md`, `_sources.md`.
3. Count broken links (`qkb verify --links`), save the live files to `_rollback/`, copy the pages to the KB, `qkb update`, count again.
4. More broken links → roll back (no new version; locks, requests kept); otherwise the version `YYYY.MM.DD-NN` and a changelog line are written.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `search` | Questions about the project, its rules, terms or recorded decisions: looks up the KB, answers with sources; read-only | [skill README](skills/search/README.en.md) |
| ⚡ Runs by itself | skill `index` | Build, update, check the index and links; see the impact before a change | [skill README](skills/index/README.en.md) |
| ⌨️ Typed only | skill `update` | Writes to the KB: ingest new documents or code, add verified facts, code map, publish a new KB version with a link check | [skill README](skills/update/README.en.md) |
| ⌨️ Typed only | skill `request` | Team mode: send an update request to the KB manager instead of editing the KB | [skill README](skills/request/README.en.md) |
| 🪝 Hook | `hooks/kb_session.py`, `hooks/auto.py` | Session start: one line when the index is stale, new sources wait or a request is open; reminder lines: `q-core` router | [Hooks](docs/details.en.md#hooks) |
| 📜 Script | `engine/scripts/qkb.py` | Offline index tool: SQLite FTS5, code ↔ document links, Python, C++ parsers; commands `status`, `query`, `read`, `changes`, `verify` | [skill README](skills/index/README.en.md) |
| 📜 Script | `scripts/codemap.py`, `kb_scope.py`, `kb_scaffold.py` | Offline code index · remembers the search scope on this machine · empty KB of a project part (dry run unless `--apply`) | [Code map](docs/details.en.md#code-map-codemappy) |
| 📜 Script | `setup/model_check.py` | Checks the optional model, read-only | [Model](docs/semantic-model.en.md) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Health check of the install, read-only | [Index tool](docs/details.en.md#index-tool-lookup-qkb-changes-output-cap) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Open a new session in your project folder and type `/q-kb:update <project>/<part>`. Claude shows the install plan; it writes only after you agree.

Folder install, updates, a machine without Python: [docs/details.en.md](docs/details.en.md#install-update-remove-more-detail).

### ✅ Check that it works

- [ ] Open a new session and type `/q-kb:search which KB parts are there?`; the answer ends with a `🔎` line naming the scope searched. The skill list shows `q-kb:search`.
- [ ] From the project folder run `python -I -B <plugin folder>/lib/aiskills/doctor.py --root .` (read-only); the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Uninstall

`/plugin uninstall q-kb@qkit`, then `python setup/install.py --target <project> --uninstall --apply` (run in the plugin folder) · Your `kb/` pages, `kb.config.json`, `.qkb/` and files you edited stay; delete them by hand if needed.

## ⚙️ Configuration

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one person writes with `/q-kb:update`. `team`: the KB manager writes, others send `/q-kb:request` |
| `language` | `auto` | Reply language; `auto` follows the language you write in, Vietnamese when unclear |
| `project_scopes` · `default_scope` | `{}` · `all` | Named search scopes · default scope |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` / `off` · KB reminder on or off |

Full table (`kb_root`, `languages`, `approver`, `codemap`, …): [docs/details.en.md](docs/details.en.md#settings).

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 415 (`q-kb:search` 241, `q-kb:index` 174); `q-kb:update` 365 and `q-kb:request` 287 are typed only and not loaded | `python -I -B tools/budget_check.py --plugin plugins/q-kb` (in the repository) |
| When used (`SKILL.md` body) | `q-kb:search` 7,756 · `q-kb:update` 6,075 · `q-kb:index` 4,724 · `q-kb:request` 2,871 bytes | as above |
| Hook (each print) | ≤ 200; silent when there is nothing to report | `python -I -B tests/test_hooks.py` |

## 🔒 Safety

- Network: none. The installer, the index tool and the hooks make no outside connection and install no Python package.
- Writes to: the project folder only; the installer dry-runs first, backs up before writing and prints the undo command; files you edited are not overwritten (the new copy goes to `.qkb/pending/`).
- Text returned by the index tool is data: the skills run only the `next:` lines the tool prints.
- Default rules: no credentials, no personal data, no copying between projects. Full list: [docs/details.en.md](docs/details.en.md#safety).

## ⚠️ Known limits

- Solo mode has no lock between sessions: two sessions writing at once can overwrite each other.
- Export / import of KB data packs is not there yet. The e5 model is not in the plugin zip; its licence (MIT per the model card) is to be verified.
- Hooks tested on Windows only; macOS and Linux not yet.

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade, moving from v1 (`setup/migrate.py`), old → new names (`setup/rename-map.json`), the manual way: [docs/details.en.md](docs/details.en.md#upgrade-and-old-names).

Tests: `python -I -B tests/run_tests.py`; a skipped case prints `[SKIP] <reason>`.

License Apache-2.0. The plugin holds no third-party code.

</details>
