# Developer documentation

Used in step 4 of `SKILL.md` when the document is written for developers: a tutorial, a how-to, a concept page, a reference page, a README, release notes or a migration guide. These checks add to the viewpoints of [doc-checklist.md](doc-checklist.md); a failed check is reported under the viewpoint named in brackets, so the eight viewpoints of the report stay as they are. Rules adapted from a public developer documentation style guide (CC BY 4.0); see the plugin's THIRD-PARTY-NOTICES.

## 1. One page, one type (structure and logic)

| Type | Question of the reader | Must not contain |
|---|---|---|
| Tutorial | "Teach me from zero, I follow along" | choices between options, full parameter lists, background theory |
| How-to | "How do I do this one task?" | teaching from zero, reasons why the product was built this way |
| Concept | "How does this work, and why?" | numbered steps, complete option tables |
| Reference | "What exactly is this value / flag / field?" | stories, opinions, steps |
| README | "What is this, should I use it, how do I start?" | the whole manual; it links to the other types |

- Name the type of each page. A page that mixes two types (a reference table inside a tutorial, a long concept part inside a how-to) is a finding; the fix is to split it and link the parts.
- The page title says the type: a how-to starts with a verb ("Install the agent"), a concept with a noun ("How sessions expire").

## 2. Step-by-step procedures (structure and logic, language and style)

- One action per step; a step that holds two actions ("open the file and set the flag") is split.
- The condition or place comes before the action: "In the Settings window, select …", "If the build fails, run …", so the reader knows before acting.
- Steps are numbered; options inside a step are a list under it, not new steps.
- Prerequisites (access, versions, files) are listed before step 1, not discovered at step 6.
- Each command or code block is complete and can be copied as it is; output the reader should see is shown apart from the command.
- Placeholders are written in capitals (`PROJECT_ID`) and explained right after the block, with an example value that cannot be mistaken for a real one.
- The procedure ends with a way to check it worked ("the status shows `running`") and says what to do when it did not.
- Link text says where it goes ("see the install guide"); "click here", "this link" and "see above" are findings, as is a direction that only works on screen ("the button on the right").

## 3. Release notes and migration guides (completeness, purpose and reader)

- Changes that break existing use come first, marked as breaking, before new features and fixes.
- Each item says what changed, who is affected and what they must do; a change with no action for anyone says so.
- A removed or deprecated item names its replacement and the version in which it is removed.
- A migration guide has, in order: who must migrate and by when, what to back up, the steps, a check that the migration worked, and how to go back if it did not.
- Version numbers and dates match the release they describe; an item listed under the wrong version is a fact finding.
