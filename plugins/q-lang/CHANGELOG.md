# Changelog — lang

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- First release of the plugin, as **beta: not verified**. It is off by default.
- Nine typed skills, one `SKILL.md` each: `python`, `typescript` (covers JavaScript), `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig`. Each has the frame of `q-code:go`: goal, "Before you start", check order, 13 to 16 working rules, report, boundaries.
- Beta label in three places: `metadata: {status: beta}` in the frontmatter, "Beta" as the first word of each description, and the first body line `beta: not verified. …`, which also asks the model to say so in its report. The README has the status table with the column "Verified on".

### Not in this release
- No rule pack, no rule code, no `q` command, no scan pattern, no test and no trigger cases. Axis L of `q-review:code` does not run for these languages.
- No rule, command or version number in the nine files was run or compiled with a real tool.
- Framework rules (React, Spring, Laravel, ASP.NET Core, Compose, SwiftUI) are out of scope.
