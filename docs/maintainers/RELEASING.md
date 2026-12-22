# Releasing

The bundle has one version, and every plugin carries it. Only the owner approves a release.

In this page `qdev <command>` is short for `cargo run --release --manifest-path rust/Cargo.toml -p qdev -- <command>`.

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

- One version for the whole bundle: `metadata.version` of `.claude-plugin/marketplace.json`. Every plugin carries the same number in its three places: `plugin.json`, the first heading of `CHANGELOG.md`, `MANIFEST.json`. A plugin that did not change still takes the new number; its CHANGELOG says "no change". `qdev version-check` (part of `qdev check`) compares all of them.
- The level is the highest level of any plugin in the release (one plugin with a MAJOR change makes a MAJOR release).
- Do not put a version in the plugin entries of `marketplace.json`.
- The Rust workspace carries the same number: `workspace.package.version` in `rust/Cargo.toml` (`q version` prints it).
- Bump only at release, not in ordinary changes.

## Tags

| Tag | What | Made by |
|---|---|---|
| `vX.Y.Z` | The bundle release (the GitHub Release, the zips) | `git tag -a vX.Y.Z` |
| `<plugin>--vX.Y.Z` | One plugin, for example `q-kb--v4.0.0` | `claude plugin tag plugins/<plugin>` (checks `plugin.json` against the marketplace entry) |

- Tags before 2.2.0 used `<plugin>-vX.Y.Z` (one dash, for example `kb-v2.1.0`); they stay as they are. From 2.2.0 the two-dash form of `claude plugin tag` is used, so the command and the repository agree.
- `qdev tag-check` checks the tags on `HEAD` (or `--tag`): `vX.Y.Z` must equal the bundle version, `<plugin>--vX.Y.Z` the plugin version; the old form for 2.2.0 or later is an error. `qdev check` runs it on every call; `qdev check --release` also requires a tag and makes the README and rules checks strict.

## CHANGELOG

One `CHANGELOG.md` per plugin. Sections: Added, Changed, Fixed, Removed. ISO dates (`2026-12-01`). No internal codes from elsewhere.

A MAJOR release also has a Migration section: old name → new name, and the migrate command.

## What a release publishes

| File on the GitHub Release `vX.Y.Z` | Who reads it |
|---|---|
| `q-windows-x64.exe`, `q-linux-x64` | The start program of `q-core`: it downloads the file for its system at the first session and compares the SHA-256 with `plugins/q-core/boot/SHA256SUMS`. Names and address are fixed; a wrong name means HTTP 404 for every user |
| `<plugin>-vX.Y.Z.zip`, `qkit-vX.Y.Z.zip`, `SHA256SUMS.txt` | People who install from a file |

Supported systems: Windows x64 and Linux x64. There is no macOS or Linux arm64 program; those users stay on 3.1.0.

The two hash lines must be in the commit that gets the tag. So build the programs first, commit their hashes, then tag. A program that is built again after that needs new hash lines, even when its source did not change.

## Release steps

1. Branch. Set the new version in `marketplace.json` (`metadata.version`), in the `plugin.json` and `CHANGELOG.md` of every plugin and in `rust/Cargo.toml`. Let `plugins/q-core/boot/SOURCE` end in `/releases/download/vX.Y.Z`.
2. Build `q` on each system with the Rust version of `.github/workflows/rust.yml` (first `rustup target add <target>`):

```bash
cargo build --release --locked --manifest-path rust/Cargo.toml -p q --target x86_64-unknown-linux-musl   # Linux, needs musl-tools
cargo build --release --locked --manifest-path rust/Cargo.toml -p q --target x86_64-pc-windows-msvc      # Windows
```

   Copy the results out of `rust/target/<target>/release/` as `q-linux-x64` and `q-windows-x64.exe`. Keep these exact files for the Release.
3. Write their SHA-256 into `plugins/q-core/boot/SHA256SUMS`, next to the lines of `q` and `SOURCE`. Two spaces stand between hash and name; the names are `q.exe` (Windows) and `linux-x64/q` (Linux). When `SOURCE` changed, write its line again too.
4. Write the manifests again and run the check:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- build-manifest --write
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms
```

5. PR, owner approves, merge.
6. Run the full-history scan again ("Before pushing v2").
7. Tag the release commit: `vX.Y.Z`, and each plugin with `claude plugin tag plugins/<plugin>` (`<plugin>--vX.Y.Z`). Then run the release check; it must pass before the tags are pushed. It fails when a hash line or the tag is missing, and it looks for private words and machine paths in the two programs:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms --release --binary <q-linux-x64> --binary <q-windows-x64.exe>
```

8. Build the zips. This writes one zip per plugin, the zip of the whole repository and `SHA256SUMS.txt` into `dist/` (`--out` for another folder):

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- package --all
```

   Scan each zip:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- scan-terms <file.zip> --terms "$AI_SKILLS_TERMS"
```

9. Publish the Release with the two programs, the zips and `SHA256SUMS.txt`. Release notes follow the CHANGELOG. Never print a hit anywhere.
10. Publish at once after the tag is pushed: until the two programs are on the Release, a new install prints that the file is not published and Q Kit stays off.
11. If a plugin was renamed, add a `renames` entry in `marketplace.json` (and keep `shared/rename-map.json` in line).

## After release: install test

In an empty repository, install from the marketplace and run the plugin README section "✅ Check that it works":

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install <plugin>@qkit
```

Do it on Windows x64 and on Linux x64. Install `q-core` first and open a new session: the first start downloads the program. `/q-core:doctor` must show the line `program` as `OK`. Then type `/` and confirm the skill appears and behaves as the README says. If not, report to the owner; do not delete the tag or release yourself.
