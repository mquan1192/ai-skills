# Changelog — q-lab

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Changed
- Bundle version 4.0.0.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- `new`: put a reference pointer at the step that needs it (`references/skill-anatomy.md`).

## [3.0.0] - not released (ships as 3.0.1)

### Added
- New plugin `q-lab`, the skill workshop. Five typed skills (`disable-model-invocation: true`, so none adds to the always-on description budget):
  - `new`: skill folder from a template, with an optional script and a trigger-test skeleton; dry run unless `--apply`; never overwrites.
  - `lint`: read-only check of skills and plugins, rules QL01–QL33 (frontmatter, description, size, named files, secrets, line endings, plugin manifest).
  - `eval`: trigger tests (`validate`, `plan`, `run`, `score`), a 60 / 40 train / test split for description tuning, stdlib only.
  - `import`: five code checks (secrets, network and installs, dangerous commands, binaries and obfuscation, instructions for the agent) and licence detection for a zip or folder; copies one skill with its licence and a notice row.
  - `pack`: plugin checks P1–P5, one reproducible zip with `SHA256SUMS.txt`, and `verify` for a zip.
- Tests: `tests/test_lab.py`; red proof `tests/red_proof_lab.py`; trigger cases in `evals/`.
