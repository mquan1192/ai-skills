[Tiếng Việt](README.md) · English

# flow-tasks: several AI sessions, no roles

Package `q-flow` · version 4.0.0 · called only when the user types it (`disable-model-invocation: true`) · used when the config has `mode: multi`

## 1. What the skill does, when to use it

`flow-tasks` replaces the `team` and `lead` skills of 3.x. There are no roles: any session can create, claim, do, stop or take over a task. Each task is a folder `.workflow/tasks/<ID>/`; each file in it has exactly one writer, and the `flow.py task` script enforces this: a refused command writes nothing. Project values (approver, thresholds, folders) come from `.workflow/workflow.config.json`. Project rules come before the skill.

**Use it when** the config has `mode: multi` (the old value `team` is read as `multi`) and several sessions work on one project. Examples (from `evals/tasks.triggers.json`; the skill is manual only, so these queries check that the model does **not** call it by itself):

- "Ba phiên AI cùng làm một repo, mỗi phiên tự nhận việc. Làm sao để hai phiên không nhận trùng một việc hay ghi đè file của nhau?"
- "Tell the session working on the export task to stop now, keep its partial result and hand the task back."
- "各セッションが自分で決めた選択肢を一覧にして、取り消し方法と一緒に承認・却下したいです。"

**Do not use it** in `solo` mode (use `/q-flow:card`), or only to create a card and run its gate.

| Install | Call |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:tasks` |
| Folder install | `/flow-tasks` |

Argument hint: `[new | claim | done | status | decide | api]`.

## 2. How it works

```text
task new ──> OPEN ──claim──> CLAIMED ──done──> DONE ──decide──> accept / reject each CHOICE-n
               ^                │   │
               │             release stop / cancel (STOP.json)
               │                │
            takeover <── EXPIRED (lease ran out)
```

| File | Written by | Holds |
|---|---|---|
| `TASK.json` | The session that created the task | Title, 5-line brief head, `write_set`, inputs with SHA-256, check level, 5 tier fields |
| `CLAIM.json` | The session holding the task | Worker label, `claim_token`, lease, context at claim, model tier, notes |
| `RESULT.json` | The holder, at `done` | Files with SHA-256, check receipt, the `CHOICE-n` lines, a 2-line report |
| `STOP.json` | Any session | Stop or cancel order, reason |
| `DECISIONS.json` | The coordinating session | Accept / reject per `CHOICE-n` |

A worker's steps: `task list --open` → read the brief and inputs → `task claim` (keep the `TOKEN`) → work inside the `write_set`, `task note` after each step → check by `check_level` → `task done` → send `[DONE]` (at most 2 lines) with the message tool.

## 3. Technology

- Standard-library Python scripts: `.workflow/scripts/flow.py task …`, `flow.py autonomy …`, `scripts/agents/ma_run.py`.
- Atomic lock with an exclusively created file (`O_CREAT | O_EXCL`); writes go through a temporary file and `os.replace`.
- Model table `tiers.table` (`fable`, `opus`, `sonnet`, `haiku`), no network call.

## 4. Notable points

- **Atomic claim**: two sessions running `claim` at once: exactly one wins; a `write_set` that overlaps a held task is refused (path prefixes, no wildcards).
- **Lease and token**: after `tasks.lease_minutes` (120) the task is `EXPIRED`; only `takeover` can take it, and it must state what was looked at (`--checked`). The old token is refused, so a late writer cannot overwrite the new result.
- **Stop orders**: no hook; the holder sees the order at its next `renew`, `note` or `done` (exit 4), so the skill asks for `renew` at every stop point.
- **Autonomy**: `autonomy.level` `standard` (default) or `cautious`; four cases always ask: cannot be undone, sensitive data, effect outside the work area, broken plan. A pull request is merged alone only when `flow.py autonomy merge` says `GO`.
- **Context**: `context.warn_tokens` (200,000) is the one mark; `claim` refuses above it without `--reason`.
- **Paid API**: `ma_run.py plan` → `estimate` → the approver agrees → `run --approved-usd`; 4.0.0 has made no real run.

## 5. Install

Install the `q-flow` package, then set `mode: multi` in `.workflow/workflow.config.json` (the installer turns an old `team` into `multi`). The `task` command is part of `.workflow/scripts/flow.py`; no role folders or INBOX are needed. The tasks folder (`tasks.dir`) is created by the first `task new`.

## 6. Configuration, limits, troubleshooting, tests

| Key | Default | Meaning |
|---|---|---|
| `tasks.dir` | `.workflow/tasks` | Tasks folder |
| `tasks.lease_minutes` | 120 | Lease of a claim |
| `tasks.max_active_per_worker`, `tasks.max_active_total` | 1, 0 | Tasks one worker may hold; overall cap (0 = none) |
| `context.warn_tokens` | 200000 | Clear / compact mark |
| `autonomy.level` | `standard` | Autonomy level |
| `report.max_waiting_items` | 3 | Items waiting for the approver at once |

- **Limits**: claiming through pushed branches (cloud, one branch per session) is not tested against a real remote; the API part has made no real run.
- **Troubleshooting**: exit code 1: read the printed line, it names the missing field or the reason; a lock left over 60 seconds is removed.
- **Tests**: `python -I -B tests/test_tasks.py`, `tests/test_decisions.py`, `tests/test_skills.py` in the package folder.
