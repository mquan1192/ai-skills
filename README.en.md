[Tiếng Việt](README.md) · English

<div align="center">

<img src="https://capsule-render.vercel.app/api?type=waving&color=0:1e1b4b,55:6b46c1,100:0f766e&height=190&section=header&text=Q%20Kit&fontSize=56&fontColor=ffffff&fontAlignY=36&desc=Skills%20for%20Claude%20Code%20%C2%B7%20Windows%20and%20Linux&descSize=18&descAlignY=58" width="100%" alt="Q Kit · skills for Claude Code, Windows and Linux" />

**Q Kit** is a set of skill plugins that helps Claude Code users look up project knowledge, write code, write, translate and review, with a process checked by machine. Written in Rust, runs on Windows and Linux, on a computer or in a cloud session.

[![Release](https://img.shields.io/github/v/release/mquan1192/ai-skills?style=for-the-badge&label=release&color=6b46c1)](https://github.com/mquan1192/ai-skills/releases)
[![Claude Code](https://img.shields.io/badge/Claude_Code-plugin-D97757?style=for-the-badge&logo=claude&logoColor=white)](#-the-plugins)
[![Rust](https://img.shields.io/badge/Rust-one_program-8a1c12?style=for-the-badge&logo=rust&logoColor=white)](#-technical-highlights)
[![Licence](https://img.shields.io/badge/Licence-Apache_2.0-555?style=for-the-badge)](LICENSE)

<img src="docs/img/qkit-hero.jpg" width="88%" alt="Q Kit: sample commands and plugin cards" />

</div>

> [!IMPORTANT]
> **macOS and Linux arm64 stay on 3.1.0**: [how to pin the version](UPGRADING.en.md#stay-on-310). **Does the project have an older version?** Claude: read [`UPGRADE-WITH-CLAUDE.en.md`](UPGRADE-WITH-CLAUDE.en.md) before you install or change anything.

## ⏱️ What it is for

| | |
|---|---|
| 📚 **Ask about the project** | Answers name their source page. `/q-kb:search what is the default port?` |
| 🛠️ **Write Rust and other languages** | Rules with codes that arrive when Claude opens the file; checks with the real tools; porting. `/q-code:rust add an export command` |
| 🔄 **Change code under control** | One card per task: with tests and a second look, no git needed. `/q-flow:card new fix-greeting` |
| ✍️ **Write and translate VI – EN – JA** | Mails, reports and translations get their numbers, dates and IDs compared again. `/q-write:translate` |
| 🎨 **Draw and present** | Diagrams, charts, slides, web UI, PDF. `/q-design:diagram flow sign-up process` |
| 🔍 **Review before sending** | Read-only, never edits. `/q-review:doc monthly-report.md` |

No commands to remember: when your work matches a skill, Claude gets one reminder line that names the command; silence when nothing matches. For a code file the router hands Claude the whole text of the skill for that language or framework, in sub-agents too. The reminders to look in the KB and to review before sending are off at first: `q auto on kb-first`, `q auto on review`; [see and switch](docs/guide/auto.en.md).

### 🧩 The plugins

⚡ comes by itself when the work matches ("by file", "by word": the router brings it with the right kind of file or word, and you can type it too) · ⌨️ runs only when you type it · "off" stays off after the install; turn it on with `claude plugin enable <plugin>@qkit`.

| Plugin | What it does | Skills |
|---|---|---|
| ⚙️ [`q-core`](plugins/q-core/README.en.md) | Reminder router for the whole set, setup, install check | ⌨️ `help`, `setup`, `doctor`, `status`, `learn` |
| 📚 [`q-kb`](plugins/q-kb/README.en.md) | Project knowledge, answers with sources; users, tests and decisions of a piece of code before you change it; a project map page (beta) | ⚡ `search`, `index` · ⌨️ `update`, `request` |
| 🔄 [`q-flow`](plugins/q-flow/README.en.md) | Code changes by card; tasks shared by several sessions; clear requirements; project plans | ⚡ `card` · ⌨️ `tasks`, `require` (beta), `plan` |
| ✍️ [`q-write`](plugins/q-write/README.en.md) | Writing, translation, mail, terms, reports, talks; transcripts of recordings | ⚡ `edit`, `translate`, `mail`, `glossary`, `report`, `present`, `digest`; by word: `transcribe` |
| 🎨 [`q-design`](plugins/q-design/README.en.md) | Web UI, slides, print pages, charts, diagrams | ⚡ `web`, `deck`, `print`, `chart`, `diagram`; by word: `liquid-glass` · ⌨️ `extract` |
| 🔍 [`q-review`](plugins/q-review/README.en.md) | Read-only review: design, code, documents, security; objections to a plan | ⚡ `design`, `code`, `doc`; by word: `challenge` (beta) · ⌨️ `security`, `spec-mine` (beta) |
| 🛠️ [`q-code`](plugins/q-code/README.en.md) | Rust first; debugging, small changes, performance, porting | ⚡ `rust`, `change`, `debug`; by file: `go`, `cpp`, `script`; by word: `test` (beta) · ⌨️ `port`, `perf`, `rattle` (beta) |
| 🧱 [`q-lab`](plugins/q-lab/README.en.md) · off | Skill workshop | ⌨️ `new`, `lint`, `eval`, `import`, `pack` |
| 📜 [`q-lang`](plugins/q-lang/README.en.md) | Rules for 12 other languages | ⚡ by file: `html`, `css`, `javascript`, `typescript`, `python`, `csharp`, `java`, `kotlin`, `swift`, `php`, `sql`, `zig` (beta) |
| 🧩 [`q-stack`](plugins/q-stack/README.en.md) | Rules by framework family (beta) | ⚡ by file: `frontend`, `backend`, `mobile`, `data`, `infra` |
| 🔬 [`q-research`](plugins/q-research/README.en.md) · off | Research documents and the web; compare, brief | ⌨️ `web`, `compare` |
| ⚡ [`q-motion`](plugins/q-motion/README.en.md) · off | GSAP motion with a linter | ⚡ by file, by word: `gsap` |
| 📦 [`q-video`](plugins/q-video/README.en.md) · off | Video from HTML scenes: script, cut, subtitles, render | ⚡ by file: `subtitle` · ⌨️ `script`, `cut`, `render` |

## 🔬 Technical highlights

| Problem | Approach | Measured result | Source |
|---|---|---|---|
| 🪝 **The right reminder without a delay** | One Rust process answers for every plugin; an error or more than 2 seconds means silence | 13.5 ms per reminder (median of 20 runs, one Linux machine, 2026-12-22) | [`router.rs`](rust/crates/qhook/src/router.rs) · [data](docs/guide/internals.en.md#hook-time) |
| 🔒 **Download the program safely** | Detects Windows or Linux, downloads one file, compares its SHA-256 with the value in the plugin | A file that differs is not installed; the current one stays | [`q-boot.sh`](plugins/q-core/boot/q-boot.sh) · [test](rust/crates/qsetup/tests/boot.rs) |
| 📜 **Code rules that can be checked** | Every rule has a code, level, version and source; a scan command points at places to read again | 473 rules for 15 languages, 107 of them for Rust (2026-12-30) | [`shared/rules/`](shared/rules/SOURCES.md) |
| ✍️ **Translate without breaking facts** | Extracts numbers, dates, times and IDs from both texts and compares them; reads the date forms of three languages | One wrong date gives exit code 1 (example below) | [`fact_check.rs`](rust/crates/qwrite/src/fact_check.rs) |
| 📏 **Many skills, little context** | A session preloads only the short descriptions of model-invoked skills; 73 skills but only 21 descriptions; going over the cap fails the check | 5,189 / 5,200 characters (2027-01-01) | [`budget.json`](tools/budget.json) |
| 📦 **Upgrade without losing edited files** | Three-way SHA-256 comparison, backup before writing, automatic undo on a failure half-way | Tests compare every byte after a rollback | [`qsetup`](rust/crates/qsetup/src) · [test](rust/crates/qsetup/tests/setup.rs) |

![The q-core router: a Claude Code event, one router process reads state and rules, prints one reminder line or the whole skill on a match, stays silent on no match or an error](docs/img/h11-router.en.svg)

The router uses no network, calls no model and stores no prompt. The `q-core` starter does use the network: the first session downloads `q` from the GitHub Release; set `QKIT_BOOT=off` to turn it off. Details and more measurements: [`docs/guide/internals.en.md`](docs/guide/internals.en.md).

## Status

| Item | Now (measured 2027-01-01) |
|---|---|
| Available | 13 plugins, 73 skills: 21 model-invoked, 26 by file or word, 26 typed-only; 2,307 Rust tests pass on Linux |
| Beta | `q-stack`, `q-lang:zig`, `q-flow:require`, `q-review:challenge`, `q-review:spec-mine`, `q-review:security`, `q-code:test`, `q kb overview`, `q-code:rattle` ([Rattle](https://github.com/anthropics/rattle) is a research language, Linux x64 only) |
| Not measured | Hook time on Windows |

What was not checked in each version, and the changes by version: [`CHANGELOG.md`](CHANGELOG.md).

## 📜 Example command

The source says delivery on 15/01/2027; the Japanese translation says the 16th by mistake:

```text
$ q write fact-check source.md output.md --ui en
fact_check: FAIL; 1 missing, 1 added, 0 hint(s); facts: source 4, output 4; languages vi -> ja; mode keep
ADDED date "2027年1月16日" (output line 1): not in the source. Fix: remove it, or name its source
MISSING date "15/01/2027" (source line 1): not in the output. Fix: copy it from the source, or tell the approver it was changed on purpose
```

## 📦 Try it

Every plugin needs `q-core`; Claude Code installs it with the first one. Needs: Claude Code on Windows x64 (with Git for Windows) or Linux x64. No Python, no admin rights.

```text
/plugin marketplace add mquan1192/ai-skills
/plugin install q-core@qkit
/plugin install q-code@qkit
/plugin install q-lang@qkit
/plugin install q-stack@qkit
```

Open a new session: `q-core` detects the system, downloads the program `q` (about 18 MB, once) and checks its SHA-256. Type `/q-core:doctor`; the line `program` with `OK` means it works.

**Cloud session:** add the install commands to the setup script of the environment; the network must reach `github.com` and `release-assets.githubusercontent.com`. The lines to copy, machines without a network, one setup for a team: [`docs/guide/install.en.md`](docs/guide/install.en.md).

## ⚙️ Operation

| Task | Command or place |
|---|---|
| Upgrade | `claude plugin marketplace update qkit`, then `claude plugin update q-core@qkit` and each plugin. From 2.x or an old installer: [`UPGRADING.en.md`](UPGRADING.en.md) |
| Install and roll back per project | `q setup plan`, `apply`, `rollback` |
| Check the install | `/q-core:doctor` |
| See and switch reminder lines | `/q-core:status` · [`docs/guide/auto.en.md`](docs/guide/auto.en.md) |
| Claude remembers how you work | `/q-core:learn` · [`docs/guide/learn.en.md`](docs/guide/learn.en.md) |
| Shared settings | `.qkit.json` at the project root · [the keys](docs/guide/internals.en.md#shared-configuration) |

## 🧱 Layout

| Path | What it is |
|---|---|
| `plugins/<plugin>/` | Each plugin: skills, reference pages, README |
| `rust/` | Source of `q` (what users run) and `qdev` (the checks) |
| `shared/rules/` | Rule packs by language, with sources |
| `docs/` | Guides, figures, maintainer rules |

## ✅ Check before a merge

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check   # exit code 0 means passed
```

## Documents

| You need | See |
|---|---|
| Comparison with public skill sets | [`docs/guide/compare.en.md`](docs/guide/compare.en.md) |
| `q` in CI | [`docs/guide/ci.en.md`](docs/guide/ci.en.md) |
| Contributing, the check steps | [`CONTRIBUTING.en.md`](CONTRIBUTING.en.md) |
| Rules for Claude | [`CLAUDE.md`](CLAUDE.md) |

## ⚠️ Limits

- Made for Claude Code on Windows x64 and Linux x64 only.
- While `q` is not downloaded, the hooks stay silent; skills say which checks did not run.
- PDF export and video rendering need an installed Edge or Chrome; video also needs ffmpeg.

## Licence

[Apache-2.0](LICENSE). Third parties: [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md). Copyright 2026 ai-skills contributors.
