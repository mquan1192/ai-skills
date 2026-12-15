[Tiếng Việt](UPGRADING.md) · English

# Upgrading Q Kit (formerly ai-skills)

## To 3.0.1

3.0.1 is the first release of Q Kit; 3.0.0 was not released. The sections "From 2.3.1 or 2.4.0 to 3.0.0" below apply to 3.0.1 (the new names are the same). Three ways up with a script, dry run first and `-Apply` after, with a rollback that restores the exact bytes: `tools/install/install-i3.ps1` in the zip `ai-skills-v3.0.1.zip`, guide `tools/install/README.md` (Vietnamese, English summary at the top).

| The machine has | Command (dry run; add `-Apply` to install) |
|---|---|
| No ai-skills | `pwsh -NoProfile -File tools\install\install-i3.ps1 -Target <project> -From fresh` |
| ai-skills 2.4.0 unzipped, declared in the project `.claude/settings.json` | `... -From 2.4.0` |
| ai-skills 2.3.1 in `.claude/ai-skills/v2.3.1` | `... -From 2.3.1` |

A 2.4.0 added with `claude plugin marketplace add` (not in `settings.json`): the script stops with exit 1; follow the steps below by hand.

**The Go router runs first (experimental; red proof 24/24), Python is the fallback.** The `q-core` zip ships `go/bin/q.exe` (Go 1.27.5; SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957` in `SHA256SUMS.txt`). On Windows the first hook checks the SHA-256 and `q.exe --selftest`; when both pass, `q.exe` answers the next hooks. A missing `q.exe`, an unknown SHA-256, a failing selftest or a failing run lets Python answer and blocks nothing. To turn Go off: `QKIT_ROUTER=python` or a file `go/bin/q.exe.off`. `hooks/hooks.json` needs no hand edit.

## From 2.3.1 or 2.4.0 to 3.0.0

Release 3.0.0 renames the whole set to **Q Kit** (it was ai-skills). The 18 older skills keep their content; the upgrade is a rename plus one new base plugin, `q-core`. The steps are the same from 2.3.1 and from 2.4.0. The sections from "Routes to 2.3" down keep the names of their time.

Marketplace `ai-skills` → `qkit`; every plugin gets the prefix `q-`. The rows come from `shared/rename-map.json` (`"since": "3.0.0"`).

| Old plugin | New plugin | New commands | Note |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | skill names unchanged |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | skill names unchanged |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` becomes **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` becomes **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | skill names unchanged |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | skill names unchanged |

Easy to mix up: `/q-write:report` is a **new** skill (wording and part order of a report), while the PDF report skill `design:report` is now `/q-design:print`; `/writing-style:check translate` is gone, use `/q-write:translate`; the `enabledPlugins` keys change from `<plugin>@ai-skills` to `q-<plugin>@qkit`. The old names stay in `rename-map.json` until 3.1.0. A plugin install shows only the new names at once. A folder install keeps the 2.x folder names (`kb-search`, `flow-card`, `design-web`, `writing-style-check`), only `design-report` becomes `design-print`; the map names the real folder in the key `folder`, with no redirect skill.

### Steps

1. Close the Claude Code sessions open in the project.
2. Unzip 3.0.0 into a **new** folder. Do not unzip over the folder of the old version: you need it if you go back.
3. Remove the old plugins, then the old marketplace: `claude plugin uninstall <plugin>@ai-skills` for each plugin in use, then `claude plugin marketplace remove ai-skills`. Do not keep `ai-skills` and `qkit` on together: each command would exist twice (for example `/kb:search` and `/q-kb:search`) and the reminder lines would print twice.
4. Add the new marketplace and install: `claude plugin marketplace add <3.0.0 folder>`, then `claude plugin install q-core@qkit` and `claude plugin install q-<plugin>@qkit` for each plugin you need.
5. If the project turns plugins on in the shared `.claude/settings.json`: change each key `<plugin>@ai-skills` to `q-<plugin>@qkit` (for example `kb@ai-skills` → `q-kb@qkit`).
6. Open a new session and type `/q-core:doctor` (read-only). No `FAIL` line means you are done.
7. Keep the old version's folder until you have used 3.0.0 for a few days without going back, then delete it.

From 3.0.1 a fresh install and the upgrade from 2.4.0 also work with the script (section "To 3.0.1"); all three ways and the rollback were checked on test folders.

New in 3.0.0:

| Group | What | Default |
|---|---|---|
| Documents, slides | `/q-design:deck`, `/q-write:present`, `/q-write:report`, `/q-review:doc` | on |
| Writing | `/q-write:translate`, `/q-write:mail`, `/q-write:glossary` | on |
| Base | `q-core`: `help`, `setup`, `doctor`, `status` | on, typed only |
| Skills that need outside tools | `/q-code:perf`, `:rust`, `:go`, `:port`; `/q-design:extract` | in an enabled plugin, typed only |
| Optional plugins | `q-lab`, `q-motion`, `q-video`, `q-research` | **off**, typed only |

The four optional plugins carry the tag `optional` in `marketplace.json` and run only after you install them: `claude plugin install q-video@qkit` (same for the others), then a new session. Tools they need: ffmpeg and Edge or Chrome (`q-video`), Node.js (`q-motion`), Node.js and playwright-cli (`/q-design:extract`), Rust or Go (`/q-code:rust`, `:go`, `:port`). PATH is never changed.

Optional parts:

- **Go router.** From 3.0.1 the Go router runs first with Python as the fallback (section "To 3.0.1"); do not point `hooks/hooks.json` at `q.exe` directly, that drops the fallback. With Go installed, rebuild `q.exe` with `go/build.ps1 -Go <go.exe>`; a build whose SHA-256 differs from the release lets Python answer. Measured on one heavily loaded machine (20 runs, median), the Go build answers 1.3–2.1 s per event sooner than the direct Python call; a relative figure only. The `router` step of doctor has one more line that says which router answers.
- **e5 model.** `q-kb` searches by keyword as before. The model multilingual-e5-small (268 MB) is not shipped and is off by default; placement and on / off are in `docs/semantic-model.en.md` of the plugin. `python setup/model_check.py --root <project>` prints one state line, `OFF`, `ABSENT`, `READY` or `BROKEN` (only `BROKEN` exits 1). A model that is absent or cannot run gives the keyword result.

PDF and frame capture (`deck`, `print`, `q-video`) use the Edge or Chrome installed on the machine; no browser is shipped. No browser, or one that prints nothing in headless mode: the command stops with exit code 3 and one line; open the HTML file in a browser and print to PDF by hand.

### Going back

1. Remove the new plugins, then the marketplace: `claude plugin uninstall q-<plugin>@qkit` for each plugin (including `q-core`), then `claude plugin marketplace remove qkit`.
2. Add the old version's unzipped folder again (2.3.1 or 2.4.0): `claude plugin marketplace add <old folder>`, then `claude plugin install <plugin>@ai-skills` for each plugin. If the old folder was deleted, unzip the old zip again.
3. If you changed keys in `.claude/settings.json` in step 5, change them back to `<plugin>@ai-skills`.
4. Open a new session. Files the skills made (reports, slides, glossaries) are not touched.

## From 2.3.x to 2.4.0

No skill is renamed. Plugin install: `claude plugin marketplace remove ai-skills`, `claude plugin marketplace add <unzipped ai-skills-v2.4.0.zip folder>`, then `claude plugin install <plugin>@ai-skills` for each plugin in use, and a new session. Do not use `claude plugin marketplace update` / `claude plugin update` when the marketplace folder changes with the version: the CLI keeps the old path, the command fails and the plugin stays at the old version. Folder install (`kb`, `flow`, `design`): run `python setup/install.py --target <project folder>` again (dry run), add `--apply` to write; then doctor. To go back, install the 2.3.1 zip the same way.

Check results that can differ: `report_check.py` rules H13–H17 may `FAIL` an HTML report made with 2.3.1 (fix it, or waive a tier-2 rule with a reason of at least 10 characters in `<meta name="report-check-waive">`; tier 1 is never waived; a missing meta block is only `CHECK`). Web gates have IDs and tiers; "Effects gate n" / "Landing gate n" stay as aliases until 2.5.0. Review and debug reports use the section "Not reviewed, with reason"; the old "NOT CHECKED" heading gives a `CHECK` for one version. `fact_check.py --mode summary` also checks file names and quotes.

## Routes to 2.3

Each older version has its own route; every route ends with doctor. The steps, how to go back and what each doctor line means are in Vietnamese in [`UPGRADING.md`](UPGRADING.md); this page holds the overview and the skill names that change in 2.3.

<!-- diagram made by diagram.py from h3-upgrade.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From your version to 2.3"
---
flowchart TD
    q{"Which version now?"}
    v1["Version 1 (q-… names)<br/>• migrate.py, dry run<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 folder copy<br/>• install.py --apply"]
    vplug["Installed as plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Done"])
    warn["WARN lines: UPGRADING.md § 6 (VI)"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"yes"| done
    ok -->|"no"| warn
```

The old → new names of version 1 are in `shared/rename-map.json`.

## Skill names that change in 2.3

From 2.3 the skill names are shorter and all have the form `<plugin>:<skill>`. The old names no longer work and no redirect skill is kept; doctor (the `rename` line) lists old names still in use in the project. The table comes from the `"since": "2.3.0"` rows of `shared/rename-map.json`; the folder column is the name in a folder install.

| Old name (2.0 to 2.2) | 2.3 name | Folder in a folder install |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | unchanged |
| `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | unchanged |
| `writing-style:writing-style` (the old Check mode) | `writing-style:check` (mode `audit`) | `writing-style` → `writing-style-check` |
| `code:tool` | `code:script` | none (plugin install only) |
