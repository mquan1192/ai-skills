[Tiếng Việt](ci.md) · English

# Automatic checks on GitHub (CI) for projects that use Q Kit

A page of the Q Kit [README](../../README.en.md). New in 4.0.0.

This page is for the owner of a repository whose project has the `q-flow` plugin installed. Q Kit supplies only a template and two check commands. Adding a workflow to the repository is the owner's decision; no Claude session does it on its own.

## What is in the package

| Item | Where | What it does |
|---|---|---|
| Workflow template | `plugins/q-flow/templates/ci/qkit-check.yml.example` | Runs on pull requests and on pushes to `main`; on `ubuntu-latest` and `windows-latest`; downloads `q` and checks its SHA-256, then runs `q flow ci-check`. The `.example` ending means it has no effect yet |
| `q flow ci-check` | The `q` command | Scans the whole project for keys (except ignored folders, the trash and logs) and runs the `gate.tests` commands. Writes nothing. Exit code 0 passes, 1 fails |
| `q flow repo-check` | The `q` command | Only reads the repository settings on GitHub through `gh api` (GET calls): auto-merge, delete branch after merge, branch rulesets, required checks of the default branch. Each item is `OK`, `WARN` or `UNKNOWN` |

## Steps for the repository owner

1. Put at least one test command in `gate.tests` of `.workflow/workflow.config.json`. With no tests, `ci-check` fails and prints how to fix it. To scan for keys only, add `--allow-no-tests` to the command in the template.
2. Run it on your machine: `q flow ci-check`. The last line must start with `ci-check: PASS`.
3. Copy the template to `.github/workflows/qkit-check.yml` in the project repository.
4. Pin each action to the full commit SHA, on the lines marked `pin` in the template. Remove the `setup-python` step if no `gate.tests` command uses Python.
5. Fill in `QKIT_VERSION`, `QKIT_SHA256_LINUX` and `QKIT_SHA256_WINDOWS` as the header of the template says: the CI machine has no `q`, so it downloads it from the GitHub Release and compares the checksum before the first run. Linux x64 and Windows x64 only.
6. Set the `qkit-check` job as a required check of the default branch (a branch ruleset on GitHub).
7. After you push, run `q flow repo-check` on a machine with `gh` to see whether the branch now requires this check.

The required job in the template deliberately has no `paths:` filter. With a filter, the required check may not run on a pull request, and that pull request stays stuck in a waiting state (G1, not verified). Add a filter only to jobs that are not required.

## `repo-check` and auto-merge

- `repo-check` needs a signed-in `gh` command (`gh auth status`). Without `gh`, or when GitHub returns 403 / 404, the item is `UNKNOWN` with a reason; the command does not guess.
- Exit code: 0 when every item is `OK`; 1 when any item is `WARN` or `UNKNOWN`.
- At autonomy level `standard`, a session merges on its own only when the `required_checks` item is `OK`: `q flow autonomy merge` returns `GO`. In every other case it returns `ASK` and the session asks the approver. At level `cautious` the session always asks.

## Not verified

Ten claims about GitHub have not been verified on a real repository: version 4.1.0 pushes no repository. The commands do not depend on the answer to any claim: `repo-check` reports only what it can read.

| Code | Claim |
|---|---|
| G1 | Auto-merge (`allow_auto_merge`, `gh pr merge --auto`) waits for the required reviews and checks; if a required check does not run, the pull request stays stuck |
| G2 | The option to delete the branch after merge (`delete_branch_on_merge`) |
| G3 | Rulesets on the main branch; private repositories on the Free plan may not be able to use them |
| G4 | Weekly Dependabot, auto-merge of patch updates |
| G5 | Actions minutes for private repositories on the Free plan |
| G6 | Environments limited by tag, keys only for the job that declares them |
| G7 | Artifact attestation, signing of releases |
| G8 | Reading settings with `gh api` |
| G9 | Key scanning and blocking on push |
| G10 | Merge queue |

The template has not run on real GitHub Actions.
