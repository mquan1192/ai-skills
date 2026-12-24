[Tiếng Việt](CONTRIBUTING.md) · English

# Contributing

Thank you for your interest. Issues and pull requests may be written in Vietnamese, English or Japanese.

## Before a PR

- One plugin or one crate per PR. A change to a command that a skill calls holds both.
- Install Rust (version in `.github/workflows/rust.yml`), run `cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check` and make sure it exits with 0.
- No new dependencies, no network calls, no symlinks.
- Do not edit generated files by hand:
  - `MANIFEST.json`: run `cargo run --release --manifest-path rust/Cargo.toml -p qdev -- build-manifest --write`.
  - Files made from the rule packs in `shared/rules/`: the same command with `rules-pack --write`.

## Commit messages

Use Conventional Commits in English, with the plugin name as scope, for example `fix(kb): …`.

## PR description

- Say what changed and why.
- List the checks you ran and their result.
- If AI tools helped, name the model or tool, and separate "human decisions" from "AI proposal".

## Privacy

Never put real project, company or personal names, internal host names, IPs, absolute paths, e-mail addresses or keys in code, examples, tests, commit messages or screenshots. Use neutral examples (orders, inventory, example.com).

CI runs a privacy scan with built-in patterns. Maintainers also scan with a private word list, so a PR may be asked to change wording without the word being named.

Use the GitHub noreply e-mail address for commits.

## Repository layout

| Folder | Contents |
|---|---|
| `.claude-plugin/marketplace.json` | The list of the 13 plugins of the `qkit` marketplace |
| `plugins/<plugin>/` | Each plugin is self-contained: skills, templates, README, CHANGELOG, `MANIFEST.json`. Only `q-core` has hooks, and `boot/`, which downloads the program `q` |
| `rust/` | The source of `q` (what users run) and `qdev` (checks and packages for maintainers) |
| `shared/` | The rule packs of the languages (`rules/`) and the old → new name table |
| `tools/` | Budget, git hooks, installer guide, samples and templates for maintainers; not part of the plugin zips |
| `docs/maintainers/` | Guides for maintainers: commit workflow, privacy layers, releasing, writing standards (start at `CLAUDE.md` in the root) |
| `docs/guide/` | Detail pages of the root README: auto, install, inside, comparison |
| `docs/img/` | The figures of the root README and `docs/guide/`: JSON / CSV spec files and the SVG drawn from them with `q-design:diagram` and `q-design:chart` |
| `UPGRADING.md`, `CHANGELOG.md`, `CONTRIBUTING.md` | How to upgrade from each older version; changes of the whole set by version; this page |

## Checks before a commit

`qdev check` runs every check below. A non-zero exit code means: do not commit.

| Step | What it checks |
|---|---|
| `frontmatter` | Name and description rules of `SKILL.md` |
| `skill-table` | Every skill names its tier (`metadata.tier`) and has trigger cases in three languages; the signal table of the router is up to date |
| `budget` | Character budget (`tools/budget.json`) |
| `layout` | `marketplace.json`, `plugin.json`, VI / EN README pairs |
| `eol` | No text file holds a CR: every line ends with LF (from 2.2.1) |
| `versions`, `readme`, `tag` | One version for the whole set; the root README names the right plugin count, names and version; release tags |
| `refs` | Files and commands that `SKILL.md` names exist |
| `docs` | Links and `q` command options in every Markdown page are right |
| `rules`, `rules-pack` | The standard sentences of the common rules; the language rule packs and the files made from them |
| `manifest`, `boot` | `MANIFEST.json` matches the files; the download step of `q-core` is complete |
| `strings` | The VI / EN / JA string tables of the program have the same keys |
| `rename-map` | The old → new name table |
| `rust` | The tests of every crate |
| `privacy` | Scan for private words with the maintainer's word list |

## Maintainers

See `docs/maintainers/WORKFLOW.md` (git hooks in `tools/githooks/`, word list, release steps). External contributors do not need the hooks.

## License

Contributions are licensed under Apache-2.0 (inbound = outbound).
