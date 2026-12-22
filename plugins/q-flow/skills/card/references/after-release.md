# After a release: hand over to the user

`release` stops inside the project. Prepare the drafts below and show them; the user decides each one.

1. **Commit message.** Draft `<type>(<scope>): <summary>`, with `!` or `BREAKING CHANGE:` for a breaking change, and the
   card ID and digest in the footer:

   ```text
   fix(export): keep the last row of an empty page

   Card: 012-export-last-row
   Digest: c9697044886095d2
   ```

2. **Changelog.** Draft one line under `Unreleased`, in one of the groups Added, Changed, Deprecated, Removed, Fixed or
   Security. Say what the user of the project notices, not which file changed. No changelog in the project: do not start one
   unasked.
3. **Version.** Propose the step: breaking = MAJOR, feature = MINOR, fix = PATCH. The user decides. The project's own
   version rule goes first.
4. **Commit, push, tag and publish are the user's decision.** Do only what the user asked for in this session. Cloud
   sessions cannot push tags: list the tag command for the user, for example `git tag -a v1.4.1 -m "v1.4.1"` and
   `git push origin v1.4.1`.
5. **Detached HEAD** (`git status` says so): create a branch before committing, or the commit is easy to lose.

Without git: give the user the list of released files from the manifest and the path of `receipts/release.json`.
