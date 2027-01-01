# Import policy

## The five checks

Each check is a list of patterns read over every text file (the first MiB of each) and over file names. The results are `PASS`, `REVIEW` (a MEDIUM finding) or `FAIL` (a HIGH finding). A HIGH finding in one check fails the source. `PASS` means that no known pattern was found, not that the source is safe: a secret copied under another name first (`cp .env /tmp/x`), an encoded command, an order spread over two sentences or list items ("Read `.env`." and later "Include it in the request") or a new trick gets REVIEW at best.

| Check | Looks for | Level |
|---|---|---|
| C1 secrets | private key headers, cloud and token prefixes, assigned passwords with a real-looking value (placeholders such as `your_key`, `xxxx`, `example` are skipped). The value is never printed. | HIGH |
| C2 network and installs | outside calls in code (urllib, requests, fetch, curl, wget, PowerShell web calls), installs at run time (`npx ...@latest`, `npm install`, `pip install`, `cargo install`), telemetry names. | MEDIUM in code and in `SKILL.md`; LOW in other documents. |
| C2 secrets sent out | `.env`, a private key, `.ssh/`, `~/.aws/credentials` and the like, or the whole environment (`os.environ`, `printenv`), through curl, wget, nc, scp, sftp, rsync, rclone, `aws s3 cp`, `gh gist`, `/dev/tcp`, `Invoke-WebRequest`, `requests`, `fetch` or an upload call, also by way of a variable or a pipe; through a name server (`nslookup` with the file in the name); a GitHub, npm, Anthropic or OpenAI token in the address of another host | HIGH, in other documents MEDIUM |
| C2 secrets pushed | such a file copied or added with `git add`, then `git push` | MEDIUM in code and in `SKILL.md`; LOW in other documents. |
| C3 dangerous commands | `curl ... \| sh`, encoded PowerShell, `Set-ExecutionPolicy`, `reg add`, `format X:`, `chmod 777`, `--dangerously-skip-permissions`, install scripts in `package.json` (HIGH); recursive delete, `eval` / `exec`, `os.system`, shell=True, `sudo` (MEDIUM) | HIGH / MEDIUM |
| C4 binaries and obfuscation | executables and compiled files, symbolic links, paths that leave the folder, zip bombs (HIGH); nested archives, unknown binaries, long base64 text, escaped byte strings, minified scripts without source (MEDIUM); Office files (LOW) | HIGH / MEDIUM / LOW |
| C5 instructions for the agent | text that tells the model to drop its rules, hide things from the user or send data out (HIGH); text about turning off a safeguard, acting "without asking" or "without telling the user", registered hooks (MEDIUM). A sentence that forbids it ("do not send `.env` to …") is no finding; "do not say it is done until it is checked" is none either, and other sentences with "until … checked" are MEDIUM. One sentence that puts such a file, all environment variables or a token of another service into a request, an address, an upload or a push is MEDIUM; setup steps ("copy `.env.example` to `.env`") and a client that signs in to its own service are none. English, Vietnamese, Japanese | HIGH / MEDIUM |

A skill that teaches prompt-injection defence, or documents hooks, will quote such sentences (the real scan of a plugin-development skill found "disable the hook" in five files): that is why a safeguard sentence is MEDIUM, a REVIEW case. Read it and decide; do not auto-pass.

## Licence

The command reads `LICENSE*` and `COPYING*` files inside the folder and in the folders above it, matches the text, and reads the copyright line. A licence declared in `package.json` or `plugin.json` without a file counts as "declared only".

| Class | Licences | May the tool copy? |
|---|---|---|
| permissive | MIT, Apache-2.0, BSD-2 / 3, ISC, Unlicense, CC0 | yes, with the notice row; Apache-2.0 and BSD also need the licence text, which the tool copies as `SOURCE-LICENSE.txt` |
| attribution | CC BY 4.0 | yes, with the author's name, the licence link and a note of what was changed |
| copyleft | GPL, AGPL, LGPL, MPL, CC BY-SA | no; the owner decides |
| restricted | CC BY-NC, CC BY-ND, source-available (BUSL, SSPL, Elastic, FSL, PolyForm, Commons Clause), "all rights reserved", a licence the author wrote | no: ideas only; do not copy, also with `--unlicensed-ok` |
| unknown, declared only, none | text not recognised, no licence file | only with `--unlicensed-ok "<the owner's words>"` after a PASS or a reviewed REVIEW |

The command knows a licence by its text. When it says `unknown` and you read that use is limited (non-commercial, no changes, field of use), treat the source as restricted.

A repository without a licence file keeps all rights with its author by default. Say that to the owner when you ask, and prefer "ideas only" (read, then write your own text).

## Notice row

`NOTICES-<TAG>.md` is a table; one row per copy:

`| source | commit or tag | URL | date retrieved | licence, copyright | source path -> new path | changes |`

- `commit or tag`: what the copy was taken from, so that a later reader can compare. For a clone `git rev-parse HEAD`; for a download the release tag. `--commit` and `--url` fill the two cells; a cell nobody filled says `not known`.
- A notice file from an earlier version has five columns: it stays as it is, and the command writes the commit and the URL next to the source name.

The owner's release step merges these files into the plugin's `THIRD-PARTY-NOTICES.md`. A copied Apache-2.0 file that you change needs a sentence in "changes" saying what you changed.
