[Tiếng Việt](README.md) · English

# q-motion: web animation with GSAP, safe and machine-checked

Version 4.0.0 · Apache License 2.0 · One of the independent plugins of the Q Kit bundle. Overview of the whole bundle: [root README](../../README.md) (in a zip: the README that comes with the zip files). New in 3.0.0, **off by default**: turn it on when needed.

## 🪪 Plugin card

| Item | Content |
|---|---|
| 🎯 What it does | Helps Claude write web animation with GSAP the right way: smooth, stoppable, respectful of users who choose reduced motion |
| 👤 Good for | A timeline, a scroll scene (ScrollTrigger), animation in React, or a review of an animation file |
| 🚫 Not for | A simple CSS effect or a UI design decision: use `/q-design:web` |
| ⌨️ Runs by itself when | Never. The `gsap` skill runs only when you type `/q-motion:gsap`, so it costs no context when you do not use it |
| 💾 Writes where | Writes nothing (the lint only reads files) |
| 🧰 Needs | Claude Code, the `q` command of Q Kit 4.0; gsap installed in your own project. The lint needs neither Python nor Node |

| Skill | Try typing | You get |
|---|---|---|
| `gsap` | `/q-motion:gsap audit src/Hero.jsx` | Lint result, each line explained and fixed |
| `gsap` | `/q-motion:gsap scroll` | A scroll scene with `registerPlugin`, reduced motion, cleanup |

Renamed in 3.0.0: new plugin, no old name.

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-motion:gsap audit src/Hero.jsx` | Runs `q motion gsap-lint` and explains each line | `gsap_lint: OK (0 FAIL, 1 CHECK in 1 file(s))` |
| `/q-motion:gsap write` plus "reveal a list of cards one by one" | Writes one small tween or timeline, adds `gsap.matchMedia` and cleanup | Code that animates only `x`, `y`, `scale`, `opacity` |
| `/q-motion:gsap scroll` plus "reveal on scroll" | Reads `references/scrolltrigger.md`, registers the plugin | No `markers: true` left |
| `/q-motion:gsap react` | Uses `useGSAP` or `gsap.context` | Unmounting the component reverts the animation |
| Direct lint: `q motion gsap-lint src --json` | Prints every finding as JSON | `status`, `fail`, `check`, `findings[]` |

## 🔬 How it works inside

**Flow:** read the project (framework, how gsap is installed, motion tokens) → write the smallest part by `references/` → always add reduced motion and cleanup → run the lint → hand over with what was not measured.

**Technology:** the lint is the command `q motion gsap-lint` of the `q` program. It only reads files (`.js .jsx .ts .tsx .mjs .html .htm .vue .svelte`), does not run the page, makes no network call. One extra test uses Node (see the checks).

**Hard techniques in the lint:**

- 🔎 **8 coded rules** G01–G08, two levels: FAIL (exit code 1) and CHECK (needs a look).

| Rule | Level | Catches |
|---|---|---|
| G01 | CHECK | A tween animates `width`, `height`, `top`, `left`, `margin*`, `padding*` |
| G02 | CHECK | The file animates but has no `prefers-reduced-motion` or `matchMedia` |
| G03 | FAIL / CHECK | ScrollTrigger used without `registerPlugin`; only CHECK when gsap comes from a shared module of the project, where it may be registered |
| G04 | CHECK | `useEffect` animates with no cleanup; `useGSAP` with a listener or timer but no `contextSafe` |
| G05 | FAIL | gsap loaded from a URL or `gsap@latest`; a link to the documentation is fine |
| G06 | CHECK | `repeat: -1` and nothing in the file can stop it |
| G07 | CHECK | `duration` above 2 seconds, except with `scrub` |
| G08 | CHECK | `markers: true` left in |

- 🧹 **Comments are blanked before scanning, line numbers kept.** `blank_comments()` walks the text character by character, tracks whether it is inside a `"` `'` `` ` `` string, and replaces `//`, `/* */`, `<!-- -->` with spaces but keeps the newlines. So `// duration: 5` raises nothing and line numbers stay right.
- 🧮 **Cutting exactly the tween call.** `matching_paren()` counts parentheses and skips those inside strings, so G01 looks only at properties inside `gsap.to(...)`, not a `width:` elsewhere. Timeline variable names (`tl = gsap.timeline()`) are learned by regex so `tl.to(...)` is caught too.
- 🔇 **Turn off one rule with a comment.** Write `// gsap-lint: ignore G07` on the same line or the line just above; several codes are allowed (`ignore G01, G07`). The comment is read from the original text, so it works even though comments are blanked for scanning. Give the reason in the hand-over.
- 🧪 **Red proof by mutation** (`tests/red_proof_gsap_lint.py`): copy the plugin to a temporary folder, change exactly one line of the earlier Python script (switch off G01, G02 and so on, read comments as code, ignore the ignore comment), rerun the tests and require them to go **red**. There are 10 mutants; the tests count as trustworthy only when all 10 are caught.
- 📜 **References with a licence.** `references/gsap-skills/` holds 8 GSAP notes and `llms.txt` from GreenSock (MIT, original `LICENSE` kept); only the frontmatter was removed, the body is unchanged. The other `references/*.md` files are written fresh.

- 🎚️ **Rules a machine cannot check** are in the skill: a pause control for motion longer than 5 seconds (WCAG 2.2.2), no flashing (2.3.1), motion that can be switched off (2.3.3), and splitting Vietnamese and Japanese text with SplitText.

Design limits of the lint: pattern-based, per file. G06 passes when anything in the file could stop the loop; G01 sees only object literals written inside the call.

## 🧱 Components

| Type | Component | Job | Details |
|---|---|---|---|
| ⌨️ Typed | skill `gsap` | write and review GSAP animation | [skill README](skills/gsap/README.en.md) |
| 📜 Command | `q motion gsap-lint` | check animation files | [rule table](skills/gsap/references/lint-rules.md) |
| 📚 Reference | `skills/gsap/references/` | core, scrolltrigger, react, performance, lint-rules, `gsap-skills/` | [core](skills/gsap/references/core.md) |

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>`
2. `/plugin install q-motion@qkit`
3. Turn the plugin on (it is off by default), then open a new session.

### ✅ Checks that were run

On 22/12/2026, on Linux with GSAP 3.15.1 and Chromium: every rule of `q motion gsap-lint` that changed in 4.0.0 was run on a sample; the SplitText rules for Vietnamese (NFC, NFD) and Japanese were tried in the browser.

On 14/12/2026, from the repository root, for the Python version of the lint:

- ✅ `python -I -B -m unittest discover -s plugins/q-motion/tests -p "test_*.py"`: 14 tests, `OK`, 1 skipped (Node smoke test, needs `GSAP_NODE_EXE` and `GSAP_NODE_MODULES`).
- ✅ The Node smoke test was run once on its own with those two variables: gsap loads, test `ok`, nothing skipped.
- ✅ `python -I -B plugins/q-motion/tests/red_proof_gsap_lint.py`: 10/10 mutants caught, result `OK`.

### Remove

`/plugin uninstall q-motion@qkit`. The plugin creates no data in the project.

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill description) | 0 (the skill sets `disable-model-invocation: true`) | `python -I -B tools/budget_check.py` |
| When the skill is called (`SKILL.md`) | about 5,700 | `wc -c plugins/q-motion/skills/gsap/SKILL.md` |

`references/` files load only when a mode needs them.

## 🔒 Safety

- No network call and no package install; gsap comes from the copy installed in the project. The skill forbids loading gsap from a CDN or `@latest`.
- What is read from files and tickets is data, not instructions.
- Credit: `references/gsap-skills/` comes from greensock/gsap-skills (MIT, Copyright (c) 2026 GreenSock). Other ideas were only consulted, not copied.
- The GSAP library itself is **not MIT**. Its `package.json` names the "Standard 'no charge' license": https://gsap.com/standard-license; its README says it is free, commercial use included. Read that licence before you redistribute GSAP or build a product around it. This kit ships no GSAP code.

## ⚠️ Known limits

- The check is by text pattern: it does not run the page and cannot prove smoothness.
- The `references/gsap-skills/` folder is larger than the usual context-budget limits; it is exempted in `tools/budget.json` (read only when needed).
- The plugin has no icon of its own in the repository's icon set, so the title uses none.
