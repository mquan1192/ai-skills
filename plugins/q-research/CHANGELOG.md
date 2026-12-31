# Changelog — q-research

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Changed
- [BREAKING] Four skills became two. `/q-research:docs …` is now `/q-research:web docs …`, `/q-research:brief …` is now `/q-research:compare brief …`; the old names no longer work. `compare … brief` writes the table, then the brief from it, so search to decision takes two commands. The rules and formats are the same.
- `web docs` no longer claims the right to read files: Claude Code asks before it reads outside the project. It has no shell; the commands of `library-docs.md` are given to you.
- `q research brief-check` knows the usual headings "Tóm tắt và khuyến nghị", "Phương án chọn", "Dữ kiện", "Việc cần làm", "What we did not check", "Why", "Vì sao", "なぜ…", "要点", "未確認事項", "今後の進め方" and others, and the word that leads a heading decides: "Bằng chứng cho đề xuất" and "提案の根拠" are evidence, no longer the conclusion.

### Fixed
- `q research brief-check` on a `.docx` file says that it is a Word file and which command shows its text.

## [4.3.0] - 2026-12-31

### Changed
- Bundle version 4.3.0.
- No change in what the skills do.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Changed
- Bundle version 4.1.0.
- No change in what the skills do. Each skill has a new key `metadata.tier`, for maintainers.

## [4.0.0] - 2026-12-22

### Added
- `docs`: library and tool questions are answered from the version in the lock file and its installed copy, for Rust, Go, JS / TS and Python (`references/library-docs.md`).
- `compare`: an optional weighted score with weights and scales agreed before any value, ranges for unknown values and a sensitivity check; a current solution becomes the baseline column.
- `brief`: open questions listed under "Not verified".

### Changed
- **[BREAKING]** The shape check of `brief` is now the command `q research brief-check`. Python is not needed. `q` comes with `q-core`; without it the skill checks by hand. It runs without a prompt, accepts "Đề xuất" as a conclusion heading and recognises `github_pat_` tokens. Old and new names: `UPGRADING.en.md` at the repository root.
- `web`: each source is marked `page text`, `fetch answer` or `search result only`; a figure that carries the conclusion is checked by a second fetch or a second source.
- `web`: shell tools are removed for the rest of the turn (`disallowed-tools`). When search or fetch is blocked, it names the tool and the host and still hands over the query plan and the primary sources to open.
- The four skills share four labels: Fact, Inference, Assumption, Recommendation. General knowledge is an Assumption.
- Bundle version 4.0.0.

### Not checked
- The skills with a real Claude; `web` on a live network.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- No other change in this plugin.

## [3.0.0] - not released (ships as 3.0.1)

### Added
- New plugin `q-research`, research with evidence. Four typed skills (`disable-model-invocation: true`, so none adds to the always-on description budget):
  - `docs`: research from local documents and folders the user names; read-only (`Read`, `Grep`, `Glob`); file and place cited; facts, inferences and recommendations kept apart; conflicts reported, never resolved silently.
  - `web`: research on the open web with the host's `WebSearch` and `WebFetch`; no script, no key, no cookie; outbound check before every query; sources with URL and date; a "not verified" list. Needs the network.
  - `compare`: options side by side; criteria stated first; each cell backed by a source or marked `unknown`; a verdict with evidence; "not compared and why".
  - `brief`: findings into a one-page decision brief (conclusion, evidence, risks, not verified, next step, sources) in the user's language; `scripts/brief_check.py` checks the shape (rules BC01–BC13).
- Ideas only from last30days-skill (MIT, mvanhorn); no code or text copied (`THIRD-PARTY-NOTICES.md`).
- Tests: `tests/test_research.py`; red proof `tests/red_proof_research.py`; trigger cases in `evals/`.
