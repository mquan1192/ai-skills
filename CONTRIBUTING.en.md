[Tiếng Việt](CONTRIBUTING.md) · English

# Contributing

Thank you for your interest. Issues and pull requests may be written in Vietnamese, English or Japanese.

## Before a PR

- One plugin per PR.
- Run `python -I -B tools/check.py` and make sure it exits with 0.
- No new dependencies, no network calls, no symlinks.
- Do not edit generated files by hand:
  - `MANIFEST.json`: run `tools/build_manifest.py --write`.
  - Copies from `shared/`: run `tools/sync_shared.py --write`.

## Commit messages

Use Conventional Commits in English, with the plugin name as scope, for example `fix(kb): …`.

## PR description

- Say what changed and why.
- List the checks you ran and their result.
- If AI tools helped, name the model or tool, and separate "human decisions" from "AI proposal".

## Privacy

Never put real project, company or personal names, internal host names, IPs, absolute paths, e-mail addresses or keys in code, examples, tests, commit messages or screenshots. Use neutral examples (orders, inventory, example.com).

CI runs a privacy scan with built-in patterns. Maintainers also scan with a private word list, so a PR may be asked to change wording without the word being named.

Use the GitHub noreply e-mail address for commits.

## Maintainers

See `docs/maintainers/WORKFLOW.md` (git hooks in `tools/githooks/`, word list, release steps). External contributors do not need the hooks.

## License

Contributions are licensed under Apache-2.0 (inbound = outbound).
