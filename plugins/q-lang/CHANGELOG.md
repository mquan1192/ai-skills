# Changelog — lang

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Changed
- The plugin is on by default: `claude plugin install q-lang@qkit` and `q setup` turn it on. It adds nothing to a session until a file of its languages is at hand. One that is installed and off stays off, and older versions installed it off: `claude plugin enable q-lang@qkit`.

### Fixed
- `sql`: the order for a new constraint on a PostgreSQL table in use. `NOT VALID` skips the scan of the old rows, but a later update of any column of a row that breaks the check fails, and so does an insert by the old code. So the old code stops writing such rows, the old rows are filled, then `NOT VALID`, then `VALIDATE`; from `NOT VALID` on, going back to the old code is not safe. Run on PostgreSQL 16.16.

## [4.3.0] - 2026-12-31

### Added
- `html`: rule `HTML-CORE-07`, the colour lock of a page with its own light and dark theme, with the scan `no-theme-lock`. The HTML pack has 32 rules.

### Changed
- `html`: rule `HTML-LOAD-03` and the scan `blocking-script` leave out the script that sets the theme before the first paint.
- The README names the project page of the `typescript` skill.
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Added
- `typescript`: reference `typescript-project.md` for turning on `strict`, going up to 6.0, project references and the types of a package. Guidance only, no command. It also says how to use TypeScript 7 next to typescript-eslint.

### Changed
- Bundle version 4.2.0.

### Not checked
- The new reference with a real model or on a real project.

## [4.1.0] - 2026-12-24

### Added
- Three skills, 12 in all: `html`, `css` and `javascript`. Each has a rule pack (31, 29 and 26 rules, 21 scan patterns together) and a file of wrong / right pairs. `q code rules javascript` also prints the groups of TypeScript that hold for JavaScript, and `q code rules typescript` those of JavaScript.
- The skills come in by themselves: with the first file of a language, `q-core` puts the text of the skill in front of Claude (reminder item 12, `skill-hint`). Typing the command still works. The plugin must be on.

### Changed
- **`typescript` no longer covers JavaScript files.** `lang_rules.languages: ["typescript"]` scans `.ts`, `.tsx`, `.mts` and `.cts` only; add `"javascript"` for `.js`, `.jsx`, `.mjs` and `.cjs`. The names `javascript`, `js` and `jsx` cover only these; add `"typescript"` for the others. The key is in `.review/review.config.json`.
- The rules for daily work stand in the skill itself; the files in `references/` are for looking things up.
- Bundle version 4.1.0.

### Fixed
- `sql`: `ALTER TABLE` in MySQL, and the plan command of each engine.

### Not checked
- The three new skills on a real project; their trigger cases (24 each) were not scored with a model.
- Safari, Firefox, a real screen reader, Windows, macOS.
- Swift and Kotlin for Android: compared with documentation only.

## [4.0.0] - 2026-12-22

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
