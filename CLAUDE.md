# ai-skills (maintainer rules)

Public repository with 13 independent Claude Code plugins (Q Kit, marketplace `qkit`): `q-core`, `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review`, `q-code`, and the optional `q-lab`, `q-lang`, `q-motion`, `q-research`, `q-stack`, `q-video`. Two Rust programs live in `rust/`: `q` (what users run) and `qdev` (the checks below). Everything you need is in this repository.

## Never

1. Push directly to the main branch.
2. Force-push or rewrite history.
3. Skip or disable `qdev check` or the git hooks (`--no-verify`).
4. Add a word list, a `*.local.*` file or a machine path to the repository.
5. Add a line to the allow list on your own.
6. Add an external dependency, a network call or a blocking hook without the owner's agreement.

## The one check

```
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- check --require-terms
```

Exit code 0 is required before every commit. No word list (`AI_SKILLS_TERMS`) → stop and ask the owner. Needs Rust (version in `.github/workflows/rust.yml`).

Before every push, `git config core.hooksPath` must print `tools/githooks` (macOS / Linux: `test -x tools/githooks/pre-commit -a -x tools/githooks/commit-msg -a -x tools/githooks/pre-push`). If not, stop, turn the hooks on, do not push. The hooks are the only check before content is public; CI only re-checks after.

## Read when needed

- `docs/maintainers/WORKFLOW.md` one change, machine setup, commits, errors
- `docs/maintainers/PRIVACY-GATE.md` privacy layers, what to do on a hit
- `docs/maintainers/RELEASING.md` versions, before pushing v2, release
- `docs/maintainers/STANDARDS.md` naming, README, budget, generated files
