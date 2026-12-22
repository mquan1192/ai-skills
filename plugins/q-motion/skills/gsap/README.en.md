[Tiếng Việt](README.md) · English

# gsap: write web animation with GSAP, machine-checked

Plugin `q-motion` · since version 3.1.0 · runs only when the user types `/q-motion:gsap` · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`gsap` guides Claude in writing GSAP animation for plain HTML / JS and React: tweens, timelines, ScrollTrigger, easing,
reduced-motion handling, cleanup on unmount, performance (transform and opacity only). Whether to animate at all is
decided by `q-design:web`; a simple CSS effect does not need GSAP.

**Use it** for a coordinated animation sequence, a scroll scene, or a review of an existing animation file. Examples (from
`evals/gsap.triggers.json`):

- "Add a ScrollTrigger reveal to each section of this landing page."
- "Viết hoạt hình xuất hiện lần lượt cho danh sách thẻ bằng GSAP timeline, có xử lý giảm chuyển động."
- "GSAPでReactコンポーネントのフェードインを実装して、アンマウント時に片付けてください。"

| Install | Call |
|---|---|
| Plugin (`/plugin install q-motion@qkit`) | `/q-motion:gsap write \| scroll \| react \| audit [file]` |

## 2. How it works

1. Read the project: framework, how gsap is installed, motion tokens, the design rules in force.
2. Write the smallest part: tween first, then timeline, then scroll scene; animate transform and opacity only.
3. Always add the two safety parts: `gsap.matchMedia` for reduced motion and cleanup (`revert` / `kill`).
4. Run `q motion gsap-lint`, fix every FAIL, look at each CHECK, then hand over with what was not measured.

gsap always comes from the package installed in the project; the skill uses no CDN, no `@latest` and no network install. The GSAP library has its own licence
(https://gsap.com/standard-license), not MIT; this kit ships no GSAP code. One reveal or a progress bar on scroll is done in
CSS first.

## 3. Machine check

`q motion gsap-lint` (no network, writes nothing) checks 8 rules G01–G08: layout properties
animated, no reduced-motion handling, ScrollTrigger not registered, React effect without cleanup, gsap loaded from a CDN
or `@latest`, an endless repeat that cannot be stopped, duration over 2 seconds, leftover `markers: true`. Exit code 1
when there is a FAIL. Rule table: `references/lint-rules.md`.

## 4. Tests

The files test the earlier Python version of the lint and the text of the skill.

- `python -I -B tests/test_gsap.py`: frontmatter, reference files, each rule fires on a bad sample and stays silent on a
  good one; a quick run against gsap in `node_modules` when Node is there (skipped otherwise).
- `python -I -B tests/red_proof_gsap_lint.py`: 10 mutants of the script; each must make the tests FAIL.
