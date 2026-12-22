[Tiếng Việt](README.md) · English

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:1e1b4b,55:6b46c1,100:0f766e&height=190&section=header&text=Q%20Kit&fontSize=56&fontColor=ffffff&fontAlignY=36&desc=Skills%20for%20Claude%20Code%20%C2%B7%20alone%20or%20together&descSize=18&descAlignY=58" width="100%" alt="Q Kit · skills for Claude Code, alone or together" />

**Q Kit** is a set of skill plugins that helps Claude Code users look up project knowledge, change code, write, translate and review, with a process checked by machine. Written in Python (standard library), runs on Windows, macOS and Linux.

[![Release](https://img.shields.io/github/v/release/mquan1192/ai-skills?style=for-the-badge&label=release&color=6b46c1)](https://github.com/mquan1192/ai-skills/releases)
[![Claude Code](https://img.shields.io/badge/Claude_Code-plugin-D97757?style=for-the-badge&logo=claude&logoColor=white)](#-the-plugins)
[![Python](https://img.shields.io/badge/Python-0_network_calls-0f766e?style=for-the-badge&logo=python&logoColor=white)](#-technical-highlights)
[![Licence](https://img.shields.io/badge/Licence-Apache_2.0-555?style=for-the-badge)](LICENSE)

<img src="docs/img/qkit-hero.jpg" width="88%" alt="Q Kit: sample commands and plugin cards" />

</div>

> [!IMPORTANT]
> **Does the project already have ai-skills 2.x or Q Kit 3.0.1?** Claude: read [`UPGRADE-WITH-CLAUDE.en.md`](UPGRADE-WITH-CLAUDE.en.md) before you install or change anything, then follow the steps there.

## ⏱️ What it is for

| | |
|---|---|
| 📚 **Ask about the project** | Answers name their source page. Try `/q-kb:search what is the default port?` |
| 🔄 **Change code under control** | One card per task: with tests and a second look, no git needed. `/q-flow:card new fix-greeting` |
| ✍️ **Write and translate VI – EN – JA** | Mails, reports and translations get their numbers, dates and IDs compared again. `/q-write:translate` |
| 🎨 **Draw and present** | Diagrams, charts, slides, web UI, PDF. `/q-design:diagram flow sign-up process` |
| 🔍 **Review before sending** | Read-only, never edits: designs, documents, code changes. `/q-review:doc monthly-report.md` |
| 🛠️ **Debug and speed up** | Find the cause before the fix, measure before and after. `/q-code:debug test_total is wrong for an empty cart` |

No commands to remember: when your work matches a skill, Claude gets one reminder line with the right command; silence when nothing matches. Each plugin works alone; install several and they use each other.

### 🧩 The plugins

⚡ Claude calls it when the work matches · ⌨️ runs only when you type it · "off" means off by default.

| Plugin | What it does | Skills |
|---|---|---|
| ⚙️ [`q-core`](plugins/q-core/README.en.md) | Shared hook router, setup, install health check | ⌨️ `help`, `setup`, `doctor`, `status` |
| 📚 [`q-kb`](plugins/q-kb/README.en.md) | Project knowledge, answers with sources | ⚡ `search`, `index` · ⌨️ `update`, `request` |
| 🔄 [`q-flow`](plugins/q-flow/README.en.md) | Cards: gate, freeze, review, release | ⚡ `card` · ⌨️ `lead`, `team` |
| ✍️ [`q-write`](plugins/q-write/README.en.md) | Writing, translation, mail, terms, reports, talks | ⚡ `edit`, `translate`, `mail`, `glossary`, `report`, `present`, `digest` |
| 🎨 [`q-design`](plugins/q-design/README.en.md) | Web UI, slides, print pages, charts, diagrams | ⚡ `web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` (when you name the effect) · ⌨️ `extract` |
| 🔍 [`q-review`](plugins/q-review/README.en.md) | Read-only review: design, code, documents | ⚡ `design`, `code`, `doc` |
| 🛠️ [`q-code`](plugins/q-code/README.en.md) | Debugging, small checked changes, performance | ⚡ `change`, `debug` · ⌨️ `perf`, `script`, `rust`, `go`, `port` |
| 🧱 [`q-lab`](plugins/q-lab/README.en.md) | Skill workshop | ⌨️ `new`, `lint`, `eval`, `import`, `pack` |
| 🔬 [`q-research`](plugins/q-research/README.en.md) · off | Research documents and the web, compare, brief | ⌨️ `docs`, `web`, `compare`, `brief` |
| ⚡ [`q-motion`](plugins/q-motion/README.en.md) · off | GSAP motion with a linter | ⌨️ `gsap` |
| 📦 [`q-video`](plugins/q-video/README.en.md) · off | Video from HTML scenes: script, cut, subtitles, render | ⌨️ `script`, `cut`, `subtitle`, `render` |

## 🔬 Technical highlights

| Problem | Approach | Measured result | Source |
|---|---|---|---|
| 🪝 **Many plugins listen to one event** | One router answers for the whole set and prints at most one reminder line; an error or more than 2 seconds means silence | 1,407.8 → 332.8 ms per prompt (median of 20 runs, one machine, 2026-12-14) | [`auto.py`](shared/aiskills/auto.py) · [data](docs/img/h14-hook.en.csv) |
| ✍️ **Translate without breaking facts** | A script extracts numbers, dates, times and IDs from source and translation and compares them; it reads Vietnamese, English and Japanese date forms | One wrong date gives exit code 1 (example below) | [`fact_check.py`](plugins/q-write/skills/edit/scripts/fact_check.py) |
| ✅ **Checkers you can trust** | Red proof: break the code on purpose; the tests must fail before they are trusted | `q-lab`: 112 of 112 planted defects caught (2026-12-22) | [`red_proof_lab.py`](plugins/q-lab/tests/red_proof_lab.py) |
| 📏 **Many skills, little context** | A session preloads only short descriptions; going over the character cap fails the check | 4,908 / 5,000 always-loaded description characters (2026-12-22) | [`budget_check.py`](tools/budget_check.py) |
| 📦 **Install without losing edited files** | Three-way SHA-256 comparison, backup before writing, automatic undo on a failure half-way | Tests compare every byte after a rollback | [`installer_core.py`](shared/aiskills/installer_core.py) · [test](tools/tests/test_installer_core.py) |
| 🔒 **Print PDF without the network** | The installed browser runs with DNS mapped to "not found" and an unusable proxy | A page that needs the network stops the run; no file is written | [`html_to_pdf.py`](plugins/q-design/skills/print/scripts/html_to_pdf.py) |

![The q-core router: a Claude Code event, one router process reads state and rules, prints one reminder line on a match, stays silent on no match or an error](docs/img/h11-router.en.svg)

The router calls no model and stores no prompt. More technology, techniques and measurements: [`docs/guide/internals.en.md`](docs/guide/internals.en.md).

## Status

| Item | Now (measured 2026-12-22) |
|---|---|
| Stage | In use and released; the latest version is in the badge at the top |
| Available | 11 plugins, 49 skills: 21 model-invoked, 28 typed-only; install, upgrade, rollback; a portable bundle for Windows x64 |
| Experimental | The Go router `q.exe` (Python is the fallback); the React components of `liquid-glass`, not compiled or run yet |
| Not available | A folder installer for `q-code` and `q-review`: use them as plugins |

Changes by version: [`CHANGELOG.md`](CHANGELOG.md).

## 📜 Example command

The source says delivery on 15/01/2027; the Japanese translation says the 16th by mistake:

```text
$ python plugins/q-write/skills/edit/scripts/fact_check.py source.md output.md
fact_check: FAIL; 1 missing, 1 added, 0 hint(s); facts: source 4, output 4; languages vi -> ja; mode keep
ADDED date "2027年1月16日" (output line 1): not in the source. Fix: remove it, or name its source
MISSING date "15/01/2027" (source line 1): not in the output. Fix: copy it from the source, or tell the approver it was changed on purpose
```

## 📦 Try it

Needs: Claude Code, Python 3.8 or newer (`q-kb` needs 3.10), Git Bash on Windows. No admin rights. Type in Claude Code:

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install q-core@qkit
/plugin install q-write@qkit
```

Open a new session and type `/q-core:doctor`: no `FAIL` line means it works. Install from a zip, without Python or without plugin support: [`docs/guide/install.en.md`](docs/guide/install.en.md).

## ⚙️ Operation

| Task | Command or place |
|---|---|
| Upgrade | Give Claude the sentence in [`UPGRADE-WITH-CLAUDE.en.md`](UPGRADE-WITH-CLAUDE.en.md), or run `tools/install/upgrade.ps1 -Target <project>` (dry run; `-Apply` writes) |
| Roll back | `tools/install/upgrade.ps1 -Target <project> -Rollback`, then add `-Apply`. Do not remove the marketplace by hand: that deletes the plugins' data |
| Check the install | `/q-core:doctor` |
| See and switch reminder lines | `/q-core:status` · [`docs/guide/auto.en.md`](docs/guide/auto.en.md) |
| Shared settings | `.qkit.json` at the project root · [the keys](docs/guide/internals.en.md#shared-configuration) |

## 🧱 Layout

| Path | What it is |
|---|---|
| `plugins/<plugin>/` | Each plugin, self-contained: skills, hooks, installer, tests, README |
| `shared/` | The one source of shared parts, copied into each plugin |
| `tools/` | Checks, packaging, upgrade |
| `docs/` | Guides, figures, maintainer rules |

## ✅ Check before a merge

```bash
python -I -B tools/check.py   # exit code 0 means passed
```

## Documents

| You need | See |
|---|---|
| Install, portable bundle, hooks on Windows | [`docs/guide/install.en.md`](docs/guide/install.en.md) |
| Upgrade from an old version, old and new names | [`UPGRADING.en.md`](UPGRADING.en.md) |
| Comparison with public skill sets | [`docs/guide/compare.en.md`](docs/guide/compare.en.md) |
| Contributing, the check steps | [`CONTRIBUTING.en.md`](CONTRIBUTING.en.md) |
| Rules for Claude | [`CLAUDE.md`](CLAUDE.md) |

## ⚠️ Limits

- Claude Code only.
- Without `bash`, Python or `q-core` the skills still work; only the reminder lines are missing.
- `deck`, `print` and `q-video` need Edge or Chrome; without one they stop with exit code 3.
- Hook timings come from one machine and only compare versions.

## Licence

[Apache-2.0](LICENSE). Third parties: [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md). Copyright 2026 ai-skills contributors.
