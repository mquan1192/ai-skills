# Changelog — stack

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- First release of the plugin, as **beta: not verified**. It is off by default.
- Six typed skills, one `SKILL.md` each: `frontend` (React, Next.js, Vue, Nuxt, Angular, Playwright tests), `backend` (Django, FastAPI, Flask, ASP.NET Core, Spring Boot, NestJS, Laravel, Rails, GraphQL, systems of several services), `mobile` (Flutter, React Native / Expo), `data` (pandas, ML pipelines, fine-tuning, RAG, prompts), `infra` (Terraform, Kubernetes, Docker, CI pipelines, cloud, monitoring), `platform` (Firebase, Salesforce, Shopify, WordPress, Jira / Confluence). Each has the frame of the `q-lang` skills: goal, "Before you start", check order, 8 to 14 working rules, report, boundaries.
- A command that changes a real system runs only when the user asks for that command in the conversation. `infra` and `platform` open with this rule ("The first rule") and list the commands it covers; the other four skills carry it in their boundaries.
- Beta label in three places: `metadata: {status: beta}` in the frontmatter, "Beta" as the first word of each description, and the first body line `beta: not verified. …`, which also asks the model to say so in its report. The README has the status table with the column "Verified on".

### Not in this release
- No rule pack, no rule code, no `q` command, no scan pattern, no test and no trigger cases. Axis L of `q-review:code` does not run for these frameworks.
- No rule, command or API name in the six files was run or compared with a real tool and the framework's documentation. The files hold no version number: the skill takes versions from the project.
- No reference file per framework: each framework has one row in the table of its family.
- No automatic scan for commands that change a real system in the skill text.
