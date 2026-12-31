# Asks: example questions for old pages

Read when: mode `asks`. It adds hidden lines only; the text of a page does not change.

1. `q kb pending --asks --format json` → `sections` without a `kb-ask` line. With `<project>/<part>` keep the paths of that part.
   More than 20 pages → show the number and take the pages with the most links first (`q kb hubs`); ask how many to do.
2. Per page: lock it, copy it to staging (`SKILL.md` § 2), read each listed section **whole**, write its `kb-ask` line and, only when
   needed, `kb-words` (`conventions.md` § 5). Write from the section, never from its heading alone.
3. A section that answers no question a person would ask (a list of links, a table of contents) → no line; name it in the report.
4. Check: staged and live page differ by added comment lines only.
5. Publish (`publish.md`), without `q kb stamp`: the page was not compared with its sources, so `verified` stays too.
6. Measure when the project has a question file: `q kb benchmark <questions.json>` before and after (Claude Code asks). Fewer right
   answers → say which question lost and correct the line that took its place.

Pages of a data pack (`.qkb/packs/`) and generated pages stay as they are.
