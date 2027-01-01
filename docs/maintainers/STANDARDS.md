# Standards

In this page `qdev <command>` is short for `cargo run --release --manifest-path rust/Cargo.toml -p qdev -- <command>`.

## Naming

- Skill names follow the rule that `qdev frontmatter-check` enforces; copy the pattern of the existing plugins (for example the `q-design` plugin has the skill `web`, called as `/q-design:web`). A new pattern needs the owner.
- The plugin name comes from `plugin.json`; use it everywhere.
- File names say what and which module at a glance.

## README: two parts

| File | Language |
|---|---|
| `README.md` | Vietnamese |
| `README.en.md` | English |

Same sections in both, with the same number of headings, figures and tables. The first line of each links to the other. Change both files together.

Every plugin README follows `tools/templates/readme/` and has at least the sections 🪪 plugin card, ✅ check that it works and 🔬 how it works inside. A figure is drawn from a spec with `q design diagram` or `q design chart`; the spec (`.json` or `.csv`) sits next to the image under the same name. A plugin README links only to files inside its own plugin (`docs/`, skill READMEs), since a plugin zip has no `docs/` of the repository root.

### README size

`qdev readme-check` (part of `qdev check`) checks the limits; the numbers are in `tools/budget.json`, key `readme`.

| File | Limit | Level |
|---|---|---|
| `README.md`, `README.en.md` at the root | 12,288 bytes (12 KB) each | `readme.level.size` |
| `plugins/<name>/README.md`, `README.en.md` | 12,288 bytes each | `readme.level.size` |
| Skill README, `docs/guide/` page | 16,384 bytes (16 KB) each | `readme.level.skill_size` (stays a warning with `--release`) |
| Summary section (⏱️) of the root README | 600 words | warning |
| Each SVG figure | 12 KB | warning |

`readme.level` sets each check to `warn` or `error`; a check becomes `error` once the READMEs it covers follow the template. `qdev check --release` makes every README check an error except the skill README size. Over the limit: move detail to a linked page; do not delete content.

### Icon set

1. One meaning per icon in the whole repository; an icon always comes with words.
2. Icons stand only in section headings, the first column of a table and the plugin card; never inside a sentence.
3. At most one icon per heading.
4. An icon in a heading changes its anchor on GitHub: check every internal link to that heading after adding one.

| Group | Icon | Meaning |
|---|---|---|
| Plugin | 📚 | `q-kb` |
| Plugin | 🔄 | `q-flow` |
| Plugin | ✍️ | `q-write` |
| Plugin | 🎨 | `q-design` |
| Plugin | 🔍 | `q-review` |
| Plugin | 🛠️ | `q-code` |
| How it is called | ⚡ | Skill runs by itself when the task matches |
| How it is called | ⌨️ | Runs only when typed |
| Component | 🪝 | Hook |
| Component | 📜 | Script |
| Component | ⚙️ | Configuration |
| Component | 🩺 | doctor |
| Section | ⏱️ | Quick read, summary |
| Section | 🧭 | Choosing a plugin, the way through |
| Section | 🪪 | Plugin card |
| Section | 🧩 | List of plugins |
| Section | 🧱 | Components of a plugin |
| Section | 🔬 | How it works inside |
| Section | 📦 | Install |
| Section | ✅ | Check that it works, passed |
| Section | 📏 | Context cost |
| Section | 🔒 | Safety |
| Section | ⚠️ | Known limits |

The same list is `readme.icons` in `tools/budget.json`; keep the two equal. A heading icon outside the set is reported by `qdev readme-check`. A new icon needs the owner and goes into both places.

## Skill frontmatter

- `description` has three parts: `VI | EN | JA`. The JA part may be left out when the description would pass the character cap of its skill (for example 220 characters for a new skill); then it has two parts, `VI | EN`.
- Target 500 characters, hard cap 600. `qdev frontmatter-check` enforces it.
- Say what the skill does and when to use it; no marketing words.

### Writing a description

- State a fact and name the tool; do not give an order.
- Say when to use the skill, not how it works. Never summarise the steps: an agent that reads a summary of the procedure follows the summary instead of reading the skill.
- Every description has a "when" clause ("use when …"), with the same content in the VI and the EN part.
- Main key words first, in each language part.
- One sentence that excludes the task most easily confused with this skill ("Not for …").
- A skill only the user calls (`disable-model-invocation: true`) still has a description for the `/` menu, but Claude Code does not load it into the session. Keep it short; it does not count in the always-on budget.

### Writing a reminder line

The lines that the router prints follow three rules:

- State a fact and name the tool; do not give an order.
- For a typed-only skill, name the command Claude can run, or say the user can type it.
- One line, at most 200 characters.

## Token budget

`tools/budget.json` sets the budget; `qdev budget-check` checks it (part of `qdev check`) and prints the current numbers. Over budget: shorten the text. Raising the budget needs the owner.

- Always-on descriptions: at most 5,200 characters for the whole bundle, 1,800 per plugin. Only skills the model may call count; a skill with `disable-model-invocation: true` is left out, because Claude Code does not load its description.
- Always-on rules (blocks for `CLAUDE.md`): at most 1,600 characters for the whole bundle.
- Why there is a limit, from the Claude Code documentation (page `skills`, read 2026-12-22):
  - The platform lists skill descriptions within 1% of the context window (setting `skillListingBudgetFraction`).
  - `description` + `when_to_use` of one skill is cut at 1,536 characters.
  - Over the budget, the platform drops whole descriptions, least-used skills first.
  - 5,200 is the kit's own cap: it leaves room for the user's other plugins.
- Size of the bundle: at most 14 plugins and 73 skills (`size` in `budget.json`, manual skills included). At the cap, a new skill replaces or merges an existing one.

## The tier of a skill

Every `SKILL.md` says in its frontmatter how the skill opens. `qdev skill-table` (part of `qdev check`) checks it.

| `metadata.tier` | Who opens it | Use it for | Needs |
|---|---|---|---|
| `listed` (tier 1) | Claude, from the description | Work that the request itself names: write, translate, review, draw, change code | Room in the 5,200 characters above |
| `signal` (tier 2) | The router, when a file or a word fits | Rule sets of one language or framework; a way of working that a few words of the user name | `disable-model-invocation: true`, `metadata.signals`, a body of at most 8,000 characters |
| `typed` (tier 3) | Only the user | Work with side effects, rare work | `disable-model-invocation: true` |

Every skill has trigger cases in Vietnamese, English and Japanese (`evals/<skill>.triggers.json`).

A `signal` skill lists what the router looks for, one per line. `qdev skill-table --write` makes the table of the router from these lines, so a new skill is a new folder and no table is edited by hand:

```yaml
metadata:
  tier: signal
  rules: "PY-ASYNC-02 PY-CORE-12"
  signals: |
    name Python
    file .py
    for .py
    root manage.py
    text requirements*.txt ^\s*flask(?![\w-])
    json package.json dependencies,devDependencies react vue !expo
```

| Line | Fits when |
|---|---|
| `name <text>` | (Required) what a reminder line calls the file |
| `file <names>` | The file at hand has this extension (`.py`, in lower case), name (`Dockerfile`, `.dockerignore`) or pattern (`docker-compose*.yml`) |
| `edit <names>` | The same names, but only when the file is the work: named in the prompt, or written by an edit tool. A file that is only read, or that a command runs, does not count. For kinds that stand in every repository (`.sh`) |
| `for <names>` | Nothing by itself: the next `root`, `json`, `text`, `holds` and `dir` lines count only for these files at hand |
| `dir <names>` | A folder on the path of the file at hand has this name; above every `for` line it counts for all files. Folders in a row: `.github/workflows` |
| `root <names>` | The project root holds one of these files |
| `json <file> <key,key> <package> … !<package>` | The JSON file lists one of the packages under one of the keys, and none of those with `!` |
| `text <file> <pattern>` | The file matches the regular expression (no case, `^` at each line) |
| `holds <pattern>` | The file at hand itself matches (needs a `for` line above; files up to 1 MiB). For a library that a project has but few files use |
| `none <file> <pattern>` | Nothing by itself: the next `root`, `json` and `text` lines, up to the next `for`, do not count when a file of the root matches |
| `words <word>; <word>` | The message of the user holds one of these words |
| `not <phrase>; <phrase>` | Nothing by itself: these phrases are taken out of the message before the words are looked for, so "add a test user" does not hold "add a test". `not /<pattern>/`: one regular expression per line, for refusals and other meanings that take many forms |

Two skills never claim the same file, folder or word. When several fit a file, the order is words, what the file holds, project rules, folder, file name or pattern (`*.blade.php`), extension (`.php`); inside one kind by plugin and skill name. `rules` (optional) names rules of `shared/rules/<skill>.rules.tsv` that go along with the body; their sentences count in the 8,000 characters. A rule that needs a version above the floor of its language (`FLOORS` in `skill_table.rs`) is shown with it: `PY-CORE-01 (3.10+)`.

A rule that must hold while code is written stands in the body of a `signal` skill, not only in `references/`: measured on 2026-12-24, Claude rarely opened a reference file on its own.

### Base version

Text about a language or framework gets old without anybody touching it. Every skill of `q-lang` and `q-stack` therefore has two more keys (other skills may have them); `qdev skill-table` checks their form:

```yaml
metadata:
  baseline: "postgresql 15, mysql 8.4"
  upstream-docs: "https://www.postgresql.org/docs/release/ https://dev.mysql.com/doc/relnotes/mysql/8.4/en/"
```

- `baseline`: the oldest version the skill is written for, with the product and version names of endoflife.date; `none` when the product has no calendar there. Do not start with a version that ends within 90 days.
- `upstream-docs`: the pages where the makers write what changed.

`qdev baseline` asks endoflife.date and lists the skills whose base version has ended or ends within 90 days. The owner agreed on 2026-12-24 to one automatic network call: the weekly workflow `.github/workflows/baseline.yml`, which keeps one issue up to date. Nothing else calls the command: it is not part of `qdev check` and never runs in a hook. For a listed skill: read what changed, correct the text, then set `baseline` to the next version.

## Reference files

A skill with three or more files in `references/` says in a Markdown table of its `SKILL.md` when each one is opened. `qdev refs-check` looks for every file (and every folder directly in `references/`) by its full name in a table row; licence texts need no row.

- A table that already lists modes or tasks takes the file in its row. Without such a table, add `## Reference files` with the columns `| When | Read |` after the steps.
- The "when" is a condition that can be seen in the task ("target Rust", "output in Japanese"), not the subject of the file.
- One file for each language or variant: one row, or one row that says "only the file of ...".

## Accepting a new skill

A new skill is added only when all four hold:

1. The task came up at least 3 times, or a mistake was seen that the skill prevents.
2. A mode of an existing skill cannot do it.
3. The repeated part is already a `q` command (see "Command contract"); the skill only chooses, decides and says when to stop.
4. It has trigger cases (`evals/<skill>.triggers.json`): first run the cases without the skill and note what goes wrong, then write the skill against those notes.

## Command contract

Work that a machine can decide is a command of `q`, in the crate of its plugin under `rust/crates/`. A plugin ships no script of its own. A `SKILL.md` calls the command by name (`q <group> <command>`). Every new command follows these seven points:

1. Summary first: by default at most 40 lines (about 4 KB) on screen; the full result goes to a file whose path is printed.
2. `--json` gives the same result in machine-readable form.
3. Exit code 0 means done or no finding, non-zero means not done. "Done" is decided by the exit code; no flag relaxes the result for an agent.
4. An error names the rule that applies and how to fix it.
5. A command that writes or deletes runs as a dry run by default and writes only with `--apply` (or offers `--dry-run`).
6. When more data is left, print the exact command that gets it.
7. Never print more than 30,000 characters in one run (Claude Code cuts command output there).

Rust rules: no `unsafe` (forbidden in the workspace), no clippy warning, a test for every rule, a new crate only with the owner's agreement.

### Fix the command first

When an agent uses a command wrongly, change the command's messages or output first. Add words to `SKILL.md` only for a judgement the command cannot state itself. `SKILL.md` keeps four things: when to use the skill, which command for which job, how to read the result, when to stop or ask.

## Templates

New plugin, skill or README: start from `tools/templates/` (`SKILL.md`, `readme/`).

## Generated files: never edit by hand

| File | How to regenerate |
|---|---|
| `plugins/<name>/MANIFEST.json` | `qdev build-manifest --write` |
| `rust/crates/qhook/src/data/auto.skills.json` | `qdev skill-table --write`, from `metadata.signals` of each `SKILL.md` |
| `rust/crates/qflow/src/data/skills.json` | the same command, from `metadata.tier`: run it after a skill is added, renamed or removed |
| Files made from the rule packs in `shared/rules/` | `qdev rules-pack --write` |
| Figures `docs/img/<name>.svg` and the diagram blocks in a page | `q design diagram <spec>.json --out <file>.svg` (or `.mmd`), from the spec next to the image |

Change the source, regenerate, then run the check. `qdev check` fails when a manifest or a rule pack file is stale.

`plugins/q-core/bin/` is not a repository file: the start program builds it on the user's machine. It never goes into git.

## Hooks

Only `q-core` registers hooks, in `plugins/q-core/hooks/hooks.json`. The other plugins have none; the router reads which of them are on.

- A hook command is one line that `sh` and PowerShell both understand. It starts the program from `bin/` and does nothing when the program is missing.
- `SessionStart` first runs `boot/q-boot.sh` or `boot/q-boot.ps1`, which installs the program when it is missing or old.
- A hook exits 0. The one exception is `q hook flow-clearguard`, which may block the tool that clears a session, and only when the project turned it on. Another blocking hook needs the owner.
- No network call, with one exception: the start program downloads the program file of its own version and checks the SHA-256. After that no hook uses the network.
- `plugins/q-core/boot/hooks.json` and `hooks/hooks.json` are equal: change both.

A reminder line that a hook prints:

- State a fact and name the tool; do not give an order.
- For a typed-only skill, name the command Claude can run, or say the user can type it.
- One line, at most 200 characters.
- Name a skill only for words that leave no doubt; a request about code or a check gets no line. Rules: `keywords` in `auto.rules.json`, in the order they are tried.

Item `skill-hint` is no reminder: it prints the whole body of a `signal` skill, at most 9,500 characters with its first line (Claude Code takes 10,000 from a hook). `router/skills.rs` says when; the text comes from the folder of the installed plugin.

## Command permissions

A skill that runs commands lists them in `allowed-tools` in its frontmatter. Read-only commands only. Anything that writes, deletes or reaches the network needs the owner's agreement.

## Languages (i18n)

- Fixed lines live in the JSON tables `rust/crates/<crate>/src/data/` (`vi.json`, `en.json` and, where it exists, `ja.json`); the Vietnamese and English tables must have every key.
- Fallback order: Vietnamese → English → Japanese.
- Changing the default language needs the owner.

## Other rules

- No symlinks.
- Examples and test data use neutral subjects (orders, inventory) and `example.com`.
- No external dependency without the owner's agreement.
