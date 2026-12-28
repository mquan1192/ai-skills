[Tiếng Việt](README.md) · English

# q-flow:tasks: several AI sessions, no roles

Plugin `q-flow` · version 4.1.0 · runs only when the user types it (`disable-model-invocation: true`) · used when the config has `mode: multi`

Four things are q-flow's own: a frozen version identified by its hash, a release gate that refuses when a proof is missing, a recorded approval line, and no need for git. The rest can overlap with features built into Claude Code: see the table in section 2 before you choose.

## 1. What the skill does, when to use it

This skill replaces the `team` and `lead` skills of 3.x. There are no roles: any session can create, claim, do, stop or take over a task. Each task is a folder `.workflow/tasks/<ID>/`; each file in it has exactly one writer, and the `q flow task` command keeps this rule: a refused command writes nothing. Project values (approver, thresholds, folders) come from `.workflow/workflow.config.json`. Project rules come before the skill.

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

## 2. Built-in Claude Code features or q-flow

Compared with the Claude Code documentation on 22 December 2026. These features change fast, so check the [documentation](https://code.claude.com/docs/en/) again if you read this table much later.

| Part of q-flow | Built-in feature | How they relate |
|---|---|---|
| Task list, claim with a lock | Agent teams (experimental, off by default; the task list is stored on the machine, in `~/.claude/tasks/`) | Overlap when the sessions share one machine. q-flow adds: task files inside the project, write sets, a decision table |
| Sharing work among cloud sessions | Projects (public beta; a coordinator hands out the work, one branch per cloud thread) | Overlap. Let the platform share out the work; q-flow only keeps write sets and receipts |
| Work inside one session | Subagents; the Task tools (by default only on Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier); `/tasks` | A different purpose. `/tasks` lists the background work of the open session; it is not `/q-flow:tasks` |
| Review | `/code-review` (looks for bugs in the change; in a terminal it runs as a background subagent) | They complement each other. `/code-review` is not tied to the frozen digest |
| Shipping | `/ship` (opens a pull request, reviews, watches it), Claude Approvals (checks who still has to approve a GitHub pull request) | They complement each other. A card stops before the push |
| Going back | `/rewind` | No replacement: a file that only Bash commands changed is not restored, and snapshots are kept for about 30 days. A card uses git or the copy taken at the baseline |
| Permission prompts | Permission modes, auto mode | They can overlap. `autonomy` is an agreement in the skill; the permission mode is what really blocks an action |
| Freeze by hash, release gate, recorded approval line, no git | No equivalent feature found in the documentation | q-flow's own value |

In a GitHub project, turn on branch protection to make the approval certain: `q` cannot know who typed the approval line in a card.

## 3. How it works

```text
task new ──> OPEN ──claim──> CLAIMED ──done──> DONE ──decide──> accept / reject each CHOICE-n
               ^                │   │
               │                │   └─ stop: note, release ──> OPEN    cancel: note, release ──> CANCELLED
               │                │
            takeover <── EXPIRED (lease ran out)

CLAIMED ──submit──> SUBMITTED ──done, or close──> DONE      SUBMITTED ──resume──> CLAIMED
OPEN ──close (coordinating session)──> DONE
```

| File | Written by | Holds |
|---|---|---|
| `TASK.json` | The session that created the task; replaced by `task edit` (the old one goes to `history/`) | Title, 5-line brief head, `write_set`, inputs with SHA-256, check level, 5 tier fields |
| `CLAIM.json` | The session holding the task | Worker label, `claim_token`, lease, context at claim, model tier, notes |
| `RESULT.json` | The holder, at `done`; or the coordinating session, at `close` | Files with SHA-256, check receipt, the `CHOICE-n` lines, a 2-line report |
| `SUBMIT.json` | The holder, at `submit` | Files with SHA-256, a 2-line report; the task waits for a check |
| `STOP.json` | Any session | Stop or cancel order, reason |
| `DECISIONS.json` | The coordinating session | Accept / reject per `CHOICE-n` |

A worker's steps: `task list --open` → read the brief and inputs → `task claim` (keep the `TOKEN`) → work inside the `write_set`, `task note` after each step → check by `check_level` → `task done` → send `[DONE]` (at most 2 lines) with the message tool.

## 4. Notable points

- **Atomic claim**: two sessions running `claim` at once: exactly one wins; a `write_set` that overlaps a held task is refused (path prefixes, no wildcards). The lock works only between sessions that share one `.workflow/` folder.
- **Cloud sessions and worktrees**: each session has its own copy of `.workflow/`, so the coordinating session gives each one a task ID in advance. With local worktrees, run the task commands with `--root <main checkout>`.
- **Lease and token**: after `tasks.lease_minutes` (120) the task is `EXPIRED`; only `takeover` can take it, and it must state what was looked at (`--checked`). The old token is refused, so a late writer cannot overwrite the new result. A session that lost its `TOKEN` line prints it again with `task token <ID> --worker <label>`.
- **Stop and cancel**: no hook; the holder sees the order at its next `renew`, `note` or `done` (exit 4). In both cases: stop writing files, record the partial result with `note`, then `release`. After `cancel` nobody can claim the task again, and the write set stays held until the `release` or the end of the lease.
- **Handed in, waiting for a check**: `task submit` makes the task `SUBMITTED`. Its write set stays held, the lease no longer runs, and the worker may claim the next task. It ends with `task done --check <receipt>` of the holder or `task close` of the coordinating session; `task resume` goes on with it.
- **Changing a write set**: `task edit <ID> --write-set <path> ... --reason <t>` replaces the whole list; a held task needs the `TOKEN` of its holder.
- **Close**: work that was finished and then released ends as `DONE` with `task close <ID> --reason <t>`, not with `cancel`; `RESULT.json` names who closed it (`closed_by`).
- **Receipts**: `task done --check` compares the hash of each submitted file with the list in the receipt. A receipt without that list, or made before the last edit, is refused. A check task that found faults ends with `task done --verdict fail`: its receipt says `FAIL`, the task is `DONE`.
- **Autonomy**: `autonomy.level` `standard` (default) or `cautious`; four cases always ask: cannot be undone, sensitive data, effect outside the work area, broken plan. A pull request is merged alone only when `q flow autonomy merge` says `GO`.
- **Context**: `context.warn_tokens` (200,000) is the one mark; `claim` refuses above it without `--reason`.
- **Paid API**: `q flow ma-run plan` → `estimate` → the approver agrees → `run --approved-usd`; 4.1.0 has made no real run.

## 5. Install

Install the `q-flow` plugin (`q-core`, which carries the `q` program, comes with it), then set `mode: multi` in `.workflow/workflow.config.json` (the installer turns an old `team` into `multi`). No role folders or INBOX are needed. The tasks folder (`tasks.dir`) is created by the first `task new`. On a machine without `q` the skill can only read the state of the tasks, not claim or finish one.

## 6. Configuration, limits, troubleshooting, tests

| Key | Default | Meaning |
|---|---|---|
| `tasks.dir` | `.workflow/tasks` | Tasks folder |
| `tasks.lease_minutes` | 120 | Lease of a claim |
| `tasks.max_active_per_worker`, `tasks.max_active_total` | 1, 0 | Tasks one worker may hold; overall cap (0 = none) |
| `context.warn_tokens` | 200000 | Clear / compact mark |
| `context.require_tokens` | `false` | `true`: `claim` and `takeover` take `--context unknown` only with `--reason` |
| `autonomy.level` | `standard` | Autonomy level |
| `report.max_waiting_items` | 3 | Items waiting for the approver at once |
| `limits.start_file_kb` | 10 | Above this size of `STATUS.md`, `task status --write` prints one warning line; clean up with `task archive` |

- **Limits**: claiming by pushing a branch was tested with local clones, not yet from cloud sessions against real GitHub; the API part has made no real run.
- **Troubleshooting**: exit code 1: read the printed line, it names the missing field or the reason; a lock left over 60 seconds is removed.
- **Tests**: the tests of the `task` commands are in the `qflow` crate of the repository.
