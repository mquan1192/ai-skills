# Workflow: one change, end to end

You are a Claude session with no other context. This repository holds 13 independent plugins under `plugins/` and one Rust workspace under `rust/`. Read `CLAUDE.md` first (the 6 never-do rules).

| Program | Source | For |
|---|---|---|
| `q` | `rust/crates/`, all crates but `qdev` | Users: hooks, doctor, installer and the commands the skills call |
| `qdev` | `rust/crates/qdev` | Maintainers: checks, manifests, packages, privacy scan. Never shipped |

In these pages `qdev <command>` is short for this line, run from the root of the clone:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- <command>
```

## One-time machine setup

1. Install Rust with rustup, the version named in `.github/workflows/rust.yml` (at least `rust-version` of `rust/Cargo.toml`).
2. Then, in the clone:

```bash
git config core.hooksPath tools/githooks
git config user.email "<id>+<user>@users.noreply.github.com"   # GitHub noreply address, nothing else
export AI_SKILLS_TERMS=/path/outside/repo/terms.txt            # word list given by the owner
chmod +x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push   # macOS / Linux
```

Git ignores a hook file that is not executable. When you add or change a hook from Windows, record the mode in git:
`git update-index --chmod=+x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push`.

- The word list is a UTF-8 file kept outside the repository. You do not create it and you never print or copy it. If it is missing: stop and ask the owner. Do not commit.
- Hooks fail closed: no `cargo` or no word list means the commit or push is refused. Do not work around this.
- The first hook run builds `qdev` and is slow; later runs use the build.
- Optional: `AI_SKILLS_ALLOW` points to the allow list (accepted hits). You never edit it yourself.
- Details: `PRIVACY-GATE.md`.

## Search these documents and the code

The repository has its own index settings (`.qkb/config.json`): the root pages, `docs/` and the Markdown files of all plugins, without test cases and templates, plus the code in `rust/crates/` and `tools/`. With `q` on the PATH:

```bash
q kb build                      # once per clone, a few seconds
q kb search "colour lock"       # answers with file and line
q kb brief rust/crates/qkb/src/core.rs   # before an edit: users, tests, pages about it
q kb update && q kb verify      # after an edit; verify names every broken link
q kb brief --diff               # after an edit: who uses what you changed
```

The index stays in `.qkb/cache/`, which git ignores, the privacy scan leaves out and no package holds. The files stay the source: read the lines that a search names before you act on them.

## One change

1. Create a branch from the main branch.
2. Edit exactly one plugin under `plugins/<name>/`, or one crate under `rust/crates/`, or `shared/`. A change to a command that a `SKILL.md` calls touches both the crate and the plugin: keep the two in one change.
3. Never edit generated files by hand (see `STANDARDS.md`). Do not create symlinks: git on Windows turns them into text files.
4. `metadata` of a `SKILL.md` changed: `qdev skill-table --write`. A plugin file changed: write its manifest again with `qdev build-manifest --write`.
5. Run the check (exit 0 required):

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms
```

   With `--require-terms` the check also looks at the hooks: `core.hooksPath` must be `tools/githooks` and the three files must be executable.
6. Before every push, check the hooks yourself (required step):

```bash
git config core.hooksPath      # must print: tools/githooks
test -x tools/githooks/pre-commit -a -x tools/githooks/commit-msg -a -x tools/githooks/pre-push   # macOS / Linux, no output = ok
```

   If the first command prints anything else, or the second fails, stop: git then runs no hook and says nothing. Turn the hooks on (setup above) and do not push. The `pre-push` hook is the only check before content becomes public; CI checks only after the push.
7. Commit. The `pre-commit` and `commit-msg` hooks scan your staged files, names and message.
8. Push the branch and open a pull request. The `pre-push` hook scans the commits the remote does not have yet, then runs the check again.
9. The owner approves. Only then is the pull request merged. You do not merge.

Never use `--no-verify`.

## What qdev check runs

One verdict line per step; any failure gives a non-zero exit. The last line is `check: OK` or `check: FAIL` with the number of steps.

| Step | Checks |
|---|---|
| frontmatter | `SKILL.md` name and description rules |
| skill-table | the tier of every skill, its base version (`q-lang`, `q-stack`), its trigger cases, and the signal table of the router (`STANDARDS.md`, "The tier of a skill") |
| budget | token budget (`tools/budget.json`) |
| layout | marketplace, `plugin.json`, README pairs |
| eol | no CR in any text file (LF only) |
| rules | the standard sentence of each common rule in SKILL.md (`COMMON-RULES.md`; warning, error with `--release`) |
| rules-pack | the language rule packs in `shared/rules/` and the files made from them |
| versions | `plugin.json` = `MANIFEST.json` = `CHANGELOG.md` = the bundle version |
| manifest | `MANIFEST.json` is up to date |
| rename-map | `shared/rename-map.json` is valid |
| strings | the string tables have the keys that are asked for |
| refs | files and sub-commands that `SKILL.md` names exist; a table row for every reference file (`STANDARDS.md`, "Reference files") |
| docs | in every Markdown page: relative links lead to a file; options written after a `q` or `qdev` command exist |
| readme | README limits, VI / EN pairs, images, icons, versions |
| tag | a release tag on `HEAD` names the version |
| boot | `plugins/q-core/boot/`: file mode, hash list, release address; no `bin/` in git |
| rust | `cargo test` of the workspace (left out with `--no-tests`) |
| privacy | word list + built-in patterns on the whole repository |
| hooks | git hooks on and executable (only with `--require-terms`) |

Useful options: `--no-tests` for a quick run while you write (never for the last run before a commit), `-v` for the output of every step. The full log goes to a file in the temp folder; `--log <file>` chooses another place. One step alone: `qdev budget-check`, `qdev refs-check`, `qdev readme-check` and so on (list in `tools/README.md`).

## Commits and pull requests

- Conventional Commits in English; scope = plugin or crate name: `fix(q-kb): handle empty index`, `feat(q-design): add report skill`.
- Breaking change: `!` after the scope plus a `BREAKING CHANGE:` footer.
- PR description has these parts:
  - **Human decisions**: what the owner decided or asked for.
  - **AI proposal**: what you propose and why.
  - **Checks run**: each command and its result.
  - **Model and tools used.**
- Never put a matched word, a machine path or an e-mail address in a commit message, PR, issue or comment.

## Ask the owner first

Renaming, removing a skill, licence change, third-party content, a new crate dependency, changing the default language, and anything the privacy gate reports.

## Common errors

| Symptom | Cause | Fix |
|---|---|---|
| `manifest` step fails after editing a file | `MANIFEST.json` is stale | `qdev build-manifest --write` |
| `rules-pack` step fails | A rule in `shared/rules/` changed, or a file made from it was edited | Edit `shared/rules/`, then `qdev rules-pack --write` |
| `skill-table` step fails | A skill has no `metadata.tier`, no trigger cases or no `metadata.baseline`, or the table of the router is stale | See `STANDARDS.md`, "The tier of a skill"; then `qdev skill-table --write` |
| `refs` step fails | A `SKILL.md` names a file or a `q` command that does not exist, or no table row names a reference file | Fix the name, or add the row, in `SKILL.md` |
| `budget` step fails | A description or skill grew past the budget | Shorten the text; do not raise `tools/budget.json` without the owner |
| `frontmatter` step fails | Description over 600 characters or a missing part | See `STANDARDS.md` |
| `versions` step fails | A version was bumped in one place only | Bump only at release (`RELEASING.md`) |
| `boot` step fails | A file of `plugins/q-core/boot/` changed and its hash list did not | Write the new SHA-256 of `q` or `SOURCE` into `boot/SHA256SUMS`, then `qdev build-manifest --write` |
| Commit refused, `cargo` not found | Rust is not installed or not on `PATH` | Install the version above; do not skip the hook |
| Commit refused, no word list | `AI_SKILLS_TERMS` not set or file missing | Stop; ask the owner |
| Privacy hit `term#12` | A private word in content, a name or a message | Stop; see `PRIVACY-GATE.md` |
| Hook does nothing | `core.hooksPath` not set, or (macOS / Linux) the hook file is not executable | Run the setup commands above; never push until the hook check passes |
| Word list refused (exit 2) in a git mode | The word list is inside the working tree | Keep it outside the repository |
