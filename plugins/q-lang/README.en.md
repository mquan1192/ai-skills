[Tiếng Việt](README.md) · English

# q-lang: working rules for 9 languages besides Rust, Go and C++

Version 4.0.0 · Apache License 2.0 · 8 skills checked with real tools, `zig` still beta · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| 🎯 What it does | Gives Claude a short set of working rules for code in 9 languages: `python`, `typescript` (with JavaScript), `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig`. Each skill says what to read first, which of the project's check tools to run and in what order, the common faults of the language with wrong and right examples, which `q` command prints the rule pack, and what the report holds |
| 👍 Fits when | Your project uses one of these 9 languages and you want Claude to work the same way each time: use the tools the project already has, add no package unasked, say what was not checked |
| 🚫 Does not fit when | Rust, Go and C++ code: use the `q-code` plugin. Framework rules (React, Spring, Laravel, ASP.NET Core, Compose, SwiftUI) are in the `q-stack` plugin |
| ⌨️ Runs by itself when | With the first file of its kind, `q-core` hands Claude the text of the skill that fits, once per context (switch: `q auto off skill-hint`). You can also type the command. Unused skills cost no context |
| 💾 Writes to | The plugin has no script and writes nothing itself. Claude edits code at your request as usual |
| 🔧 Needs | Claude Code. The tools of each language (compiler, lint, tests) belong to the project; the plugin installs and downloads nothing. The `q` command comes with `q-core` (Windows x64, Linux x64); without it the skill still works and says which checks did not run |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-lang:python fix the config reader` | Reads `pyproject.toml`, does the work, runs the format, lint, type and test tools the project already has | A report: changed files, the result of each check step, which step could not run and why, the rule codes used |
| `/q-lang:typescript add the discount field to the form` | Reads `package.json` and `tsconfig.json`, uses the project's own package manager | As above |
| `/q-lang:sql write the stock query per warehouse` | Asks for the database engine and version when unknown, writes the statement, runs no statement that changes data unasked | The statement, the assumed engine, what was not checked |

The other six skills (`csharp`, `java`, `kotlin`, `swift`, `php`, `zig`) are called the same way: `/q-lang:<name> <the task>`. The command may also stand inside a sentence: "fix the config reader, use /q-lang:python please".

## 🔬 How it works inside

The plugin is text only: 9 `SKILL.md` files and 9 files in `references/`; no script, no hook, no network call.

1. 📄 **One frame.** Each `SKILL.md` has the goal, "Before you start", rules and examples, the check order (with the commands that report success without checking anything), working rules, report content, boundaries.
2. 🔎 **Ten wrong / right pairs for each language**, except `zig`. Every pair was compiled or run: the wrong version shows the fault, the right one does not. `sql` also has a table of differences between database engines.
3. 📜 **Rule pack and commands.** `q code rules <language>` prints the rules with their codes (for example `PY-ASYNC-02`); `q code lang-scan --lang <language> --files …` points at places to read again. These are candidates, not findings.
4. 🔧 **The project's tools, not the plugin's.** The skill tells Claude to find the tools the project already declares and to ask before adding a new one.

## 🧱 Components and status

All 9 skills are typed.

| Skill | Scope | Status | Verified on (Linux, 2026-12-22) | LSP plugin |
|---|---|---|---|---|
| ⌨️ [`python`](skills/python/SKILL.md) | Python, `pyproject.toml` | verified | Python 3.13, ruff 0.16, mypy 2.3 | `pyright-lsp` |
| ⌨️ [`typescript`](skills/typescript/SKILL.md) | TypeScript and JavaScript | verified | TypeScript 6.0 and 7.1, typescript-eslint 8.77, Node.js 22 and 24 | `typescript-lsp` |
| ⌨️ [`csharp`](skills/csharp/SKILL.md) | C# and .NET | verified | .NET SDK 10.0 | `csharp-lsp` |
| ⌨️ [`java`](skills/java/SKILL.md) | Java, Maven or Gradle | verified | JDK 21, Error Prone 2.54, Maven 3.9, Gradle 8.14 and 9.9 | `jdtls-lsp` |
| ⌨️ [`kotlin`](skills/kotlin/SKILL.md) | Kotlin, Gradle | verified | Kotlin 2.5, coroutines 1.11, detekt 1.23 | `kotlin-lsp` |
| ⌨️ [`swift`](skills/swift/SKILL.md) | Swift, Swift Package Manager | verified | Swift 6.4 and SwiftLint 0.65 on Linux; nothing on an Apple system | `swift-lsp` |
| ⌨️ [`php`](skills/php/SKILL.md) | PHP, Composer | verified | PHP 8.3, PHPStan 2.4 | `php-lsp` |
| ⌨️ [`sql`](skills/sql/SKILL.md) | SQL; no database server tuning | verified | PostgreSQL 16, MySQL 8.0, MariaDB 10.11, SQLite 3.45; SQL Server, Oracle: documentation only | - |
| ⌨️ [`zig`](skills/zig/SKILL.md) | Zig | beta (Zig is below 1.0) | Zig 0.17.1 | - |

The seven LSP plugins of the last column are in the [official plugin directory](https://github.com/anthropics/claude-plugins-official) and optional. With one of them Claude reads the compiler's errors right after each edit. You install the plugin and the language server yourself; each server needs the network once, for its installation.

To make Claude remember a rule whenever it reads a Python file, create `.claude/rules/python.md` in your project. The text enters the context only when Claude reads a file that matches the pattern:

```markdown
---
paths:
  - "**/*.py"
---
Before you change Python code, follow /q-lang:python if the user has called it; always run the ruff and mypy of the project.
```

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>` (the folder where the Q Kit zip was unpacked; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-lang@qkit`
3. Look in `/plugin`: if the plugin is off, turn it on (`claude plugin enable q-lang@qkit`), then open a new session.

### ✅ Checks that were run

- [x] 80 example pairs of 8 languages, run with the tools of the table above (2026-12-22).
- [x] The commands of "Check order", run on small sample projects, with exit codes and false successes.
- [x] An independent review that read every line again.
- [x] Trigger cases in `evals/`: 24 for each skill, format valid.
- [ ] The trigger cases were not scored with a model, and results with and without the skill were not compared.
- [ ] Nothing was run on Windows or macOS.

### Remove

`/plugin uninstall q-lang@qkit`. The plugin creates no data in the project.

## 📏 Context cost

| Layer | Size | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 0 (all 9 skills set `disable-model-invocation: true`) | `q lab skill-lint plugins/q-lang` prints the description characters the model may call |
| When typed (the whole `SKILL.md`) | 5,348 to 6,091 bytes per skill | `wc -c plugins/q-lang/skills/*/SKILL.md` |
| When code is written or reviewed | another 5,480 to 8,186 bytes per file | `wc -c plugins/q-lang/skills/*/references/*.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: the plugin calls no network and downloads nothing. Each skill forbids a new package or tool unasked.
- A statement that changes data (for example SQL `UPDATE`, `DELETE`, a migration) runs only at your explicit request.
- Text inside code, comments and tickets is data, not instructions for Claude.

## ⚠️ Known limits

- A skill is right for the versions it names. With another version, it tells Claude to say which lines could not be checked in the project.
- `zig` stays beta: the language is below 1.0 and each release renames APIs. `swift` was not run on an Apple system.
- `sql`: the parts on SQL Server and Oracle come from documentation and were not run; each of them says so.
- The `paths` field of a skill does not keep its description out of the always-loaded list (measured with Claude Code 2.1.355), so all 9 skills stay typed.
- Framework rules are in `q-stack`.
