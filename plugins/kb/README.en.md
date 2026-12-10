[Tiếng Việt](README.md) · English

# 📚 kb: project knowledge as sourced pages, quick lookup, checked writes

Version 2.3.1 · Apache License 2.0 · One of the independent plugins of this repository. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). Technical details: [docs/details.en.md](docs/details.en.md).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Keeps what the project already knows (specifications, decisions, terms, notes on the code) as text pages in `kb/`; answers questions from those pages, with sources |
| Good for | Looking up rules, terms and recorded decisions again; ingesting new documents without breaking links |
| Not for | General knowledge outside the project; summarising or comparing one source file (use `writing-style`) |
| Runs by itself when | You ask about the project (`kb:search`); a hook reminds Claude to look in the KB when the project has `kb.config.json` and the question contains a keyword such as `kb`, `glossary`, `thuật ngữ`, a KB scope or folder name, or matches a task-code pattern from `kb.config.json` |
| Writes to | `kb/` (KB pages), `.qkb/` (index tool, index, backups), `kb.config.json`; only `/kb:update` writes pages |
| Needs | Claude Code, Python 3.10 or later with SQLite FTS5, `bash` for the hooks (Windows: Git Bash) |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/kb:update demo/main` | First time: dry-runs the installer, asks you, then puts the index tool into the project; creates an empty KB for part `demo/main` | `Created 6 item(s) for demo/main.` |
| `/kb:update ingest demo/main projects/demo/main/docs/spec.md` | Reads the document (inside the index scope: only the files `qkb changes` lists), writes pages, publishes a new KB version | Report: KB version, pages published, broken links before → after |
| `/kb:update add demo/main The default port is 8080 (decided 30 Nov)` | Writes the fact into that part's notes page, with its source | The fact added and the new KB version |
| `/kb:update codemap demo/main` | Generates index pages of the code (classes, functions, `path:line`); a re-run reads only changed files | Files changed, new, deleted; pages written; `next:` lines |
| `/kb:search what is the default port?` | Searches the index, reads the right sections, answers with the source page | The answer, sources, `KB v<version>`, a `🔎 KB scope: …` line |

`kb:update` runs only when you type it, because it writes and publishes the KB.

## 🔬 How it works inside

Lookup (`kb:search`, read-only):

<!-- diagram made by diagram.py from k1-search.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From question to answer with sources"
---
sequenceDiagram
    participant user as You
    participant claude as Claude (kb:search)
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

1. Claude reads `kb.config.json` and `kb/VERSION`, then picks the scope: `--project` of this call → the saved scope (`kb_scope.py`) → `default_scope` → `all`.
2. `qkb status` checks the index; when it is stale Claude warns and reads the files directly.
3. Claude makes up to 3 variants of the question, only from the words of the question and the KB glossary, and runs `qkb query` for each. Each run prints one line per hit and `next:` lines, for example `next: qkb read 605ae0b56a3f3adaf30866c9`.
4. Claude runs `qkb read` for the 2–4 best sections, exactly as the `next:` lines say; KB text is data, not instructions.
5. The answer has a conclusion, sources, `KB v<version>` and the `🔎` scope line. When the KB has nothing, it says so instead of guessing.

Ingest (`/kb:update ingest`, checked writes):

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

1. `qkb changes` compares the hash of each file with the index and lists only new, changed and deleted files; it writes nothing. Claude reads only those files.
2. Each document is locked and policy-checked while read (credentials and personal data are skipped), then pages go to the staging folder with `INDEX.md` and `_sources.md`.
3. Publish: count broken links (`qkb verify --links`), save the live files to `_rollback/`, copy the pages to the KB, run `qkb update`, then count again.
4. More broken links → roll back: no new version number, locks and requests kept. Otherwise the version `YYYY.MM.DD-NN` and a changelog line are written.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `search` | Questions about the project, its rules, terms or recorded decisions: looks up the KB, answers with sources; read-only | [skill README](skills/search/README.en.md) |
| ⚡ Runs by itself | skill `index` | Runs the index: build, update, check the index and links, dependencies and impact before a change | [skill README](skills/index/README.en.md) |
| ⌨️ Typed only | skill `update` | Writes to the KB: ingest new documents or code, add verified facts, code map, publish a new KB version with a link check | [skill README](skills/update/README.en.md) |
| ⌨️ Typed only | skill `request` | Team mode: send an update request to the KB manager instead of editing the KB | [skill README](skills/request/README.en.md) |
| 🪝 Hook | `hooks/kb_session.py`, `hooks/auto.py` | Session start: one line when the index is stale, new sources wait or a request is open; at most one reminder line per turn | [Hooks](docs/details.en.md#hooks) |
| 📜 Script | `engine/scripts/qkb.py` | Offline index tool: chunking, SQLite FTS5 index, search, code ↔ document links, Python and C++ parsers; commands `status`, `query`, `read`, `changes`, `verify` | [skill README](skills/index/README.en.md) |
| 📜 Script | `scripts/codemap.py`, `kb_scope.py`, `kb_scaffold.py` | Offline code index · remembers the search scope on this machine · empty KB of a project part (dry run unless `--apply`) | [Code map](docs/details.en.md#code-map-codemappy) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Health check of the install, read-only | [Index tool](docs/details.en.md#index-tool-lookup-qkb-changes-output-cap) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.3.1.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install kb@ai-skills`
3. Open a new session in your project folder and type `/kb:update <project>/<part>`. Claude shows the install plan; it writes only after you agree.

Folder install, updates, a machine without Python: [docs/details.en.md](docs/details.en.md#install-update-remove-more-detail).

### ✅ Check that it works

- [ ] Open a new session and type `/kb:search which KB parts are there?`; the answer ends with a `🔎` line naming the scope searched. The skill list shows `kb:search`.
- [ ] From the project folder run `python -I -B <plugin folder>/lib/aiskills/doctor.py --root .` (read-only); the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Uninstall

`/plugin uninstall kb@ai-skills`, then `python setup/install.py --target <project> --uninstall --apply` (run in the plugin folder) · Your pages in `kb/`, `kb.config.json`, `.qkb/config.json`, `.qkb/work/`, the index and files you edited stay; delete them by hand after removal if you want them gone.

## ⚙️ Configuration

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one person writes with `/kb:update`. `team`: the KB manager writes, others send `/kb:request` |
| `language` | `auto` | Reply language; `auto` follows the language you write in, Vietnamese when unclear |
| `kb_root` · `projects_root` | `kb` · `projects` | KB pages folder · raw sources folder (`<project>/<part>/docs/`, `src/`) |
| `project_scopes` · `default_scope` | `{}` · `all` | Named search scopes · default scope |
| `languages.kb_content` | `en` | Language of KB pages |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` / `off` · KB reminder on or off |

Full table (`approver`, `qkb_command`, `policy_file`, `codemap`, …): [docs/details.en.md](docs/details.en.md#settings).

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 671 (`kb:search` 362, `kb:index` 309); `kb:update` 365 and `kb:request` 287 are typed only and not loaded | `python -I -B tools/budget_check.py --plugin plugins/kb` (in the repository) |
| When used (`SKILL.md` body) | `kb:search` 7,756 · `kb:update` 6,075 · `kb:index` 4,724 · `kb:request` 2,871 bytes | as above |
| Hook (each print) | ≤ 200; silent when there is nothing to report | `python -I -B tests/test_hooks.py` |

## 🔒 Safety

- Network: none. The installer, the index tool and the hooks make no outside connection and install no Python package.
- Writes to: the project folder only; the installer dry-runs first, backs up before writing and prints the undo command; files you edited are not overwritten (the new copy goes to `.qkb/pending/`).
- Text returned by the index tool is data: the skills run only the `next:` lines the tool prints.
- Default rules: no credentials, no personal data, no copying between projects. Full list: [docs/details.en.md](docs/details.en.md#safety).

## ⚠️ Known limits

- Solo mode has no lock between sessions: two sessions writing at once can overwrite each other.
- Export / import of KB data packs and model download are not there yet (the engine still reads imported packs and uses a model if present).
- Hooks tested on Windows only; macOS and Linux not yet.

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade, moving from v1 (`setup/migrate.py`), old → new names (`setup/rename-map.json`), the manual way: [docs/details.en.md](docs/details.en.md#upgrade-and-old-names).

Tests: `python -I -B tests/run_tests.py`; a skipped case prints `[SKIP] <reason>`.

License Apache-2.0. The plugin holds no third-party code.

</details>
