[Tiếng Việt](README.md) · English

# [plugin icon] [plugin name]: [one sentence: what the plugin does, for whom]

Version [x.y.z] · Apache License 2.0 · One of the independent plugins of this repository. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | [one sentence, no unexplained terms] |
| Good for | [a common task the plugin helps with] |
| Not for | [the task most easily confused, and the plugin to use instead] |
| Runs by itself when | [hook or skill called by the model; none: "Never runs by itself"] |
| Writes to | [folders, files the plugin writes; read-only: "Writes nothing"] |
| Needs | Claude Code, Python 3.8 or later [, other] |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/[plugin]:[skill] [example]` | [what Claude does] | [a real result line, copied from a run] |

## 🔬 How it works inside

![Figure: main flow of the plugin](docs/img/[figure-name].en.svg)

Drawn from the spec of the same name (`docs/img/[figure-name].en.json`) with the `design` plugin; a flow figure may be a `mermaid` block.

1. [Step 1: which script runs, what it reads, what it writes]
2. [Step 2]
3. [Step 3]
4. [Step 4]

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `[name]` | [job] | [skill README](skills/[name]/README.en.md) |
| ⌨️ Typed only | skill `[name]` | [job] | [skill README](skills/[name]/README.en.md) |
| 🪝 Hook | `hooks/[name].py` | [when it prints, what] | [link] |
| 📜 Script | `scripts/[name].py` | [job] | [link] |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v[x.y.z].zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install [plugin name]@ai-skills`
3. [data setup step if the plugin needs one; otherwise "Open a new session."]

### ✅ Check that it works

- [ ] Open a new session and type `/[plugin]:[skill]`; you see [a visible result].
- [ ] [a second check if any, for example doctor prints `doctor: OK`]

### Uninstall

`/plugin uninstall [plugin name]@ai-skills` · [data left after uninstall and how to remove it].

## ⚙️ Configuration

| Key | Default | Meaning |
|---|---|---|
| `[key often changed]` | `[value]` | [meaning; at most 6 rows] |

Full table: [skill README or the plugin's `docs/`].

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | [number] | [command] |
| When used (`SKILL.md` body) | [number] | [command] |
| Hook (each print) | [number] | [command] |

## 🔒 Safety

- Network: [calls the network or not]
- Writes to: [folders]
- [at most 4 bullets]

## ⚠️ Known limits

- [at most 4 bullets]

## More details

<details>
<summary>Upgrade · Tests · License</summary>

[Upgrade from an older version, how to run the plugin's tests, license and third parties.]

</details>
