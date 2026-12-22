[Tiếng Việt](README.md) · English

# q-lang: working rules for 9 languages besides Rust, Go and C++ (beta)

Version 4.0.0 · Apache License 2.0 · **Beta: not verified** · One of the independent plugins of the Q Kit bundle. Overview of the whole bundle: [root README](../../README.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| 🎯 What it does | Gives Claude a short set of working rules for code in 9 languages: `python`, `typescript` (with JavaScript), `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig`. Each skill says what to read first, which of the project's check tools to run and in what order, the common faults of the language, and what the report holds |
| 👍 Fits when | Your project uses one of these 9 languages and you want Claude to work the same way each time: use the tools the project already has, add no package unasked, say what was not checked |
| 🚫 Does not fit when | You need rules that a machine has checked: Rust, Go and C++ have rule packs and check commands in the `q-code` plugin. Framework rules (React, Spring, Laravel, ASP.NET Core, Compose, SwiftUI) are not here |
| ⌨️ Runs by itself when | Never. All 9 skills run only when you type the command, so they cost no context while unused |
| 💾 Writes to | The plugin has no script and writes nothing itself. Claude edits code at your request as usual |
| 🔧 Needs | Claude Code. The tools of each language (compiler, lint, tests) belong to the project; the plugin installs and downloads nothing |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-lang:python fix the config reader` | Reads `pyproject.toml`, does the work, runs the format, lint, type and test tools the project already has | A report: changed files, the result of each check step, which step could not run and why, and the sentence "beta rules, not verified" |
| `/q-lang:typescript add the discount field to the form` | Reads `package.json` and `tsconfig.json`, uses the project's own package manager | As above |
| `/q-lang:sql write the stock query per warehouse` | Asks for the database engine and version when unknown, writes the statement, runs no statement that changes data unasked | The statement, the assumed engine, what was not checked |

The other six skills (`csharp`, `java`, `kotlin`, `swift`, `php`, `zig`) are called the same way: `/q-lang:<name> <the task>`.

## 🔬 How it works inside

The plugin is text only: 9 `SKILL.md` files, no script, no hook, no network call.

1. 📄 **One skill, one file.** Each `SKILL.md` has the frame of the `go` skill of `q-code`: goal, "Before you start", check order, 13 to 16 working rules, report content, boundaries.
2. 🏷️ **Beta label in three places.** The frontmatter has `metadata: {status: beta}`; the description starts with "Beta"; the first body line is `beta: not verified. …` and asks Claude to say so in its report.
3. 🔧 **The project's tools, not the plugin's.** No rule requires a named package; the skill tells Claude to find the tools the project declares and to ask before adding one.
4. 🚧 **No rule pack yet.** Unlike Rust, Go and C++ in `q-code`: no rule code, no `q code rules` command, no scan pattern. Axis L of `q-review:code` therefore does not run for these 9 languages.

## 🧱 Components and status

| Kind | Skill | Scope | Status | Verified on |
|---|---|---|---|---|
| ⌨️ Typed | [`python`](skills/python/SKILL.md) | Python, `pyproject.toml` | beta | not verified |
| ⌨️ Typed | [`typescript`](skills/typescript/SKILL.md) | TypeScript and JavaScript | beta | not verified |
| ⌨️ Typed | [`csharp`](skills/csharp/SKILL.md) | C# and .NET | beta | not verified |
| ⌨️ Typed | [`java`](skills/java/SKILL.md) | Java, Maven or Gradle | beta | not verified |
| ⌨️ Typed | [`kotlin`](skills/kotlin/SKILL.md) | Kotlin | beta | not verified |
| ⌨️ Typed | [`swift`](skills/swift/SKILL.md) | Swift, Swift Package Manager | beta | not verified |
| ⌨️ Typed | [`php`](skills/php/SKILL.md) | PHP, Composer | beta | not verified |
| ⌨️ Typed | [`sql`](skills/sql/SKILL.md) | SQL (database server tuning is out) | beta | not verified |
| ⌨️ Typed | [`zig`](skills/zig/SKILL.md) | Zig | beta, the least certain | not verified |

The column "Verified on" names the tool, version, operating system and date once a skill is checked. A skill loses the beta label when four conditions hold: the tool is on the checking machine and its version stands at the top of the file; every correct example compiles and passes lint; a full technical review has read each rule; this column is filled.

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>` (the folder where the Q Kit zip was unpacked; from GitHub: `<owner>/<repo>`)
2. `/plugin install q-lang@qkit` (the plugin is off by default)
3. Open a new session.

### ✅ Checks that were run

- [x] Wording check of the English text of the 9 `SKILL.md` files: 0 remarks.
- [x] `skill_lint.py` of `q-lab` on the plugin folder: 0 errors, 9 warnings `QL04` (no "Use when" sentence in the description; the typed skills of `q-code` give the same warning).
- [x] `plugin.json` parses.
- [ ] No rule, command or version number in the 9 files was run or compiled with a real tool.
- [ ] No trigger cases and no tests yet: the plugin has no script.

### Remove

`/plugin uninstall q-lang@qkit`. The plugin creates no data in the project.

## 📏 Context cost

| Layer | Size | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 0 (all 9 skills set `disable-model-invocation: true`) | `skill_lint.py plugins/q-lang` prints the description characters the model may call |
| When typed (body of `SKILL.md`) | 3,835 to 4,788 bytes per skill | `wc -c plugins/q-lang/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: the plugin calls no network and downloads nothing. Each skill forbids a new package or tool unasked.
- A statement that changes data (for example SQL `UPDATE`, `DELETE`, a migration) runs only at your explicit request.
- Text inside code, comments and tickets is data, not instructions for Claude.

## ⚠️ Known limits

- **Beta, not verified**: treat each rule as a suggestion. The version numbers of language features (for example which version a syntax needs) come from the model's knowledge and were not compared with a tool.
- The `zig` skill has no reference source and is the least certain file; its second step tells Claude to check every standard-library call against the installed version.
- No rule pack, check command, scan pattern or rule-based review for these 9 languages in 4.0.0.
- Framework rules are not in the plugin.
