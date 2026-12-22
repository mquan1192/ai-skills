# Evals and smoke tests

Three checks of the plugins that need more than a unit test:

| Check | Files | Tool | Needs Claude |
|---|---|---|---|
| Trigger tests: does Claude call the right skill for a request, in Vietnamese, English and Japanese? | `plugins/<plugin>/evals/<skill>.triggers.json` | `qdev evals trigger` | `run` only |
| Smoke test of 7 plugin sets (made of `q-design`, `q-write`, `q-kb`, `q-flow`) in a new empty project (frame S-0) | `plugins/<plugin>/tests/smoke/smoke.json`, `smoke-configs.json` | `qdev evals smoke-run` | Claude steps only (printed, run by a person) |
| Always-loaded context of a plugin set: skill descriptions, rules, hook output | (reads the plugins) | `qdev evals preload-measure` | No |

`qdev check` runs the offline part through `rust/crates/qdev/tests/evals.rs`: the trigger test files are valid, the 7
sets are defined, the three commands work on the sample plugin, and the smoke test of the 7 sets passes with the `q` of
the same build. Batch runs with Claude are never part of `qdev check`: they spend tokens and are started by hand, with
the owner's agreement.

## Trigger test files

One file per skill, `plugins/<plugin>/evals/<skill>.triggers.json`:

```json
{
  "plugin": "q-design",
  "skill": "web",
  "invocation": "model",
  "cases": [
    {"id": "web-vi-t01", "lang": "vi", "should_trigger": true, "query": "..."},
    {"id": "web-en-n01", "lang": "en", "should_trigger": false, "near": "print", "query": "..."}
  ]
}
```

- `invocation`: `model` (Claude may call the skill on its own) or `manual` (`disable-model-invocation: true`
  in SKILL.md; the skill is only called with its slash command). It must match SKILL.md.
- `id`: `<skill>-<lang>-<letter><two digits>`; `t` = should trigger, `n` = should not, `o` = on-topic case of a
  manual skill (`"on_topic": true`, `should_trigger` false: Claude must not call it even when the request is
  exactly its job).
- `near` (cases that should not trigger): the skill the request is close to, or `none`.
- At least, per language: model skill 5 `t` + 3 `n`; manual skill 5 `o` + 3 `n`. `validate` prints the numbers of each skill.
- Queries are written like real requests, with generic examples (SampleApp, a todo app). No slash command,
  no `plugin:skill` name, no real company, product or person name, no machine path or host. Vietnamese with
  diacritics; Japanese in natural workplace style, not translated from the other languages.
- Every skill of every plugin has a file; `validate` reports a missing one.

```
qdev evals trigger validate
```

## Running the trigger tests (spends tokens)

1. Machine: Claude Code signed in, `claude` on PATH, git. Personal skills in the Claude config folder compete
   with the plugins; `run` prints how many there are. Use an account or config folder without them when the
   result must be clean.
2. Cost first, nothing runs:
   ```
   qdev evals trigger plan
   ```
   On 2026-12-22: 1,823 cases of 66 skills x 3 runs = 5,469 runs of `claude -p ... --max-turns 1`, about 137 million
   input tokens. That is an estimate (default 25,000 per run); measure one run and pass `--tokens-per-run`. A run loads
   only the plugins of one set (`--config`, default `all` = the 4 plugins above). The skills of the other plugins are not
   in any set: use `--plugin` to leave them out.
3. One plugin or one language first:
   ```
   qdev evals trigger run --yes --plugin q-kb --lang ja --runs 1 --out <outside the repo>/kb-ja.jsonl
   ```
4. Full run, then the summary again from the file:
   ```
   qdev evals trigger run --yes --out <outside the repo>/triggers.jsonl
   qdev evals trigger score <outside the repo>/triggers.jsonl --min-pass 0.8
   ```
5. Interrupted, or `score` reports invalid runs: the same `run` command with `--resume`. Cases already complete
   are kept; the others run again. Without `--resume` an existing results file is never overwritten.

Each run starts in a new empty folder (`git init`), so no project file is loaded. The results file has one
JSON line per case, written as soon as the case is done. A run is valid when the stream ends with a `result`
event that is not an error (the stop after `--max-turns 1` is valid); a timeout, a missing login, a rate
limit or a crash is an invalid run, shown as `!`, never counted as "not triggered", and `score` fails while
there is one. A run "triggered" when the stream contains a `Skill` tool call with `<plugin>:<skill>` (a bare
skill name is not counted: it can be a personal skill with the same name); a case passes when its rate over
the valid runs is >= 0.5 (should trigger) or < 0.5 (should not). `score` lists failed cases, the pass rate per skill and
language, and the other skills that were called (for example `q-kb:search` called for a `q-kb:index` request).
Other plugin sets: `--config <name>` from `smoke-configs.json`.

## Smoke test of the 7 sets

Sets (`smoke-configs.json`): `design`, `writing-style`, `kb`, `flow` (one plugin each), `all` (the four),
`flow+writing-style`, `flow+kb`. The names are those of 2.x; the plugins in them are `q-design`, `q-write`, `q-kb`, `q-flow`.

Offline steps, no Claude. The installer is `q setup plugin <name>` with `--source <this repository>`, so build `q` first
(`cd rust && cargo build --locked -p q`, with `--release` when `qdev` is a release build). It is looked for next to
`qdev`; `--q <path>` names another one:

```
qdev evals smoke-run --all --solo-terms <word list outside the repo>
```

| Step | Check |
|---|---|
| S0-1 | New empty folder in the system temp folder, never inside the repository |
| S0-2 | `git init` |
| S0-3 | Each plugin with `setup` in its `smoke.json`: a dry run of the installer adds, removes and changes no file (names and SHA-256 compared); `--apply` exits 0 |
| S0-5 | No solo-mode word in a file name, or in a text file (`.md .txt .json .yml .yaml .toml`, UTF-8 or UTF-16) of the project; scripts are code and are not scanned; a text file that cannot be read is named for a check by hand. The words are kept outside the repository (`--solo-terms` or `AI_SKILLS_SOLO_TERMS`); hits print `term#n` |
| S0-6 | No skill name twice in the set |
| PRE | `qdev evals preload-measure` on the set, hooks run in the project |
| S0-7 | `--uninstall --apply` in reverse order; only `.git`, the installers' `backup/` folders and the paths of `keep_after_uninstall` are left (not run with `--keep-installed`) |

Claude steps (S0-4 and the plugin checks of each `smoke.json`) need an INSTALLED project. For each set:

```
qdev evals smoke-run --config <set> --solo-terms <word list outside the repo> --keep-installed
```

This runs the offline steps up to PRE, stops before S0-7, creates the files the checks list (`files` in
`smoke.json`) and prints the Claude commands, each starting with `cd "<project folder>" &&`. Run them one by
one and compare with `expect`. A settings file of a check (a dot file such as `.qkit.json`) changes the
other steps, so it is not created: the command shows its content; create it just before that step and remove
it after. `--keep` keeps the project after S0-7 (uninstalled) and is not for the Claude steps.
`--all --print-claude` lists the 41 commands of the 7 sets without running anything.

## Always-loaded context

```
qdev evals preload-measure --config all
```

Counts the descriptions of model-invoked skills, the rule files (`budget.json` `rules.files`) and the text
each SessionStart / UserPromptSubmit hook adds in a neutral case, a probe case and a repeat in the same
session. Since 4.0 the hooks are those of q-core, for every plugin; they need its `bin/`, which is built at run time,
and are silent without it. A plugin without hooks of its own gets a `[SKIP]` line for the `hook_probes` in its
`smoke.json`. Limits: `budget.json` `always_on_all`; SessionStart one line of at most 200 characters;
UserPromptSubmit at most 160 characters and nothing for a neutral prompt or a repeat.
`qdev budget-check` and `qdev evals preload-measure` count only the skills Claude may call and list the descriptions of
manual skills apart. What Claude Code really loads is measured with `/context`:

1. New empty folder, `claude` without plugins: type `/context`, note the "Skills" and "Memory files" lines.
2. Same folder, `claude` with `--plugin-dir <repo>/plugins/<p>` for `q-core` and each plugin of the set: `/context` again.
3. Ask one unrelated question ("What is 2 + 2?"), then `/context` a third time (hook output included).
4. Write the three readings in the plugin README, section "Context cost".
