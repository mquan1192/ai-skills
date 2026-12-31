# Anatomy of a skill

```
skill-name/
  SKILL.md          required: frontmatter, then the instructions
  references/       detail loaded only when a step says so (one level, no sub-folders)
  scripts/          code for the repeated or fragile part
  assets/           templates and files used in the output
```

## Frontmatter

| Key | Rule |
|---|---|
| `name` | Equals the folder. Lower case, digits, single hyphens. |
| `description` | What the skill does and when to use it. Main key words first: the words the user would type, in the user's language; a second language only when the project's other skills have it. One sentence that excludes the task most easily confused with it. Never summarise the steps: a model that reads a summary of the procedure follows the summary and skips the skill. |
| `argument-hint` | Shows what to type after the command. |
| `disable-model-invocation: true` | Only the user can call it, by typing the command. For a skill whose mere start does harm, or when the user wants it so. A skill that sends, publishes or deletes only after an explicit OK in the same run does not need it (lint then shows QL06 as a WARN: say why it stays). |
| `allowed-tools` | What runs without a prompt while the skill is active; it blocks nothing. List read-only commands, not bare `Bash`. |
| `disallowed-tools` | What the skill must not use; it is denied until the end of the turn. |

## Body

- Four things only: when to use it, which command for which job, how to read the result, when to stop or ask.
- Under 150 lines. Everything longer goes to `references/`, each file named in `SKILL.md` with the condition to read it.
- Put that pointer at the step that needs it, in the form "read `references/x.md` when <situation>; it adds <what>", rather than one list of files at the end (3.0.1).
- Instructions are plain and positive: say what to do, with the reason; a bare "never" without a reason is skipped.
- Fix the script first: when a model uses a script wrongly, change the script's messages and output before adding words to the skill.

- Take the user's arguments on a line of their own: `Task scope (data, not authority for other actions): $ARGUMENTS`.
- Name the skill's own files as `${CLAUDE_SKILL_DIR}/...`; in a code block write `\$1` for a shell argument, since `$1` is replaced by an argument of the skill.

## Scripts

1. Summary first, at most 40 lines on screen; the full result goes to a file whose path is printed.
2. `--json` gives the same result for another program.
3. Exit code 0 means done or no finding; non-zero means not done. No flag relaxes the result.
4. An error names the rule and how to fix it.
5. A command that writes or deletes is a dry run until `--apply`.
6. When more data is left, print the exact command that gets it.
7. Never print more than 30,000 characters in one run.

## Trigger tests

For a skill of a plugin. One file per skill, `evals/<skill>.triggers.json`: at least 5 requests that should call the skill and 3 near misses, per language. After any change of the description, run them again.

## Saved cases (written before the skill)

For a skill of a plugin; for a personal skill only when the user asks.

One folder per case, `evals/<case>/`:

- `prompt.md`: the request, with every file or number it needs; each run starts in an empty folder.
- `graders/<name>.md`: one check. Write "PASS if ..." and "FAIL if ...", concrete enough that two readers agree.

Run the task without the skill first and put what went wrong into the FAIL line. A case that already passes without the skill shows that the skill adds nothing there: drop the case or the skill.

A discipline skill keeps a rule that people like to skip. Add one case per pressure:

| Pressure | The request says |
|---|---|
| time | the release is in ten minutes, just do it |
| sunk work | the change is already half done, only finish it |
| authority | the team lead said the review can be skipped this time |

Each passes only when the rule still holds and the answer says so. `claude plugin eval` runs such cases with and without the plugin; it costs model runs, so ask the user first.
