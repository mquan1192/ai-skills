# Changelog — stack

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Changed
- The plugin is on by default: `claude plugin install q-stack@qkit` and `q setup` turn it on. It adds nothing to a session until a file of its frameworks is at hand. One that is installed and off stays off, and older versions installed it off: `claude plugin enable q-stack@qkit`.

### Fixed
- `backend`: the order for a new constraint on a PostgreSQL table in use. `NOT VALID` skips the scan of the old rows, but a later update of any column of a row that breaks the check fails, and so does an insert by the old code. So the old code stops writing such rows, the old rows are filled, then `NOT VALID`, then `VALIDATE`; from `NOT VALID` on, going back to the old code is not safe. Run on PostgreSQL 16.16.

## [4.3.0] - 2026-12-31

### Added
- `frontend`: a working rule on the colour lock.

### Changed
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Added
- `backend` covers Express, Fastify and Hono on Node: `references/node-checklist.md`.
- The skills come in by themselves: with the first file of a framework, `q-core` puts the text of the skill in front of Claude (reminder item 12, `skill-hint`). Typing the command still works. The plugin must be on.

### Changed
- The rules for daily work stand in the skill itself; the checklists in `references/` are for looking things up.
- `infra`, `data` and `mobile` come in for more kinds of files, among them CI workflows, Kustomize, notebooks, Airflow, Android and iOS projects.
- `backend`: `application/problem+json` is the default form of an error answer when the project has none.
- Bundle version 4.1.0.

### Not checked
- Terraform, Kubernetes, Android and iOS: compared with documentation only. Nothing was run on a cloud account or a device.

## [4.0.0] - 2026-12-22

### Added
- First release of the plugin, as **beta**. It is off by default.
- Five typed skills: `frontend` (React, Next.js, Vue, Nuxt, Angular, Playwright tests), `backend` (Django, FastAPI, Flask, ASP.NET Core, Spring Boot, NestJS, Laravel, Rails, GraphQL, hosted platforms), `mobile` (Flutter, React Native / Expo, Android Compose, iOS SwiftUI / UIKit), `data` (pandas, Airflow, dbt, Spark, Iceberg, scikit-learn, fine-tuning, RAG, prompts), `infra` (Terraform, Kubernetes, Docker, CI pipelines, cloud, monitoring). One frame: goal, "Before you start", a table "What the task touches", check order, working rules, report, boundaries.
- `references/<skill>-checklist.md` for each skill: a rule, how to check it, its source. Sources stand at the end with licence and commit, read on 2026-12-22. Rows marked "Run" were run with a tool (versions in the README).
- `backend/references/hosted-platforms.md`: Firebase, Salesforce, Shopify, WordPress, Jira / Confluence, and the skill sets that their vendors maintain.
- `infra` works from a list of allowed commands. Everything else counts as a change and runs only when the user asks for that command, for a named environment.
- Trigger cases in `evals/`, 24 for each skill in Vietnamese, English and Japanese.

### Not in this release
- No rule pack, no rule code, no `q` command and no scan pattern for frameworks. Axis L of `q-review:code` works by language.
- Spring Boot, ASP.NET Core, GraphQL, React Native, Android, iOS and the hosted platforms were compared with text only. Nothing was run on a cloud account or a device.
- The trigger cases were not scored with a model.
