# KB policy — default rules

Always on, for every KB skill. A project policy file (`policy_file` in `kb.config.json`) can add rules, never loosen these.

1. **Credentials**: passwords, API keys, tokens, private keys, connection strings with secrets → never write them anywhere;
   write `[MASKED]` and report file + location without repeating the value.
2. **Personal data**: names linked to private information, contact details, IDs of real persons, health or financial data of
   persons → do not process or copy; report file + location; wait for the user.
3. **No cross-project copy**: content of one project goes only into that project's KB pages and deliverables. A fact from
   another project may be shown in an answer, labelled with its project, for reference only.
4. **Sending outside**: these skills never send KB content to other AI tools, web services or external recipients.
5. **Unsure** whether data falls under rule 1 or 2 → treat it as forbidden and ask.
6. **Project policy file**: read it after these rules; its rules add to them. A project rule that loosens one of the rules
   above is ignored and reported.

Markers in reports: `🚫 STOP (<rule>): …` · `⚠️ CHECK (<rule>): …`.
