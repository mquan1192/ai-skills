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
| `description` | What the skill does and when to use it. Main key words first. One sentence that excludes the task most easily confused with it. Never summarise the steps: a model that reads a summary of the procedure follows the summary and skips the skill. |
| `argument-hint` | Shows what to type after the command. |
| `disable-model-invocation: true` | Only the user can call it. Use for side effects (publish, delete, send, install). |
| `allowed-tools` | List commands, not bare `Bash`. |

## Body

- Four things only: when to use it, which command for which job, how to read the result, when to stop or ask.
- Under 150 lines. Everything longer goes to `references/`, each file named in `SKILL.md` with the condition to read it.
- Put that pointer at the step that needs it, in the form "read `references/x.md` when <situation>; it adds <what>", rather than one list of files at the end (3.0.1).
- Instructions are plain and positive: say what to do, with the reason; a bare "never" without a reason is skipped.
- Fix the script first: when a model uses a script wrongly, change the script's messages and output before adding words to the skill.

## Scripts

1. Summary first, at most 40 lines on screen; the full result goes to a file whose path is printed.
2. `--json` gives the same result for another program.
3. Exit code 0 means done or no finding; non-zero means not done. No flag relaxes the result.
4. An error names the rule and how to fix it.
5. A command that writes or deletes is a dry run until `--apply`.
6. When more data is left, print the exact command that gets it.
7. Never print more than 30,000 characters in one run.

## Trigger tests

One file per skill, `evals/<skill>.triggers.json`: at least 5 requests that should call the skill and 3 near misses, per language. Write the cases first, run them without the skill and note what goes wrong, then write the skill. After any change of the description, run them again.
