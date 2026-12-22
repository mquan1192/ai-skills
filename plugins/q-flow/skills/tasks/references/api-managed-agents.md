# Running one task as a Managed Agents session (API, paid)

Contents: 1 When · 2 Steps · 3 When `run` refuses · 4 Cost stops · 5 Result · 6 Project copies of the templates

## 1. When

Runs **one** task of this protocol in **one** Claude Managed Agents session (beta API). It uses a separate API key
and is billed per token and per session hour. Version 4.0.0 has not made a real run yet: treat the first run as a test.

Work done in Claude Code needs none of this. The API is another channel: use it only when the approver agrees, and
first with the sample project `tools/sample-project/` of the repository. A paid run is a red item (extra cost).

Script: `python .workflow/scripts/agents/ma_run.py <command> <ID>`. Files go to `<paths.process_log>/agents/`.

## 2. Steps

1. **Plan** (no network): `ma_run.py plan <ID>`. Reads `TASK.json`, picks the tier, reads the inputs (compares their
   SHA-256), prints model, effort and the tier reason, writes `<ID>.plan.json`. The same files give the same plan.
2. **Estimate** (no network): `ma_run.py estimate <ID> [--hours H] [--turns N] [--output-per-turn T]`. Prints the
   cost table: sessions, session hours, tokens per model, USD. It is an upper bound: every turn counts as reading the
   whole context again, with no cache discount. Writes `<ID>.estimate.json` with the plan's SHA-256.
3. **Send the cost table to the approver** with a confirm block. Without approval stop here.
4. **The approver sets the key** as the environment variable named by `api.key_env` (default `ANTHROPIC_API_KEY`) in
   their own terminal, and sets `api.enabled` to `true` in `.workflow/workflow.config.json`. Never paste a key into
   the chat, a file or the config.
5. **Run**: `ma_run.py run <ID> --approved-usd <approved amount>`.

## 3. When `run` refuses

Exit code 1, every missing point named on one line:

- `api.enabled` is not `true`;
- the key variable is not set (the script checks only that it exists; it never prints or writes the value);
- `--approved-usd` is missing, lower than the estimate, or the files changed after the estimate (plan SHA-256 differs);
- the run would exceed `api.max_sessions` or `api.max_session_hours`.

## 4. Cost stops

- The session is created with a spending limit equal to the approved amount (list prices). At the limit the platform
  stops new work.
- After `api.max_session_hours` the script sends an interrupt.
- One task, one session; no multi-agent orchestration. Asynchronous tool calls are off in the template.
- Every printed line and written file passes a mask: the key value and strings shaped like keys become `[MASKED]`.

## 5. Result

- `<ID>.run.json`: environment, agent and session IDs, status, stop reason, usage, the agent's messages.
- Project files are not mounted. The agent returns file contents in its last message, each under a line
  `=== FILE <path>`. The holder of the task checks them, writes them inside the write set, then runs `task done`.
- Exit code 3: the session needs a person (a tool call waits for approval, the spending limit was reached, or time
  ran out). Open the session in the Console to handle it.
- The script deletes nothing. The approver archives or deletes the resources in the Console when no longer needed.

## 6. Project copies of the templates

The installer copies the agent template to `.workflow/agents/agent.json` and the price table to
`.workflow/prices.json`. Edit the project copies (`tier`, `effort`, `system`, tools; prices), never the plugin's.
`--agent` and `--prices` point to other files. Before the first real run, check `scripts/agents/api.json` and the
prices against the current documentation: the API is in beta.
