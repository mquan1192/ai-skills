[Tiếng Việt](README.md) · English

# kb-request: send a KB update request to the KB manager

A skill of the `kb` plugin, version 2.1.0. Paths in this README are relative to the plugin folder (`plugins/q-kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

In team mode (`mode: team`), only one person, the KB manager, writes the KB. Everyone else does not edit KB pages but sends a request file: a fact to add, a page that is out of date, or a new source to ingest. `kb-request` writes that request file from the template, with a source label on every content line. The KB manager handles the request with `kb-update`.

Use it when: the project is in team mode and you are not the KB manager; you have a new fact, see an out-of-date KB page, or have a new source document.
Do not use it when: the project is in `solo` mode (use `/q-kb:update` (folder install: `/kb-update`) directly); you only want to look something up (`kb-search`).

The skill **runs only when you type it** (`disable-model-invocation: true`); Claude does not call it on its own (`evals/request.triggers.json`: every case is "no trigger").

| Install type | Command |
|---|---|
| Plugin | `/q-kb:request <project>/<part> <what to add or fix>` · `/q-kb:request sync <project>/<part>` |
| Folder install | `/kb-request …`; the installer copies this skill only with `--mode team` |

Examples:
- `/q-kb:request demo/main Add the rounding rule of the billing module (meeting decision 30/11)`
- `/q-kb:request sync demo/main` (new documents in `projects/demo/main/docs/`)

## 2. How it works

```
/q-kb:request <project>/<part> <content>
   │ 0. read kb.config.json
   │    mode = solo              → say to use /q-kb:update, stop
   │    the KB manager's machine → say /q-kb:update can do it now (write a request only if you still want one)
   │ 1. policy check (default rules + policy_file)
   │ 2. write ONE file: .qkb/work/requests/REQ-YYYYMMDD-HHMM-<topic>.md
   ▼ 3. report the request ID and main content; go on with the current KB
```

Steps (from `skills/request/SKILL.md`):
1. **Config**: reads `kb.config.json` (`mode`, `language`, `requests_folder`, `request_prefixes`, `policy_file`, `issue_id_patterns`, `source_labels`). An existing `.qkb/local/kb-manager.json` means this is the KB manager's machine.
2. **Policy check first**: the default rules in `.qkb/engine/templates/kb-policy.default.md`, then `policy_file`. A forbidden finding → no request is written; you are told what and where, without the value.
3. **Write the request**: file `<requests_folder>/<prefix>YYYYMMDD-HHMM-<short-topic>.md`, prefix = first entry of `request_prefixes`. The folder is checked first so the name is new. Template: `.qkb/engine/templates/request.md`.
4. **Tell you**: the request ID and its main content; the KB changes only after the KB manager publishes a new version.

Input: your words, `kb.config.json`, the request template, the policy. Output: exactly one request file. The skill changes no KB page.

### Request file (`templates/request.md`)

```
# REQ-YYYYMMDD-HHMM-<topic>
- Status: open
- From: <who> · <date time>
- Target: <project>/<sub> · <documents, if known>
- Type: add-fact | sync-sources | rule-change | glossary | template | improvement | other
- Issue IDs: <IDs, new, or —>
- Content:
  - [USER] … | [CODE] … | [DOC] … | [INFER] …
- Policy check: done by requester
- Result:
```

Source label of each content line (when `source_labels` is `true`, the default):

| Label | What it holds |
|---|---|
| `[USER]` | Your words, verbatim + date |
| `[CODE]` | `path:line` (root-relative) + version; the file was read |
| `[DOC]` | Document name + section / page |
| `[INFER]` | Basis, confidence high or medium, who must confirm. Low confidence → not sent |

- Content that defines, closes or changes an issue → its ID in the form of `issue_id_patterns` (`new` for a new one), one line per issue: `**<ID>** · Status: <…> · Affects: <files> · Source: <ref>`.
- `sync <project>/<part>` → type `sync-sources`, listing the new or changed source paths.
- Type `improvement` = an idea to change how the KB is run: problem, proposal, gain, cost. Never applied directly; the manager rates it and the user chooses.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Claude Code tools | `Read`, `Glob` (pre-approved); `Write` is **not** pre-approved: Claude Code asks you before the file is saved | `SKILL.md` (`allowed-tools`); `tests/test_skills.py` (`test_request_write_is_not_pre_approved`) |
| Template, policy | `templates/request.md`, `templates/kb-policy.default.md` (copied by the installer into `.qkb/engine/templates/`) | `templates/` |
| Scripts | No script and no engine command is run | `SKILL.md` |

## 4. Notable processing and design points

- **One file, with a prompt**: `Write` is not in `allowed-tools`, so every save goes through Claude Code's confirmation.
- **Knows the mode**: in `solo` the skill writes nothing and points to `/q-kb:update`; on the manager's machine it says `/q-kb:update` can do the work right away.
- **Policy before writing**: credentials → `[MASKED]`; no personal data; no copying between projects. A forbidden finding → no request is written.
- **Sourced facts only**: only what you said or the skill verified. On the manager's side a line without a label goes back to the sender, and each `[CODE]` ref is re-read before it is written to the KB (`skills/update/references/add.md`, `team.md`).
- **No name clash**: the request folder is listed before naming; the name holds the date and time to the minute.
- **Request life cycle** (`skills/update/references/team.md`): `open` → `in-progress` → `done` or `rejected`; type `improvement`: `open`, `chosen`, `rejected`, `parked`. On publish the manager sets `Status: done` and `Result: <version> + files`.
- **Related hook**: at session start `kb_session.py` counts open requests (`Status: open` or `in-progress`) and reminds the manager to run `/q-kb:update`; on other machines the reminder points to `/q-kb:request` (folder install: `/kb-request`) (`hooks/kb_session.py`).

## 5. Install

Needs: Claude Code. This skill needs no Python; the engine and hooks of the `kb` plugin need Python 3.10+ with SQLite FTS5 and `bash`.

**The `kb` plugin alone, in team mode**:
1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Write team mode into the project: from the downloaded plugin, `python setup/install.py --target <project> --init-data --mode team` (dry run), add `--apply`.
4. The KB manager runs on their machine: `python setup/install.py --target <project> --init-data --mode team --manager --apply`. The marker `.qkb/local/kb-manager.json` stays on that machine and is not shared. `--manager` without `--mode team` stops the installer (exit 2).

The combination `--mode team --manager --init-data` is covered by `tests/test_install.py`; with `--init-data` the installer copies no skill into `.claude/skills/`, because the plugin already provides it.

**Folder install**: `python setup/install.py --target <project> --mode team` (dry run), add `--apply`. In `solo` mode the installer does not copy this skill.

**With the other plugins**: no other plugin is needed.

**Portable package (Windows x64)**: `ai-skills-v2.1.0-portable.zip`; `install-all.cmd --target <project> kb --mode team` (dry run), add `--apply`.

**From version 1**: the old skill name → `kb-request` (table in `setup/rename-map.json`); the redirect skill under the old name is placed only when the project is in team mode (`setup/rename-map.json`: `only_mode: team`). Automatic move: `python setup/migrate.py --target <project>` (dry run), add `--apply`; undo with `--rollback <stamp>`. The old labels `[U]`, `[C]`, `[D]`, `[I]` are still read by the manager as the new ones.

## 6. Configuration, limits, troubleshooting, tests

### Configuration (`kb.config.json`)

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | Must be `team` for the skill to write a request |
| `language` | `auto` | Language of the report back |
| `requests_folder` | `.qkb/work/requests` | Where request files go |
| `request_prefixes` | `["REQ-"]` | The first entry is the file name prefix |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Issue ID forms |
| `source_labels` | `true` | A source label is required on every line |
| `policy_file` | empty | Project rules |

### Limits
- A request does not change the KB at once; the KB changes when the manager publishes. Meanwhile `kb-search` answers from the published version and warns when the topic has an open request.
- The skill sends nothing outside the project; the request file stays in the project's work folder. How that folder is shared between machines is up to the team (Inference: the plugin README does not describe syncing `.qkb/work/` between machines).

### Troubleshooting

| Symptom | What to do |
|---|---|
| The skill says "use `/q-kb:update`" and stops | `mode` is `solo`. Reinstall with `--mode team` if the team has a KB manager |
| No `/kb-request` after a folder install | The installer copies this skill only in team mode |
| The request was not written | A policy finding (credentials, personal data); remove that part and send again |
| The manager returned a content line | The line has no source label, or a `[CODE]` ref does not match the current file |

### Tests

From `plugins/q-kb/`: `python -I -B tests/run_tests.py --quick` (includes `tests/test_skills.py`: manual-only, `Write` not pre-approved; `tests/test_install.py`: the skill is copied by mode). Activation prompts: `evals/request.triggers.json`.
