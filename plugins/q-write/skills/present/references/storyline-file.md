# The storyline file

One Markdown file per talk. The deck skill and `q write storyline-check` read it, so the keys are fixed and in English whatever the language of the talk.

## Format

```markdown
# <Title of the talk>
Lang: vi
Minutes: 15
Audience: <who, what they decide>
Message: <the main message in one sentence>

## 1. <Headline of slide 1>
Role: title
Notes: <what the speaker says>

## 2. <Headline: a claim>
- <bullet>
- <bullet>
Visual: <chart, table or picture to show; data file if any>
Source: <file, page or section>
Notes: <what the speaker says; may run over several lines
until the next slide heading>
```

## Keys

| Key | Where | Meaning |
|---|---|---|
| `# ` | once, first line | title of the talk |
| `Lang:`, `Minutes:`, `Audience:`, `Message:` | header, before the first slide | optional; `Lang` and `Minutes` are read by the checker when no option is given |
| `## <n>. ` | one per slide | the slide number and its headline |
| `- ` | slide | one bullet; indent two spaces for a sub-bullet |
| `Role:` | slide, optional | `title`, `agenda`, `divider`, `appendix`, `qa`, `closing`; title, agenda, divider, appendix and qa slides may keep a label headline; divider and title need no notes |
| `Visual:` | slide, optional | what to draw; the deck skill or `/q-design:chart` makes it |
| `Source:` | slide | where the facts of the slide come from; required when the slide has a number |
| `Notes:` | slide | the speaker notes; all following lines up to the next `## ` belong to it |

## Rules

- Slides are numbered 1, 2, 3 … without gaps, in talk order.
- Do not put method labels (Situation, Complication, SCQA) in headlines or bullets.
- No placeholders left: `TODO`, `TBD`, `XXX`, `???`, `○○`, `[...]`.
- The file is plain text: no HTML, no script, no remote images.
