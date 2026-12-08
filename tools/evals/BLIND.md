# Blind comparison of two skill versions

`blind_eval.py` compares a base version and a candidate version of one skill on a fixed set of tasks.
Writers answer each task with one version; judges see two answers as "A" and "B" and pick the better one,
without knowing which version wrote which.

A run spends tokens fast: the full level is about 90 sub-agents for 10 tasks. Batch runs are started by
hand, with the owner's agreement, like the trigger tests (`README.md`). `validate` and `plan` run nothing.

## Test definition

One JSON file; paths are relative to it. Keep it, the tasks and the prompts outside the plugins.

```json
{
  "name": "writing-style",
  "versions": {"base": "old/writing-style", "candidate": "new/writing-style"},
  "tasks": [
    {"id": "T01", "file": "tasks/T01.md"},
    {"id": "T06", "file": "tasks/T06.md", "trap": true}
  ],
  "writer_prompt": "prompts/writer.md",
  "judge_prompt": "prompts/judge.md",
  "blind_terms": ["2.1.0", "2.2.0"],
  "aa_tasks": ["T01", "T02", "T03"],
  "thresholds": {"min_wins": 7, "allow_trap_loss": false, "allow_correctness_fail": false, "max_aa_decisive": 1},
  "tokens": {"writer": 30000, "judge": 58000, "leak_check": 80000},
  "leak": {"ngram_words": 5, "ja_chars": 8, "min_shared_terms": 4},
  "levels": {"minimal": {"model": "haiku"}}
}
```

| Key | Meaning |
|---|---|
| `versions` | The two skill folders. The writer of a version may read only that folder. |
| `tasks` | One file per task. `trap: true` = a task the candidate must not lose. |
| `writer_prompt` | Text with `{skill_dir}` and `{task}`. The tool adds: write the answer to `answer.md`. |
| `judge_prompt` | Text with `{task}`, `{answer_a}`, `{answer_b}` and the criteria. The tool adds the verdict format. It must not name a version. |
| `blind_terms` | Words that name a version (numbers, labels). The folder names that differ between the two versions are added. |
| `aa_tasks` | Tasks for the A-A control pairs (default: all, in order). |
| `thresholds` | `min_wins` (default: more than half of the tasks), trap loss, correctness, `max_aa_decisive` (default: no limit, only reported). |
| `tokens` | Estimates per sub-agent, for the warning. Measure one run and correct them. |
| `leak` | Limits of the verbatim leak check. |
| `levels` | Change `runs`, `aa` or `model` of a level. |

## Levels and the token warning

| Level | Rounds per version | A-A pairs | Model | Sub-agents for 10 tasks |
|---|---|---|---|---|
| `minimal` (suggested) | 1 | 1 | sonnet | 33 |
| `standard` | 3 | 2 | sonnet | 93 |
| `full` | 3 | 3 | opus | 94 |

`minimal` gives an indicative result (one answer per version, no majority); use `standard` or `full` for a
release decision. Before a run the tool prints, for the level: the number of sub-agents (writers, judges, leak
check), the model, the rounds and the estimated tokens.

The level is never chosen for you:

- `run` without `--level`: the warning of every level is printed. At a terminal the tool asks for a level and
  starts only when a level name is typed; Enter or another answer stops. In a script it stops.
- `run --level <level>` without `--yes`: the warning is printed; at a terminal `yes` must be typed, in a
  script it stops.

```
python -I -B tools/evals/blind_eval.py validate <blind.json>
python -I -B tools/evals/blind_eval.py plan <blind.json>
python -I -B tools/evals/blind_eval.py run <blind.json> --level minimal --yes --out <outside the repo>/blind-1
python -I -B tools/evals/blind_eval.py tally <blind.json> --level minimal --out <outside the repo>/blind-1
```

## What a run does

1. **Blinding check**: no task and no judge prompt contains a blind term. A hit stops the run.
2. **Leak check, layer 1 (script)**: each task against every text file of both versions: shared 5-word
   phrases, shared 8-character Japanese runs, 4 or more shared numbers / codes / CamelCase names. A hit stops
   the run; `validate` runs the same check.
3. **Leak check, layer 2 (one sub-agent)**: reads the tasks and the skill files and looks for an example of
   the same situation in other words. It writes `leak.json`; anything but `"leak": false` stops the run. After
   fixing the tasks, delete `leak.json`.
4. **Writers**: one sub-agent per answer, `runs` answers per version and task, plus one candidate answer per
   A-A pair when `runs` is 1.
5. **Answer check**: an answer that contains a blind term shows its source; the run stops before judging.
6. **Pairs**: pair (task n, round k) puts the candidate in A when n + k is even, else in B. Fixed, not random:
   half of the pairs each way, and inside a task the candidate changes side between rounds. A-A pairs set two
   candidate answers against each other; a winner there is noise.
7. **Judges**: one sub-agent per pair. It gets the task and the two answers as A and B, never the key
   (`key.json`) or a folder name, and writes `verdict.json`:
   `{"winner": "A" | "B" | "tie", "correct": {"A": true, "B": true}, "reason": "..."}`.
8. **Tally**: a version wins a task when it wins more than half of the rounds (2 of 3); else the task is a tie.
   FAIL when the candidate wins fewer than `min_wins` tasks, loses a trap task, has an answer judged not
   correct, has more decisive A-A pairs than `max_aa_decisive`, or a pair has no valid verdict.

Every sub-agent is `claude -p` started in a new empty folder (clean context) with `--model` of the level; a
writer may also read its version folder. Results come only from the files the sub-agents write; the tool
never reads a transcript.

## Results folder (`--out`)

`--out` must be outside both version folders; keep it outside the repository.

| File | Content |
|---|---|
| `key.json` | Level and pairs: which answer is A and B |
| `leak.json` | Layer 2 leak check |
| `answers/<base or candidate>/<task>-<round>.md` | Answers (`-aa` = extra A-A answer) |
| `verdicts/<pair>.json` | Verdicts |

A stopped run continues with the same command: answers and verdicts already in `--out` are kept, nothing is
paid twice. Delete a file to run that step again.

## Tests

```
python -I -B -m unittest discover -s tools/evals -p test_blind_eval.py
```

Offline, on made-up data, with a stand-in for `claude`: pairs, tally, leak checks, level choice and warning,
a whole run and its continuation. No token is spent.
