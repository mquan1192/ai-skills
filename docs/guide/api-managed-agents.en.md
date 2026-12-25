[Tiếng Việt](api-managed-agents.md) · English

# Running one task through the Managed Agents API (paid)

A page of the Q Kit [README](../../README.en.md). New in 4.0.0. The English model reference: `plugins/q-flow/skills/tasks/references/api-managed-agents.md`.

> ⚠️ **Every run costs money.** The API is billed per token and per session hour, on top of the Claude plan you already use. Version 4.1.0 has not made a real run yet: treat the first run as a test, and try it first on the sample project `tools/sample-project/`. Work done in Claude Code does not need this page.

## When to use it

The command `q flow ma-run` sends **one** task of the `tasks` protocol (`.workflow/tasks/<ID>/`) to **one** Claude Managed Agents session (beta API). One task, one session; 4.1.0 does not use multi-agent orchestration. Use it when the approver agrees to pay for that task.

Command: `q flow ma-run <command> <ID>`. Result files go to `<paths.process_log>/agents/`.

## Steps

| Step | Command | Network | Result |
|---|---|---|---|
| 1. Plan | `q flow ma-run plan <ID>` | No | Reads `TASK.json`, picks the model tier, checks the SHA-256 of the inputs, prints the model, effort and the reason for the tier; writes `<ID>.plan.json`. The same input files give the same plan |
| 2. Estimate the cost | `q flow ma-run estimate <ID> [--hours H] [--turns N] [--output-per-turn T]` | No | Cost table: sessions, session hours, tokens per model, USD; writes `<ID>.estimate.json` with the SHA-256 of the plan |
| 3. Ask for approval | Send the cost table to the approver | No | Without approval, stop here |
| 4. Set the key | The approver does it (below the table) | No | |
| 5. Run | `q flow ma-run run <ID> --approved-usd <approved amount>` | Yes | The session runs until it finishes, reaches the spending limit or runs out of time |

The estimate is an upper bound: every turn counts as reading the whole context again, with no cache discount. Default: 20 turns, 2,000 output tokens per turn. Example: the sample task `SAMPLE-1` (Opus 5.6, 1 hour) is estimated at 3.07 USD. The price table is in `.workflow/prices.json` (session fee 0.08 USD per hour; the batch discount does not apply).

**Setting the key (step 4), done only by the approver:**

- Put the API key in the environment variable named by `api.key_env` (default `ANTHROPIC_API_KEY`; the name must start with `ANTHROPIC_` or `CLAUDE_`), in your own terminal.
- Set `api.enabled` to `true` in `.workflow/workflow.config.json`.
- Never paste the key into the chat, a file or the config. `q` only checks whether the variable exists; it never prints or writes the value.

## When `run` refuses

`run` exits with code 1 and names every missing point on one line, without calling the network:

- `api.enabled` is not `true`;
- the key variable is not set;
- `--approved-usd` is missing, the approved amount is lower than the estimate, or the files changed after the estimate (the plan SHA-256 differs);
- the run would exceed `api.max_sessions` or `api.max_session_hours` (default 1 session, 1 hour).

## Cost stops

- The session is created with a spending limit equal to the approved amount (list prices). At the limit the platform stops new work.
- After `api.max_session_hours` `ma-run` sends an interrupt.
- Asynchronous tool calls are off in the agent template.
- Every printed line and every written file passes a mask: the key value and strings shaped like keys become `[MASKED]`.

## Result

- `<ID>.run.json`: environment, agent and session IDs; status, stop reason, usage, the agent's messages.
- Project files are not mounted in the session. The agent returns the file contents in its last message, each under a line `=== FILE <path>`. The holder of the task checks them, writes the files inside the `write_set`, then runs `task done`.
- Exit code 3: the session needs a person (a tool call waits for approval, the spending limit was reached, or time ran out). Open the session in the Console to handle it.
- `ma-run` deletes nothing. When the resources are no longer needed, the approver archives or deletes them in the Console.

## Project copies of the templates and what is not verified

The installer copies the agent template to `.workflow/agents/agent.json` and the price table to `.workflow/prices.json`. Edit the project copies (`tier`, `effort`, `system`, tools; prices), never the ones in the plugin. `--agent` and `--prices` point to other files.

Not verified:

- No real run has been made; every test uses a fake transport and makes no network call.
- Before the first run, check the endpoints and the beta version built into `q` (last checked on 2026-12-18) and the price table against the current documentation: the API is in beta.
