# tools/ - maintainer checks

This folder holds the settings, templates and git hooks that maintainers use. The checks themselves are one Rust program, `qdev` (`rust/crates/qdev`). Nothing here is part of a plugin. The programs that users run are in `rust/`, not here.
Needs Rust, the version in `.github/workflows/rust.yml`. Start with `CLAUDE.md` at the root and `docs/maintainers/`.

In this page `qdev <command>` is short for this line, run from the root of the clone:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- <command>
```

## What is where

| Path | What |
|---|---|
| `budget.json` | Limits that `qdev budget-check` and `qdev readme-check` read |
| `githooks/` | `pre-commit`, `commit-msg`, `pre-push`: short `sh` files that start `qdev githook <name>` |
| `ci/ci.yml.example` | Template of an optional CI workflow, not active |
| `install/` | `install-cli.ps1` for installs made with `claude plugin`; how `q setup` works: `install/README.md` |
| `release/` | `build.sh` builds `q` the way it ships; `e2e.sh` installs, upgrades and rolls back with the built programs; `publish.sh` holds the steps of the workflow `publish` |
| `evals/` | Notes and settings for the model tests (`qdev evals trigger`, `blind`, `smoke-run`, `preload-measure`); what starts Claude spends tokens and runs by hand |
| `templates/` | Start of a new `SKILL.md` and a new plugin README |
| `sample-plugin/`, `sample-project/` | Small examples with fake data |

## Two ways to run the checks

| Way | When | How |
|---|---|---|
| Local, with git hooks (default) | Every machine, also without GitHub | Turn the hooks on once per clone: `git config core.hooksPath tools/githooks` (macOS / Linux: also `chmod +x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push`). `pre-commit` and `commit-msg` scan for private words; `pre-push` scans the pushed commits and runs `qdev check --require-terms`. Without `cargo` or without the word list they refuse. Details: `docs/maintainers/WORKFLOW.md` |
| CI on GitHub (optional) | A machine that can use GitHub online, when the owner agrees | The owner copies `tools/ci/ci.yml.example` to `.github/workflows/check.yml` in a clone, pins every action by full commit SHA and sets the secret `AI_SKILLS_TERMS`. It runs the same `qdev check` on Linux and Windows and checks the tag of a release. It runs after a push, so it never replaces the local hooks |

Four workflows are active. `.github/workflows/rust.yml` lints and tests the Rust workspace on Linux and Windows. `.github/workflows/release.yml` builds the two programs of a Release, tries them like a user, and after a tag installs them from the public address. `.github/workflows/baseline.yml` runs `qdev baseline` once a week and keeps one issue about skills whose base version ends soon. `.github/workflows/publish.yml` publishes a Release from its pull request after the owner's approval (started by hand). None of them scans for private words. Turning on the check above is the owner's step.

## The checks

`qdev check` runs them all, one verdict line each; exit code 0 only when no step failed. Most steps also run alone.

| Step | Alone | Checks |
|---|---|---|
| frontmatter | `qdev frontmatter-check` | `SKILL.md` name and description rules |
| skill-table | `qdev skill-table --check` | `metadata.tier` of every skill, `metadata.baseline` of `q-lang` and `q-stack`, trigger cases in three languages, and the signal table of the router; `--write` makes the table again |
| budget | `qdev budget-check` | token budget (`budget.json`) |
| layout | `qdev layout-check` | marketplace, `plugin.json`, README pairs |
| eol | `qdev eol-check` | no CR in any text file (LF only, as `.gitattributes` says) |
| rules | `qdev rules-check` | the standard sentence of each common rule in `SKILL.md` (`docs/maintainers/COMMON-RULES.md`); warning, error with `--strict` / `qdev check --release` |
| rules-pack | `qdev rules-pack --check` | the rule packs in `shared/rules/` and the files made from them; `--write` makes them again |
| versions | `qdev version-check` | one bundle version (`marketplace.json` `metadata.version`) in every plugin: `plugin.json`, `MANIFEST.json`, `CHANGELOG.md` |
| manifest | `qdev build-manifest --check` | `MANIFEST.json` of each plugin matches its files; `--write` makes it again |
| rename-map | `qdev rename-map-check` | the old → new name table |
| strings | `qdev strings-check` | the string tables have the keys that are asked for |
| refs | `qdev refs-check` | files and sub-commands that `SKILL.md` names exist; a skill with three or more reference files has a table row for each |
| docs | `qdev docs-check` | in every Markdown page: relative links lead to a file; options written after a `q` or `qdev` command are in the source of that command |
| readme | `qdev readme-check` | root README: number of plugins, names, version as in `marketplace.json`; README limits (`budget.json` key `readme`): size, same headings / figures / tables in VI and EN, every image has a file and a spec, required sections of a plugin README, heading icons from the icon set, version line; each check warns or fails as `readme.level` says (all errors with `--release`, except the skill README size) |
| tag | `qdev tag-check` | release tags on `HEAD` (`vX.Y.Z`, `<plugin>--vX.Y.Z`) name the version |
| boot | - | `plugins/q-core/boot/`: file mode, hash list, release address, no `bin/` in git |
| rust | `cargo test --locked --manifest-path rust/Cargo.toml --workspace` | tests of `q` and `qdev`; left out with `--no-tests` |
| privacy | `qdev scan-terms .` | private words, with the list outside the repository (`--terms` or `AI_SKILLS_TERMS`) |
| hooks | - | with `--require-terms`: git hooks on and executable |
| zip, binary, claude | binary: `qdev program-check <file>` | only when asked: `--zip <file>`, `--binary <file>`, `--with-claude` |

`qdev baseline` is not part of `qdev check`, because it asks endoflife.date: it lists the skills whose base version (`metadata.baseline`) has ended or ends within `--days` (90). `--from <folder>` reads saved answers, `--json` is for programs. Exit code 0: none, 1: at least one, 2: a product could not be read.

Before a release: `qdev check --require-terms --release` (README and rules checks strict, a release tag and both programs required, with `--binary`, and their SHA-256 compared with `boot/SHA256SUMS`). `qdev licenses --out <file>` writes the licence texts that go on the Release. Steps: `docs/maintainers/RELEASING.md`.

## Icon

The Q Kit icon is in `docs/img/brand/`: a white tool box with a four-pointed spark on sky blue, inside a golden Q. The files come ready-made from the owner's icon set; replace all of them together, never edit one by hand.

| File | Use |
|---|---|
| `icon.svg`, `icon-192.png` | From about 64 px up |
| `favicon.svg`, `favicon.ico` | Small sizes, browser tab (thicker strokes) |
| `apple-touch-icon.png` | 180 px, closed background |
| `icon-maskable.svg`, `icon-maskable-512.png` | Closed background, for systems that cut the corners |

## Health check in a project

`q doctor --root <project>` checks a project, read-only: the program file, configs, folder installs, double installs and the soft links between plugins. In Claude Code: `/q-core:doctor`. Upgrade paths for users: `UPGRADING.md`.
