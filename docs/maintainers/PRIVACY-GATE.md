# Privacy gate

This repository is public. Nothing private may enter it: not in files, file names, commit messages, author names, branch or tag names, releases, issues or pull requests. The gate has several layers because no single one catches everything.

## Layers

| Layer | Blocks | Runs where | On failure |
|---|---|---|---|
| 1. Clean source | Private content mixed in while writing. Examples and test data use neutral subjects (orders, inventory, `example.com`) | You, and the reviewer | Review rejects |
| 2. Word list outside the repository | Names of projects, companies, people, products, internal codes | Git hooks on the committing machine; path from `AI_SKILLS_TERMS` | No list means the commit is refused (fail closed) |
| 3. Built-in patterns, inside the repository | Absolute paths and user folders, e-mail addresses (not in commit messages, authors and tags, where trailers carry addresses by design), session IDs, and (always on, printed only as a label) `<private-ip>` (private IPv4 ranges 10/8, 172.16/12, 192.168/16), `<unc-path>` (Windows network share path), `<internal-host>` (host names ending in .local, .lan, .internal), `<secret>` (common key and token forms: cloud access key ids, code-hosting tokens, chat-bot tokens, API keys with an `sk-` prefix, private-key headers, JSON web tokens) | Git hooks (before public) and CI (after push, re-check) | Refused / CI red |
| 4. Platform secret scanning | Live keys and tokens | GitHub secret scanning and push protection (Settings → Code security; keep both on) | Push blocked |
| 5. Metadata | Author name and e-mail, commit message, branch name, PR text, Office file properties, screenshots | `commit-msg` hook (message), `pre-push` hook (authors, messages, ref names); noreply git identity; new images and PR text checked by hand | Commit or push refused |
| 6. Human review | Anything a machine cannot see | Owner, before the first push of v2 and before every release | No release |

The `pre-push` hook is the last layer before content becomes public. CI runs only after the push, so it re-checks and cannot undo a push. Hooks run only when `git config core.hooksPath` prints `tools/githooks`; otherwise git runs no hook and says nothing. Check this before every push (`WORKFLOW.md`).

The scanner prints `term#<n>` (the number of the term in the list), never the word. Git error messages it prints are masked the same way. Paths containing a matched word are masked. Do not use `--show-terms` outside the owner's own machine.

## The word list

- One term per line, UTF-8, kept outside the repository, given by the owner.
- Path in `AI_SKILLS_TERMS`. Optional allow list in `AI_SKILLS_ALLOW` (the owner writes it): lines `<label><TAB><location glob><TAB><reason>`, where the label is like `term#12` or `<email>`, never the word. The location is the path relative to the repository root (`<archive>!<inner path>` inside a zip), or `commit:message`, `commit:author`, `tag:message`, `ref:<name>`, `message` for git metadata. Built-in patterns can be accepted by their label too (`<private-ip>`, `<unc-path>`, `<internal-host>`, `<secret>`). A line without a reason is an error. `qdev check`, the hooks and the history scan all read the same list.
- Never add a word list, a hash of it, or a `*.local.*` file to the repository.
- Do not open the list, print it or repeat its words. The tools read it for you.
- Words are compared after Unicode NFKC normalisation and case folding, so full-width letters typed with a Japanese IME are found too.
- In the git modes the word list must be outside the repository: `qdev scan-terms` refuses (exit 2) when it is inside the working tree.
- Scanning matches words, not meaning: private content written in other words is caught only by layers 1 and 6.

## Hooks (`tools/githooks/`)

Each hook is a short `sh` file that starts `qdev githook <name>` with `cargo run`. The rules are in `rust/crates/qdev`. In this page `qdev <command>` is short for `cargo run --release --manifest-path rust/Cargo.toml -p qdev -- <command>`.

| Hook | Does |
|---|---|
| `pre-commit` | Scans the staged content and names (`qdev scan-terms --git-staged .`) |
| `commit-msg` | Scans the commit message (`qdev scan-terms --message <file>`) |
| `pre-push` | Scans the commits the remote does not confirm it has (content, paths, messages, author, ref names), then runs `qdev check --require-terms` |

The hook does not trust local remote-tracking refs. It skips only commits the remote confirms it has: the old ids git passes to the hook and the ids from `git ls-remote <remote url>`, when they exist locally. If the remote cannot be reached, it scans the whole pushed branch (safe side).

Hooks fail closed: without `cargo`, without `AI_SKILLS_TERMS`, or with a list that cannot be read, the commit or push is refused. Never use `--no-verify`.

## CI

Four workflows; the first three are active:

- `.github/workflows/rust.yml` lints and tests the Rust workspace on Linux and Windows. It has no word list and does no privacy scan.
- `.github/workflows/release.yml` builds the two programs of a Release and installs them like a user. It looks for machine paths in the programs, also without a word list.
- `.github/workflows/baseline.yml` asks endoflife.date once a week and writes one issue: names of skills, products and versions, dates and addresses. It has no word list; everything in the issue except versions and dates is already in this repository.
- `tools/ci/ci.yml.example` is a template. The maintainer copies it to `.github/workflows/check.yml` in their own clone when the owner agrees. It runs `qdev check` on Linux and Windows, and a full-history scan job.

In the template the word list comes from the repository secret `AI_SKILLS_TERMS`. Pull requests from forks get no secret, so only the built-in patterns run there. Pull requests from branches of the same repository build and run that branch's own `qdev` with the secrets, so only people with write access can open them: keep write access to the owner. Every action in the template must be pinned by full commit SHA before the file is copied.

## On a hit

1. STOP. Do not push.
2. Do not rewrite history, force-push, or delete tags or releases.
3. Do not print the matched value in chat, a commit message, a PR or an issue.
4. Report to the owner: location (commit or blob id, masked path, line) and term number.
5. Content already in the public history was public before. How to handle it (revoke, rewrite history, contact GitHub support) is the owner's decision. Continue only when the owner says so in that session.
6. Think it is a false positive? Ask. Never add an allow-list line yourself.

## Mandatory: full-history scan

Required before the first push of v2 and before every release. The repository is already public, so older commits count too.

```bash
git fetch --all --tags --prune
git fetch origin "+refs/pull/*/head:refs/remotes/origin/pr/*"
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- scan-terms --git . --terms "$AI_SKILLS_TERMS" --receipt <file outside the repo>
```

It scans every commit on every branch, tag and remote ref: the content of every blob ever committed, file and folder names, commit messages, author and committer names, annotated tag messages, branch and tag names. Exit code: 0 clean, 1 hit, 2 usage error.

The receipt is JSON: tool version, counts (commits, tags, refs, blobs, paths, number of terms), result, date. It contains no word and no hash of the list. Keep it outside the repository and give it to the owner; the owner's approval depends on it.

## Also review by hand (git does not hold these)

- Binary files. UTF-16 text files (with a BOM, or recognised by the zero-byte pattern) are decoded and scanned. Other binary files are scanned as raw bytes (UTF-8 and UTF-16 text inside them) and counted as "binary" in the summary. In `--git-staged` mode and in the push range each binary file is listed by its (masked) name with "check by hand", because compressed content (images, PDFs, other compressed formats) cannot be read.

- Release notes, release asset names, and the contents of every release zip. The two programs are scanned with `qdev program-check <file>` (also the step `binary` of `qdev check`): a generic scan of raw bytes finds short words by chance in machine code. An entry of the allow list for a program names its file name as the location. The step `privacy` leaves out a folder `bin/` next to `boot/SHA256SUMS` and `.claude-plugin/plugin.json` (today only `plugins/q-core/bin/`), which the start program fills in a checkout that runs Q Kit itself, as long as git ignores it and tracks nothing in it. On the same terms it leaves out `.qkb/cache/` next to `.qkb/config.json`, the index that `q kb` makes from the files of the repository.

For each file:

```bash
cargo run --release --manifest-path rust/Cargo.toml -p qdev -- scan-terms <file.zip> --terms "$AI_SKILLS_TERMS"
```

- Issues, pull requests (titles, bodies, comments) and Discussions.
- The repository description and topics.
- The wiki, which is a separate git repository: clone it and run the `--git` scan on it.
