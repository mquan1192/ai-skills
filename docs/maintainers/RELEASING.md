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
| `vX.Y.Z` | The bundle release (the GitHub Release, the zips) | the workflow `publish` |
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
| `THIRD-PARTY-LICENSES.txt` | Anyone who passes the programs on: the licences of the crates, of the Rust standard library and of musl |
| `<plugin>-vX.Y.Z.zip`, `qkit-vX.Y.Z.zip`, `SHA256SUMS.txt` | People who install from a file |

Supported systems: Windows x64 and Linux x64. There is no macOS or Linux arm64 program; those users stay on 3.1.0.

The two hash lines must be in the commit that gets the tag. So build the programs first, commit their hashes, then tag. A program that is built again after that needs new hash lines, even when its source did not change.

`main` is what people install (`/plugin marketplace add mquan1192/ai-skills` follows it), and the start program asks for the file of the version that `main` names. Two rules follow:

- **The Release comes first, the merge into `main` right after it.** The other way round, everyone who installs or updates in between gets plugins without a program: Q Kit is off for them.
- **`main` is always the last Release.** Work in progress lives on other branches. A change in `plugins/` or `rust/` reaches `main` only with a new version number and its own Release.

## Release steps

Before you start, look at the issue of the weekly workflow `baseline`, if there is one. A skill whose base version has ended is corrected first, or named in the CHANGELOG under "Not checked".

1. Branch. Set the new version in `marketplace.json` (`metadata.version`), in the `plugin.json` and `CHANGELOG.md` (with the date of the release) of every plugin, in the root `CHANGELOG.md`, in `rust/Cargo.toml` and in the clone command of `UPGRADE-WITH-CLAUDE.md` and `UPGRADE-WITH-CLAUDE.en.md`. Let `plugins/q-core/boot/SOURCE` end in `/releases/download/vX.Y.Z`. Teach the installers the version before this one: `PREV3` and `FROM` in `rust/crates/qsetup/src/cli.rs` with a new `data/sha-<version>.txt` (every file of `plugins/` at its tag, then the five files that an install has in `q-core/bin/`), and `$Prev3` in `tools/install/install-cli.ps1`. The upgrade part of `tools/release/e2e.sh` starts from that version too.
2. Build `q` on each system (Linux needs `musl-tools`; Windows needs Git Bash and the MSVC build tools; first `rustup target add <target>`):

```bash
bash tools/release/build.sh <folder outside the repository>
```

   It uses the Rust version of `.github/workflows/rust.yml`, keeps your folder names out of the program, and links the C runtime into `q-windows-x64.exe`. A plain `cargo build` does none of this. Without a machine for one of the systems, take the program from CI: section "Programs from CI".
3. Look into the two programs before anything else depends on them (private words, machine paths), and try them like a user (new install, upgrade from 3.1.0, 4.0.0, 4.1.0 and 4.2.0, rollback, blocked network, wrong SHA-256):

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- program-check <folder>/q-linux-x64 <folder>/q-windows-x64.exe
bash tools/release/e2e.sh <folder>
```

   A hit that is only two harmless texts side by side in the program is accepted by the owner, in the allow list outside the repository (`PRIVACY-GATE.md`). The location in that list is the file name of the program.
4. Write their SHA-256 into `plugins/q-core/boot/SHA256SUMS`, next to the lines of `q` and `SOURCE`. Two spaces stand between hash and name; the names are `q.exe` (Windows) and `linux-x64/q` (Linux). When `SOURCE` changed, write its line again too. Then write the manifests again and run the check:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- build-manifest --write
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms
```

5. Push the branch, open the PR. The workflow `release` builds both programs again from the commit; its step "SHA-256 against boot/SHA256SUMS" should say `same bytes`. A warning there means that `rust/` changed after the build (build again), or that the C compiler differs: on Linux build with the gcc of Ubuntu 24.04, on Windows take the program from CI.
6. Run the full-history scan again ("Before pushing v2").
7. Run the release check. It must pass before anything is published. It fails when a hash line is missing, when a hash is not the one of the file, and when a text still names another version:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms --release --tag vX.Y.Z --binary <folder>/q-linux-x64 --binary <folder>/q-windows-x64.exe
```

8. If the branch adds or changes a file in `.github/workflows/`, bring these files to `main` first, with a pull request of their own. The token of a workflow may not tag or merge a commit that brings workflow files `main` does not have.
9. Mark the release pull request as ready and start the workflow `publish` on `main`, on the Actions page or with:

```bash
gh api -X POST repos/mquan1192/ai-skills/actions/workflows/publish.yml/dispatches -f ref=main -f 'inputs[version]=X.Y.Z' -f 'inputs[pull]=<number>'
```

   It builds both programs again and compares their SHA-256 with `boot/SHA256SUMS`, runs the release check, and makes the zips and the licence texts. Then it waits. The summary of the run shows the commit and the files with their SHA-256. Up to here nothing is made on GitHub, and a run that is red is simply started again.
10. **The owner presses "Review deployments", "Approve and deploy".** Nobody else does, and no Claude session does it for the owner. This one approval covers the tag, the Release and the merge.
11. The workflow does the rest: it publishes the Release with its tag, installs both programs from the public address on Linux and Windows and, only when that works, merges the pull request into `main` with a merge commit. The release notes are made from the root CHANGELOG (`tools/release/publish.sh notes .` prints them). A red run: section "When the run is red".
12. Plugin tags `<plugin>--vX.Y.Z` are optional and made by hand: `claude plugin tag plugins/<plugin>`.
13. If a plugin was renamed, add a `renames` entry in `marketplace.json` (and keep `shared/rename-map.json` in line).

## The workflow `publish`: set up once

The approval is a rule of the GitHub environment `release`. The workflow refuses to start its work when the rule is missing. The owner sets it up under Settings, Environments, New environment:

1. Name: `release`.
2. Tick **Required reviewers**, add the owner, save. Leave **Prevent self-review** off, because the owner may start the run too.
3. **Deployment branches and tags**: Selected branches and tags, add `main`.

No secret is needed. The approval guards this workflow; it does not take write access away from anyone who has it. So a workflow that publishes in any other way is not merged.

## When the run is red

| Red job | State | What to do |
|---|---|---|
| `plan`, `program`, `pack` | Nothing is public | Correct the cause and start the workflow again |
| `publish` | Look whether the Release page shows `vX.Y.Z` | Not there: correct the cause, then "Re-run failed jobs" (the owner approves again) or a new run. There: read the log; "Re-run failed jobs" compares the files and goes on |
| `installed` | The Release is public, `main` is unchanged | The network was the cause: "Re-run failed jobs". Otherwise do not merge, see "When a release is broken" |
| `merge` | The Release is public and works, `main` is unchanged | Merge the pull request by hand, at once, with a merge commit |

Never press "Re-run all jobs" after the Release is public: `plan` refuses a tag that exists.

## By hand, when the workflow cannot run

The order is the same: Release, trial, merge.

1. Build the files from a fresh clone, not from a git worktree (its `.git` file, which holds a machine path, is left out of the zips in any case). `package --all` writes one zip per plugin, the zip of the whole repository and `SHA256SUMS.txt`; `licenses` writes the licences of everything that is linked into `q`. That file holds e-mail addresses of authors, so it goes on the Release and never into the repository:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- package --all --out <folder>
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- licenses --out <folder>/THIRD-PARTY-LICENSES.txt
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- scan-terms <file.zip> --terms "$AI_SKILLS_TERMS"
GITHUB_REPOSITORY=mquan1192/ai-skills VERSION=X.Y.Z bash tools/release/publish.sh notes . >notes.md
```

2. The owner makes the Release on the GitHub page: new tag `vX.Y.Z`, target the release branch, the notes, the two programs and all files of the folder.
3. Wait for the workflow `release` of the tag (about three minutes): its job `published` installs both programs from the public address. Red means: do not merge.
4. Merge the pull request with a merge commit. A squash or a rebase makes a new commit, and the tag would then name one that is not in `main`.

## Programs from CI

A push whose last commit message holds `[release-candidate]` makes the workflow `release` print each program as text in the log of its job, and test `q-video` on Windows with a real ffmpeg. To take a program out:

```bash
gh api repos/mquan1192/ai-skills/actions/jobs/<job id>/logs >job.log
sed 's/^[^ ]* //; s/\r$//' job.log | sed -n '/^BEGIN q-windows-x64.exe.gz$/,/^END q-windows-x64.exe.gz$/p' | sed '1d;$d' | base64 -d | gunzip >q-windows-x64.exe
```

Compare its SHA-256 with the one that the step "Build" printed.

## When a release is broken

- Never replace or delete a file of a published Release, and never move its tag: the SHA-256 is in git, so every machine would refuse the new file, or find none.
- Repair it with the next PATCH version: new hash lines, new `SOURCE`, new Release, then the merge.
- When that takes longer than users can wait: revert the merge commit on `main` with a PR (no force-push). `main` is then the version before. People who updated already go back with "Go back to the old version" in `UPGRADING.en.md`.
- Keep the older Releases and their zips.

## After release: install test

In an empty repository, install from the marketplace and run the plugin README section "✅ Check that it works":

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install <plugin>@qkit
```

Do it on Windows x64 and on Linux x64. Install `q-core` first and open a new session: the first start downloads the program. `/q-core:doctor` must show the line `program` as `OK`. Then type `/` and confirm the skill appears and behaves as the README says. If not, report to the owner; do not delete the tag or release yourself.
