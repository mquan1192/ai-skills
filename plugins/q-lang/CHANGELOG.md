# Changelog — lang

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- First release of the plugin. It is off by default.
- Nine typed skills: `python`, `typescript` (covers JavaScript), `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig`. One frame: goal, "Before you start", rules and examples, check order, working rules, report, boundaries. The check order names the commands that report success without checking anything.
- A rule pack for each language, 205 rules in all, with scan patterns: `q code rules <language>` and `q code lang-scan --lang <language>`. The program `q` comes with `q-core`; the skills say what to do without it.
- `references/<language>-pitfalls.md` for eight languages: ten wrong / right pairs each, every pair compiled or run on 2026-12-22 (versions in the README). `sql` also has `sql-dialects.md`: differences between PostgreSQL, MySQL, MariaDB, SQLite, SQL Server and Oracle, and safe schema change.
- Trigger cases in `evals/`, 24 for each skill in Vietnamese, English and Japanese.

### Not in this release
- `zig` is **beta**, the only one of the nine: the language is below 1.0. It has a table of renamed APIs, compiled with 0.17.1, and no pitfalls file.
- Nothing was run on Windows, macOS or an Apple platform; SQL Server and Oracle come from documentation only.
- The trigger cases were not scored with a model.
- Framework rules (React, Spring, Laravel, ASP.NET Core, Compose, SwiftUI) are in `q-stack`.
