# tools/ - maintainer checks

These tools check the repository before a commit, a push and a release. They are not part of any plugin.
Standard library only, Python 3.8+. Start with `CLAUDE.md` at the root and `docs/maintainers/`.

## Two ways to run the checks

| Way | When | How |
|---|---|---|
| Local, with git hooks (default) | Every machine, also without GitHub | Turn the hooks on once per clone: `git config core.hooksPath tools/githooks` (macOS / Linux: also `chmod +x tools/githooks/pre-commit tools/githooks/commit-msg tools/githooks/pre-push`). `pre-commit` and `commit-msg` scan for private words; `pre-push` scans the pushed commits and runs `python -I -B tools/check.py --require-terms`. Details: `docs/maintainers/WORKFLOW.md` |
| CI on GitHub (optional) | A machine that can use GitHub online, when the owner agrees | The owner copies `tools/ci/ci.yml.example` to `.github/workflows/check.yml` in a clone, pins every action by full commit SHA and sets the secret `AI_SKILLS_TERMS`. It re-runs the same `check.py` on Linux, macOS and Windows and checks the tag of a release. It runs after a push, so it never replaces the local hooks |

Nothing in this repository creates a file in `.github/workflows/`; turning CI on is the owner's step.

## The checks

`python -I -B tools/check.py` runs them all, one verdict line each; exit code 0 only when no step failed.

| Step | Tool | Checks |
|---|---|---|
| frontmatter | `frontmatter_check.py` | SKILL.md name and description rules |
| budget | `budget_check.py` | token budget (`budget.json`) |
| layout | `layout_check.py` | marketplace, `plugin.json`, README pairs |
| eol | `eol_check.py` | no CR in any text file (LF only, as `.gitattributes` says) |
| rules | `rules_check.py` | the standard sentence of each common rule in SKILL.md (`docs/maintainers/COMMON-RULES.md`); warning, error with `--strict` / `check.py --release` |
| versions | `version_check.py` | one bundle version (`marketplace.json` `metadata.version`) in every plugin: `plugin.json`, `MANIFEST.json`, `CHANGELOG.md` |
| manifest | `build_manifest.py --check` | `MANIFEST.json` of each plugin matches its files |
| sync-shared | `sync_shared.py --check` | the copies of `shared/` in the plugins (`--only <src>` limits it to one entry of `shared/sync-map.json`) |
| rename-map | `rename_map_check.py` | the old → new name table |
| refs | `refs_check.py` | files and sub-commands that SKILL.md names exist |
| readme | `readme_check.py` | root README: number of plugins, names, version as in `marketplace.json`; README limits (`budget.json` key `readme`): size, same headings / figures / tables in VI and EN, every image has a file and a spec, required sections of a plugin README, heading icons from the icon set, version line; each check warns or fails as `readme.level` says (all errors with `--release`, except the skill README size) |
| tag | `tag_check.py` | release tags on `HEAD` (`vX.Y.Z`, `<plugin>--vX.Y.Z`) name the version |
| tests | `tools/tests/`, `plugins/*/tests/` | unit tests; red proofs of the maintenance checks: `python -I -B tools/tests/red_proof_maint.py` |
| privacy, hooks | `scan_terms.py` | private words, with the list outside the repository (`--terms` or `AI_SKILLS_TERMS`) |

Before a release: `python -I -B tools/check.py --require-terms --release` (README check strict, a release tag required). Steps: `docs/maintainers/RELEASING.md`.

## Icon (`brand/`)

The Q Kit icon is drawn by a script, never by hand. Change the parameters at the top of `brand/make_icon.py`, then:

```
python -I -B tools/brand/make_icon.py --write   # SVG files in docs/img/brand/
node tools/brand/render_png.js                  # PNG files + qkit-icon-preview.png (Node + Playwright, maintainer only)
```

`tools/tests/test_brand_icons.py` checks that the PNG files exist with their size and that the SVG files are not stale.
`render_png.js --compare <icon>` adds a reference icon as a column of the preview sheet.

## Health check in a project

`shared/aiskills/doctor.py` (copied into every plugin as `lib/aiskills/doctor.py`) checks a project, read-only: Python, the hook marker, configs, folder installs against the plugin's `MANIFEST.json`, scripts copied from an older version, and the soft links between plugins in effect (`shared/aiskills/couplings.json`). Upgrade paths for users: `UPGRADING.md`.
