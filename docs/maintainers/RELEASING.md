# Releasing

Each plugin has its own version and its own release. Only the owner approves a release.

## Before pushing v2

The repository is already public. Do this before the first push of v2, and again before every release.

1. Run the full-history scan and keep the receipt outside the repository (command in `PRIVACY-GATE.md`, section "Mandatory: full-history scan").
2. Review by hand what git does not hold: release notes and asset names, the contents of every older release zip, Issues, Pull Requests, Discussions, the repository description and topics, the wiki.
3. A hit means STOP. Do not push, rewrite history, force-push, or delete tags or releases. Report the location and term number to the owner (`PRIVACY-GATE.md`, "On a hit").
4. Check that GitHub secret scanning and push protection are on.
5. Give the owner the clean receipt (counts, result, date). The owner's go-ahead depends on it.

## Versions (SemVer, per plugin)

| Level | When |
|---|---|
| MAJOR | Rename or remove a skill, command or config key; change the install record format |
| MINOR | New skill, new mode, new config key with a default |
| PATCH | Fixes and wording |

- The version lives in three places that must be equal: `plugin.json`, `CHANGELOG.md`, `MANIFEST.json`. `tools/version_check.py` (part of `check.py`) compares them.
- Do not put a version in the plugin entries of `marketplace.json`. One source only: the plugin's own manifest.
- Bump only at release, not in ordinary changes.

## CHANGELOG

One `CHANGELOG.md` per plugin. Sections: Added, Changed, Fixed, Removed. ISO dates (`2026-12-01`). No internal codes from elsewhere.

A MAJOR release also has a Migration section: old name → new name, and the migrate command.

## Release steps

1. Branch, bump the three version places for the one plugin, update its `CHANGELOG.md`, then:

```bash
python -I -B tools/build_manifest.py --write
python -I -B tools/check.py --require-terms
```

2. PR, owner approves, merge.
3. Run the full-history scan again ("Before pushing v2").
4. Tag: `<plugin>-vX.Y.Z`, for example `kb-v2.1.0`.
5. Build one zip per plugin and a `.sha256` file next to it. Scan each zip:

```bash
python -I -B tools/scan_terms.py <plugin>.zip --terms "$AI_SKILLS_TERMS"
```

6. Publish the Release with the zip and the `.sha256`. Release notes follow the CHANGELOG. Never print a hit anywhere.
7. If a plugin was renamed, add a `renames` entry in `marketplace.json` (and keep `shared/rename-map.json` in line).

## After release: install test

In an empty repository, install from the marketplace and run the plugin README section "Check it works":

```text
/plugin marketplace add <owner>/ai-skills
/plugin install <plugin>@ai-skills
```

Open a new session, type `/`, and confirm the skill appears and behaves as the README says. If not, report to the owner; do not delete the tag or release yourself.
