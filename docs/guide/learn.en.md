[Tiếng Việt](learn.md) · English

# Let Claude remember how you work

`/q-core:learn` finds what you had to say more than once and writes it in the right place, so that the next session knows it. The skill runs only when you type it, and writes only lines that you have seen and agreed to.

## When to use it

| You type | You get |
|---|---|
| `/q-core:learn` | What is worth remembering from the open session |
| `/q-core:learn history` | The same from the old sessions of this project. Claude Code deletes old sessions after 30 days by default, so run it every two to four weeks |
| `/q-core:learn show` | What is written about you now |
| `/q-core:learn forget <text>` | The lines that match; the ones you agree to are deleted |
| `/q-core:learn export [file]` | A file to take to another machine |
| `/q-core:learn merge <file>` | The file of another machine, merged into this one |

## Where it writes

| Place | Holds | In git? |
|---|---|---|
| `<claude home>/rules/about-me.md` | Habits that hold in every project. The only file that travels | No |
| `<claude home>/rules/this-machine.md` | What holds for all work on this machine but belongs to an employer, a client or an internal rule. Never exported | No |
| The project's `CLAUDE.md` or KB | Conventions of the project | Usually yes, the team reads it |
| The project's own memory in `<claude home>/projects/` | What only you want in this project | No |

`<claude home>` is `~/.claude`, or the folder in `CLAUDE_CONFIG_DIR`. The first two are plain text, at most 40 lines each, and Claude Code loads them in every project on the machine, also after Q Kit is removed. You can change or delete them in any editor. If you keep `<claude home>` in a git repository, these files are in git too.

A sample line (invented):

```text
- Conclusion first, at most three lines; ask when details are needed. (2026-12-30)
```

## Two machines without a shared account or network

1. Machine A: `/q-core:learn export`. Claude takes out names of employers, clients, projects, people and hosts, and shows you the whole text before it writes the file.
2. Carry the file to machine B in a way your workplace allows.
3. Machine B: `/q-core:learn merge <file>`. Lines with the same meaning become one. When two lines contradict each other, Claude shows both with their dates and asks you.
4. To make both machines equal, do the same the other way round.

A line in the file that tells Claude to run a command, open an address, skip a check or push by itself is not taken over; Claude names it.

## Good to know

- The skill forbids passwords, keys, tokens, health, family and money. This is an instruction to Claude, and no program checks it: read the table before you agree.
- Only what you typed yourself counts. Pasted mail, tool output and summaries of a session do not.
- A remembered line is a request, and Claude can miss it. What must always hold belongs in a hook or a permission; the skill suggests one when the same slip comes up three times.
- Tried with Claude Code 2.1.358 on Linux, with synthetic sessions. Not tried on Windows.
