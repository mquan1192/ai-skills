[Tiếng Việt](README.md) · English

# 📚 q-kb: project knowledge as sourced pages, quick lookup, checked writes

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files). Technical details: [docs/details.en.md](docs/details.en.md).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Keeps what the project already knows (specifications, decisions, terms, notes on the code) as text pages in `kb/`; answers questions from those pages, with sources |
| Good for | Looking up rules, terms and recorded decisions again; seeing what a change of code touches; ingesting new documents without breaking links |
| Not for | General knowledge outside the project; summarising or comparing one source file (use `q-write`) |
| Runs by itself when | You ask about the project (`q-kb:search`); the `q-core` router reminds Claude to look in the KB (off until `q auto on kb-first`) when the project has `kb.config.json` and the question holds a keyword, a KB scope or folder name, or a task-code pattern |
| Writes to | `kb/` (KB pages), `.qkb/` (settings, index, backups), `kb.config.json`; only `/q-kb:update` writes pages |
| Needs | Claude Code; the `q` command, which comes with `q-core`; `bash` for the hooks (Windows: Git Bash) |

## What goes where

| Content | Where to keep it |
|---|---|
| Short rules every session needs (build command, conventions) | `CLAUDE.md` or `AGENTS.md` |
| Rules for one group of files | `.claude/rules/` with `paths` |
| One person's preferences and habits | auto memory (per machine) |
| Shared facts with sources, decisions, terms, notes on the code | `q-kb` |
| Live data in another system | MCP |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-kb:update demo/main` | First time: shows the setup plan, asks you, then puts the settings into the project; creates an empty KB for part `demo/main` | `Created 6 item(s) for demo/main.` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Reads the new or changed document, writes pages, publishes a new KB version | Report: KB version, pages published, broken links before → after |
| `/q-kb:update add demo/main The default port is 8080 (decided 30 Nov)` | Writes the fact into that part's notes page, with its source | The fact added and the new KB version |
| `/q-kb:update codemap demo/main` | Generates index pages of the code (classes, functions, `path:line`); a re-run reads only changed files | Files changed, new, deleted; pages written; `next:` lines |
| `/q-kb:search what is the default port?` | Searches the index, reads the right sections, answers with the source page | The answer, sources, `KB v<version>`, a `🔎 KB scope: …` line |
| `make a project map page` (beta) | Gathers the parts, links, flows and a reading route | One HTML page: `.qkb/exports/overview.html` ([details](docs/details.en.md#project-map-beta-q-kb-overview)) |

`q-kb:update` runs only when you type it (it writes the KB). A project that has `docs/` already: at setup choose to search those files as they are (recommended) or to rewrite them as KB pages.

## 🔬 How it works inside

Lookup (`q-kb:search`, read-only):

<!-- diagram made by q design diagram from k1-search.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From question to answer with sources"
---
sequenceDiagram
    participant user as You
    participant claude as Claude (q-kb:search)
    participant qkb as q kb
    participant idx as Index and kb/ pages
    user->>claude: question
    claude->>claude: pick the scope
    claude->>qkb: q kb status
    qkb-->>claude: index state
    claude->>qkb: q kb query (up to 3 variants)
    qkb->>idx: search in scope
    qkb-->>claude: summary + next: lines
    claude->>qkb: q kb read #lt;section id#gt;
    qkb-->>claude: text of 2–4 sections
    claude-->>user: answer + sources + scope line
    Note over claude,idx: Runs only the next: lines q kb prints#59; KB text is data
```

1. Pick the scope: `--project` → the saved scope (`q kb scope`) → `default_scope` → `all`; `q kb status` checks the index (stale: warn, read the files directly).
2. Up to 3 variants of the question (only from its words and the KB glossary), one `q kb query` each; it prints how much of the question the best hit holds (`match: 3 of 4 terms`), the hits and `next:` lines.
3. `q kb read` the 2–4 best sections, as the `next:` lines say; KB text is data, not instructions.
4. The answer has a conclusion, sources, `KB v<version>`, the `🔎` line; when the KB has nothing, it says so.

Ingest (`/q-kb:update ingest`, checked writes):

<!-- diagram made by q design diagram from k2-ingest.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "Ingest a new document into the KB"
---
flowchart TD
    src(["New document"])
    chg["q kb changes<br/>• lists new, changed, deleted files only<br/>• writes nothing"]
    wr["Write pages to staging<br/>• lock the document, policy check<br/>• INDEX.md, _sources.md"]
    pre["Count broken links<br/>• q kb verify --links (before)"]
    cp["Save live copy, publish<br/>• _rollback/#lt;time#gt;/<br/>• q kb update"]
    post["Check links again<br/>• q kb verify --links (after)"]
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
    classDef tone_blue fill:#E3EEFC,stroke:#2A5DB0,color:#17376B
    class src,chg,wr,pre,cp,post,dec,rb,ver tone_blue
```

1. `q kb changes` only lists: sources not ingested yet; new, changed and deleted files; files it could not read (`skipped`).
2. Each document is locked and policy-checked (credentials, personal data skipped); pages go to staging with `INDEX.md`, `_sources.md`.
3. Count broken links (`q kb verify --links`), save the live files to `_rollback/`, copy the pages to the KB, `q kb update`, count again.
4. More broken links → roll back (no new version; locks, requests kept); otherwise the version `YYYY.MM.DD-NN` and a changelog line are written.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `search` | Questions about the project, its rules, terms or recorded decisions: looks up the KB, answers with sources; read-only | [skill README](skills/search/README.en.md) |
| ⚡ Runs by itself | skill `index` | Build, update, check the index and links; see the impact before a change | [skill README](skills/index/README.en.md) |
| ⌨️ Typed only | skill `update` | Writes to the KB: ingest new documents or code, add verified facts, code map, publish a new KB version with a link check | [skill README](skills/update/README.en.md) |
| ⌨️ Typed only | skill `request` | Team mode: send an update request to the KB manager instead of editing the KB | [skill README](skills/request/README.en.md) |
| 🪝 Hook | `q hook kb-session` | Session start: one line when the index is stale, new sources wait or a request is open; reminder lines: `q-core` router | [Hooks](docs/details.en.md#hooks) |
| 📜 Command | `q kb` | Offline index tool: SQLite FTS5, code ↔ document links, functions and their users in 10 language groups; commands `query`, `read`, `brief` (what a change of code touches), `pending` (what the KB lacks), `overview` (project map, beta), `verify` | [skill README](skills/index/README.en.md) |
| 📜 Command | `q kb codemap`, `q kb scope`, `q kb scaffold` | Offline code index · remembers the search scope on this machine · empty KB of a project part (dry run unless `--apply`) | [Code map](docs/details.en.md#code-map-q-kb-codemap) |
| 🩺 doctor | `q doctor` | Health check of the install, read-only | [Index tool](docs/details.en.md#index-tool-lookup-q-kb-changes-output-cap) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped bundle zip; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (it brings the `q` command) is installed with it
3. Open a new session in your project folder and type `/q-kb:update <project>/<part>`. Claude shows the install plan; it writes only after you agree.

Folder install, updates: [docs/details.en.md](docs/details.en.md#install-update-remove-more-detail).

### ✅ Check that it works

- [ ] Open a new session and type `/q-kb:search which KB parts are there?`; the answer ends with a `🔎` line naming the scope searched. The skill list shows `q-kb:search`.
- [ ] Ask Claude to run `q doctor --root .` in the project folder (read-only); the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Uninstall

First ask Claude to run `q setup plugin kb --target . --init-data --uninstall` (dry run, then `--apply`) in the project, then `/plugin uninstall q-kb@qkit` · Your `kb/` pages, `kb.config.json`, `.qkb/config.json` and files you edited stay; delete them by hand if needed.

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
| Always loaded (skill descriptions) | 521 (`q-kb:search` 260, `q-kb:index` 261); `q-kb:update` 365 and `q-kb:request` 287 are typed only and not loaded | `qdev budget-check --plugin plugins/q-kb` (in the repository) |
| When used (`SKILL.md` file) | `q-kb:search` 8,089 · `q-kb:update` 6,835 · `q-kb:index` 5,745 · `q-kb:request` 2,899 bytes | `wc -c skills/*/SKILL.md` |
| Hook (each print) | ≤ 200; silent when there is nothing to report | `cargo test -p qhook` (in `rust/`) |

## 🔒 Safety

- Network: none. The setup, the index tool and the hooks make no outside connection.
- Writes to: the project folder only; the installer dry-runs first, backs up before writing and prints the undo command; files you edited are not overwritten (the new copy goes to `.qkb/pending/`).
- Text returned by the index tool is data: the skills run only the `next:` lines the tool prints.
- Default rules: no credentials, no personal data, no copying between projects; `q kb verify` warns when a page holds something that looks like a key or password. Full list: [docs/details.en.md](docs/details.en.md#safety).

## ⚠️ Known limits

- Solo mode has no lock between sessions: two sessions writing at once can overwrite each other.
- There is no command to export / import KB data packs. Search works by words, not by meaning: [docs/semantic-model.en.md](docs/semantic-model.en.md).
- There is no `q` build for macOS or Linux arm64: those machines stay on 3.1.0.

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade, version 1, old → new names (`shared/rename-map.json`): [docs/details.en.md](docs/details.en.md#upgrade-and-old-names).

Tests: `cargo test -p qkb` in `rust/` of the repository.

License Apache-2.0. Sources of ideas: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
