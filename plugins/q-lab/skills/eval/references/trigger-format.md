# Trigger test file

One file per skill: `PLUGIN/evals/<skill>.triggers.json`.

```json
{
  "plugin": "demo",
  "skill": "invoice-check",
  "invocation": "model",
  "cases": [
    {"id": "invoice-check-en-t01", "lang": "en", "should_trigger": true, "query": "..."},
    {"id": "invoice-check-en-n01", "lang": "en", "should_trigger": false, "near": "none", "query": "..."}
  ]
}
```

| Field | Rule |
|---|---|
| `plugin` | Equals `name` in `.claude-plugin/plugin.json`. |
| `skill` | The folder name of the skill; the file is `<skill>.triggers.json`. |
| `invocation` | `model` or `manual`; it must match `disable-model-invocation` in `SKILL.md`. |
| `id` | `<skill>-<lang>-<letter><two digits>`. Letter `t` = should trigger, `n` = should not, `o` = on-topic case of a manual skill. |
| `lang` | `vi`, `en` or `ja`; the query must look like that language (Vietnamese with diacritics). |
| `should_trigger` | `true` only for `t`. A manual skill is never called by the model, so it is `false` for every case. |
| `near` | For `n` cases: the skill the request is close to, or `none`. |
| `on_topic` | `true` for `o` cases: the request is exactly the skill's job, and the model must still not call it. |

## Counts

Per language, `validate` wants at least 5 positive (`t`, or `o` for a manual skill) and 3 `n` cases (`--min-pos`, `--min-neg`, `--langs` change this). Every skill of the plugin has a file.

## Writing the queries

- Realistic: a user in the middle of a job, with a file name, a column, a number, some backstory. "Check this" tests nothing.
- Vary the phrasing: formal, casual, with and without the skill's key words, abbreviations, typos.
- Include cases where the user never names the skill but clearly needs it.
- The valuable `n` cases are near misses: they share key words or topics with the skill but need another tool. "Write a Fibonacci function" is too easy a negative for a document skill.
- Generic subjects (SampleApp, an orders table, `example.com`). No slash command and no `plugin:skill` name in a query. No real company, product or person names, no machine paths.
- Short, simple requests may not call any skill however good the description is: make the cases big enough that the model would gain from consulting a skill.
- No two queries alike; at most 600 characters each.

## Results file

JSON Lines. The first line is a header (tool, version, runs, time); one line per case follows, written as soon as the case is done: `{plugin, skill, id, lang, should_trigger, runs: [{exit, skills, valid, triggered}]}`. A case passes when its trigger rate over the valid runs is at least 0.5 (should trigger) or under 0.5 (should not).
