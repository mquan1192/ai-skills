# Workflow: one change, end to end

You are a Claude session with no other context. This repository holds 6 independent plugins (`kb`, `flow`, `writing-style`, `design`, `review`, `code`). Read `CLAUDE.md` first (the 6 never-do rules).

## One-time machine setup

```bash
git config core.hooksPath tools/githooks
git config user.email "<id>+<user>@users.noreply.github.com"   # GitHub noreply address, nothing else
export AI_SKILLS_TERMS=/path/outside/repo/terms.txt            # word list given by the owner
chmod +x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push   # macOS / Linux
```

Git ignores a hook file that is not executable. When you add or change a hook from Windows, record the mode in git:
`git update-index --chmod=+x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push`.

- The word list is a UTF-8 file kept outside the repository. You do not create it and you never print or copy it. If it is missing: stop and ask the owner. Do not commit.
- Hooks fail closed: no Python or no word list means the commit or push is refused. Do not work around this.
- Optional: `AI_SKILLS_ALLOW` points to the allow list (accepted hits). You never edit it yourself.
- Details: `PRIVACY-GATE.md`.

## One change

1. Create a branch from the main branch.
2. Edit exactly one plugin under `plugins/<name>/`, or edit `shared/` and then run `python -I -B tools/sync_shared.py --write`.
3. Never edit generated files by hand (see `STANDARDS.md`). Do not create symlinks: git on Windows turns them into text files.
4. Run the check (exit 0 required):

```bash
python -I -B tools/check.py --require-terms
```

5. Before you commit, and again before every push, check that the hooks are on (required step):

```bash
git config core.hooksPath      # must print: tools/githooks
test -x tools/githooks/pre-commit -a -x tools/githooks/commit-msg -a -x tools/githooks/pre-push   # macOS / Linux, no output = ok
```

   If the first command prints anything else, or the second fails, stop: git then runs no hook and says nothing. Turn the hooks on (setup above) and do not push. The `pre-push` hook is the only check before content becomes public; CI checks only after the push. An automatic check of this inside `tools/check.py` is planned for the merge card (owner of `tools/check.py`); it is not there yet.
6. Commit. The `pre-commit` and `commit-msg` hooks scan your staged files, names and message.
7. Push the branch and open a pull request. The `pre-push` hook scans the commits the remote does not have yet, then runs the check again.
8. The owner approves. Only then is the pull request merged. You do not merge.

Never use `--no-verify`.

## What check.py runs

One verdict line per step; any failure gives a non-zero exit.

| Step | Checks |
|---|---|
| frontmatter | `SKILL.md` name and description rules |
| budget | token budget (`tools/budget.json`) |
| layout | marketplace, `plugin.json`, README pairs |
| eol | no CR in any text file (LF only) |
| rules | the standard sentence of each common rule in SKILL.md (`COMMON-RULES.md`; warning, error with --release) |
| versions | `plugin.json` = `MANIFEST.json` = `CHANGELOG.md` |
| manifest | `MANIFEST.json` is up to date |
| sync-shared | copies of `shared/` are up to date |
| rename-map | `shared/rename-map.json` is valid |
| tests | `tools/tests` and `plugins/*/tests` |
| privacy | word list + built-in patterns on the whole repository |

A skipped test prints `[SKIP] <step> <test>: <reason>`. Read these lines; a skip because bash is missing must be fixed or reported, not ignored.

## Commits and pull requests

- Conventional Commits in English; scope = plugin name: `fix(kb): handle empty index`, `feat(design): add report skill`.
- Breaking change: `!` after the scope plus a `BREAKING CHANGE:` footer.
- PR description has these parts:
  - **Human decisions**: what the owner decided or asked for.
  - **AI proposal**: what you propose and why.
  - **Checks run**: each command and its result.
  - **Model and tools used.**
- Never put a matched word, a machine path or an e-mail address in a commit message, PR, issue or comment.

## Ask the owner first

Renaming, removing a skill, licence change, third-party content, changing the default language, and anything the privacy gate reports.

## Common errors

| Symptom | Cause | Fix |
|---|---|---|
| `manifest` step fails after editing a file | `MANIFEST.json` is stale | `python -I -B tools/build_manifest.py --write` |
| `sync-shared` step fails | A copy of a `shared/` file was edited, or `shared/` changed | Edit `shared/`, then `python -I -B tools/sync_shared.py --write` |
| `budget` step fails | A description or skill grew past the budget | Shorten the text; do not raise `tools/budget.json` without the owner |
| `frontmatter` step fails | Description over 600 characters or a missing part | See `STANDARDS.md` |
| `versions` step fails | A version was bumped in one place only | Bump only at release (`RELEASING.md`) |
| Commit refused, "no word list" | `AI_SKILLS_TERMS` not set or file missing | Stop; ask the owner |
| Privacy hit `term#12` | A private word in content, a name or a message | Stop; see `PRIVACY-GATE.md` |
| Hook test differs on Windows | Line endings or bash missing | The repository forces LF (`.gitattributes`); run under Git Bash and rerun |
| Hook does nothing | `core.hooksPath` not set, or (macOS / Linux) the hook file is not executable | Run the setup commands above; never push until the step 5 check passes |
| Word list refused (exit 2) in a git mode | The word list is inside the working tree | Keep it outside the repository |

## Known issues

| Issue | Where | Effect | Status |
|---|---|---|---|
| When the installer adds entries to `permissions.allow` in the user's `settings.json`, it rewrites the whole file and does not keep the user's original format (2-space indent, LF line endings) | `shared/aiskills/installer_core.py` (copied into each plugin's `lib/aiskills/`) | The content is correct, but the user may see a large whitespace diff in `settings.json` | Open; no code change yet. Fix in `shared/`, then run `tools/sync_shared.py --write` |
