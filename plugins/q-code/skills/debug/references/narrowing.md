# Narrowing a failure

Four situations where a plain hypothesis list is slow. Read the one that fits, then go on with step 4 of the skill.

## It worked before

Let git find the change. Write a script that shows the failure, outside the repository so that a checkout does not change it:

```bash
#!/usr/bin/env bash
# /tmp/check.sh: exit 0 = good, 125 = cannot tell (skip), 1 = bad
python3 -m compileall -q src || exit 125      # the project's build step
python3 -m unittest tests.test_total || exit 1
```

```
git bisect start <bad commit> <good commit>
git bisect run bash /tmp/check.sh
git bisect reset
```

- Exit 0 means good, 125 skips the commit, 1 to 127 (but not 125) means bad; any other code stops the search.
- `bisect` checks out old commits. With uncommitted work, run it in a separate clone or worktree: `git worktree add ../bisect HEAD`.
- First run the script by hand on the good and on the bad commit. If both give the same exit code, the cause is not in the code: compare dependencies, configuration, data and the machine.
- No git: cut the difference between the two copies of the folder in half, test, repeat. The same works for a long configuration or a large input file.
- The commit found is the place to look, not yet the cause: say which line of it breaks which assumption.

## It fails sometimes

Measure the rate before you change anything, because "it passed now" proves nothing:

```bash
fail=0; for i in $(seq 1 20); do bash /tmp/check.sh >/dev/null 2>&1 || fail=$((fail+1)); done; echo "$fail of 20 failed"
```

- After the fix, run often enough. With a failure rate of 3 in 10, ten clean runs still happen by luck in 2.8 % of cases, twenty in 0.08 % (0.7 to the power of the number of runs).
- Sources to check: order of the tests, time and time zone, state shared between tests (file, database, global, environment), a fixed port, a random seed, a timeout on a busy machine, the order of a hash map or a folder listing.
- Raise the rate to make the case usable: run only that test in a loop, run tests in parallel or in random order, put load on the machine, fix the seed that failed.
- A longer sleep or a retry hides the cause. It is a workaround and goes into the report as one.

## Several parts in a chain

A value passes through several parts (page, service, queue, database) and comes out wrong:

1. In one run, log what goes in and what comes out at every boundary, tagged `[DBG-…]`. Mask passwords and personal data.
2. Find the first boundary where the data is wrong. Everything before it is ruled out by evidence.
3. Set up hypotheses only for the part between the last good and the first bad boundary.

Look at the value itself, not only at "it arrived": type, encoding, time zone, empty against missing.

## Works here, fails there

List the differences between the two places, then change one at a time until the result flips:

| Difference | How to see it |
|---|---|
| Versions of language, tools, libraries | `<tool> --version`, the lock file |
| Environment variables | names on both sides; never print secret values |
| Locale, encoding, time zone | `locale`, `date +%Z` |
| Case of file names, path separator, line ends | `git ls-files --eol` |
| Rights, free disk, memory, number of cores | `id`, `df -h`, `nproc` |
| Data, network, clean or warm cache | a run from a fresh clone |

The proof is a run on the good side that fails after you copy one difference to it. Such a cause has no `file:line`: cite `Evidence: <command> → <output>`.
