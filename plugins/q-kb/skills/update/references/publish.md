# Publish: staged files → live KB, new version, link gate

Read when: mode `publish`, and at the end of every ingest / add run.

## Steps

1. **List** staged files (`<staging_folder>/**`, except `_rollback/`) with their lock and request IDs. Publish only
   files whose review is done.
2. **Check** each staged file: refs present, paths per `conventions.md` § 1, no credentials / personal data / policy
   findings, no undecided `⚠️ Conflict:`. A failed check → stop and ask. Otherwise publish without asking, except the
   `ask_first` cases. Search the staged files for key shapes with Grep, line numbers on and `-o`, so that only the start
   of a value is printed:

   ```text
   -----BEGIN [A-Z ]*PRIVATE KEY|\b(AKIA|ASIA)[0-9A-Z]|\bgh[pousr]_|\bgithub_pat_|\bxox[abeprs]-|\bsk-[A-Za-z0-9]|(?i)(password|passwd|secret|token|api[_-]?key|mật khẩu|パスワード)["'*]*\s*[:=：]\s*\S
   ```

   A hit → report path and line, never the value; a real one becomes `[MASKED]` in the page before you go on.
3. **Links before**: `q kb verify --links --format json` → note `broken` and the `secret_like` warnings of the live KB.
   `Index missing` (exit 2, a KB that was never indexed) → run `q kb build` once (Claude Code asks), then run it again.
4. **Save the live state** to `<staging_folder>/_rollback/<YYYYMMDD-HHMM>/`: a copy of every live file the batch will
   overwrite (same relative path) and `new-files.txt` listing the batch files that have no live file yet.
   `version_file` and `changelog_file` are not touched before step 7.
5. **Copy** each staged file to its live path (same relative path from the project root).
6. **Index**: `q kb update --format json`, then `q kb status --format json` (state `CURRENT`).
7. **Link gate**: `q kb verify --links --format json`.
   - `broken` higher than in step 3 → **roll back**: copy every saved file back from `_rollback/`, move each file of
     `new-files.txt` back into staging, run `q kb update --format json` again and confirm `broken` equals step 3.
     No version, no changelog entry. List the new broken links (file, line, written path), keep locks and requests
     open, fix in staging, then start again at step 2.
   - `backtick_paths.count` higher → no roll back; name the new ones in the report: each is a wrong path or a mere example.
   - A new `secret_like` in `warnings` for a published page → roll back the same way; report path and line.
   - Same or lower → go on.
8. **Version** `YYYY.MM.DD-NN` (NN = next publish number that day) → `version_file`. At the top of `changelog_file`,
   one line per project touched, each starting with its tag:
   `[<project>/<part>] <version> · <date time> · <files> · <request IDs> · <one-line summary>`.
9. **Index files**: update the `Last update:` line (version + date) of every `INDEX.md` whose folder changed, then
   `q kb update --format json` once more.
10. **Stamp**: `q kb stamp <pages> --apply` for the published pages whose text was compared with their sources in this run (new pages,
    pages with today's `verified`), then `q kb update --format json`. Never stamp a page nobody compared: a stamp says that the page fits
    the source of today. A source it cannot hash is listed under `not_hashed`: name it in the report. A page with a damaged `kb-sources` comment, with a code fence that has no end, or without the right to write is refused: repair that by hand.
11. **Release**: append `released <YYYY-MM-DD HH:MM> <version>` to each published document's lock file (never delete a
    lock; a lock whose last line starts with `released` is free). Set each request `Status: done`,
    `Result: <version> + files`.
12. **Report** (in the reply language): version, files published, requests closed, broken links before → after,
    what is still staged or locked.

## Clean-up

Once a week, with one confirmation from the user: remove released lock files, staged copies already published (live
file identical, or older than the latest publish of that path) and `_rollback/` folders older than the last successful
publish. Never remove a lock without a `released` line or a staged file that differs from its live file.
