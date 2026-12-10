# Releasing

The bundle has one version, and every plugin carries it. Only the owner approves a release.

## Before pushing v2

The repository is already public. Do this before the first push of v2, and again before every release.

1. Run the full-history scan and keep the receipt outside the repository (command in `PRIVACY-GATE.md`, section "Mandatory: full-history scan").
2. Review by hand what git does not hold: release notes and asset names, the contents of every older release zip, Issues, Pull Requests, Discussions, the repository description and topics, the wiki.
3. A hit means STOP. Do not push, rewrite history, force-push, or delete tags or releases. Report the location and term number to the owner (`PRIVACY-GATE.md`, "On a hit").
4. Check that GitHub secret scanning and push protection are on.
5. Give the owner the clean receipt (counts, result, date). The owner's go-ahead depends on it.

## Versions (SemVer, one for the bundle)

| Level | When |
|---|---|
| MAJOR | Rename or remove a skill, command or config key; change the install record format |
| MINOR | New skill, new mode, new config key with a default |
| PATCH | Fixes and wording |

- One version for the whole bundle: `metadata.version` of `.claude-plugin/marketplace.json`. Every plugin carries the same number in its three places: `plugin.json`, the first heading of `CHANGELOG.md`, `MANIFEST.json`. A plugin that did not change still takes the new number; its CHANGELOG says "no change". `tools/version_check.py` (part of `check.py`) compares all of them.
- The level is the highest level of any plugin in the release (one plugin with a MAJOR change makes a MAJOR release).
- Do not put a version in the plugin entries of `marketplace.json`.
- Bump only at release, not in ordinary changes.

## Tags

| Tag | What | Made by |
|---|---|---|
| `vX.Y.Z` | The bundle release (the GitHub Release, the zips) | `git tag -a vX.Y.Z` |
| `<plugin>--vX.Y.Z` | One plugin, for example `kb--v2.2.0` | `claude plugin tag plugins/<plugin>` (checks `plugin.json` against the marketplace entry) |

- Tags before 2.2.0 used `<plugin>-vX.Y.Z` (one dash, for example `kb-v2.1.0`); they stay as they are. From 2.2.0 the two-dash form of `claude plugin tag` is used, so the command and the repository agree.
- `tools/tag_check.py` checks the tags on `HEAD` (or `--tag`): `vX.Y.Z` must equal the bundle version, `<plugin>--vX.Y.Z` the plugin version; the old form for 2.2.0 or later is an error. `check.py` runs it on every call; `check.py --release` also requires a tag and makes the README check strict.

## CHANGELOG

One `CHANGELOG.md` per plugin. Sections: Added, Changed, Fixed, Removed. ISO dates (`2026-12-01`). No internal codes from elsewhere.

A MAJOR release also has a Migration section: old name → new name, and the migrate command.

## Release steps

1. Branch, set the new version in `marketplace.json` (`metadata.version`) and in the `plugin.json` and `CHANGELOG.md` of every plugin, then:

```bash
python -I -B tools/build_manifest.py --write
python -I -B tools/check.py --require-terms
```

2. PR, owner approves, merge.
3. Run the full-history scan again ("Before pushing v2").
4. Tag the release commit: `vX.Y.Z`, and each plugin with `claude plugin tag plugins/<plugin>` (`<plugin>--vX.Y.Z`). Then run the release check; it must pass before the tags are pushed:

```bash
python -I -B tools/check.py --require-terms --release
```
5. Build one zip per plugin and a `.sha256` file next to it. Scan each zip:

```bash
python -I -B tools/scan_terms.py <plugin>.zip --terms "$AI_SKILLS_TERMS"
```

6. Publish the Release with the zip and the `.sha256`. Release notes follow the CHANGELOG. Never print a hit anywhere.
7. If a plugin was renamed, add a `renames` entry in `marketplace.json` (and keep `shared/rename-map.json` in line).

## After release: install test

In an empty repository, install from the marketplace and run the plugin README section "✅ Check that it works":

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install <plugin>@ai-skills
```

Open a new session, type `/`, and confirm the skill appears and behaves as the README says. If not, report to the owner; do not delete the tag or release yourself.
