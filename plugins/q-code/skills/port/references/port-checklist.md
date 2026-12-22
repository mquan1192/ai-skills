# Port checklist

Reference for the port skill: the places where behaviour silently drifts between languages.

## Contents
- Before porting
- Data and numbers
- Text and time
- Errors and control flow
- Memory and concurrency
- I/O and environment
- Target Go
- Target C++
- Done check

## Before porting

- Which behaviour is required, which is accidental? Ask the user when unsure; keep accidental behaviour only if something depends on it.
- Collect real input samples (anonymized, no personal or secret data). Add inputs that hit each branch.
- Write down the build and run command of both sides and the Python / runtime versions used.

## Data and numbers

- Integer width and overflow: wrap, saturate, panic or promote differ by language (Python unbounded, Rust panics in debug and wraps in release, Go wraps, JavaScript uses doubles).
- Integer division and modulo of negatives (floor vs truncate).
- Floating point: formatting of numbers (`1e-07`, `1.0` vs `1`), rounding mode (banker's vs half-up), NaN and infinity. Compare numbers with a stated tolerance, text exactly.
- Booleans, null / None / nil / Option; empty string vs missing.
- Map and set iteration order: sort before comparing outputs; do not rely on insertion order unless the source guarantees it.

## Text and time

- Encoding: bytes vs characters; UTF-8 BOM; line endings (`\r\n`, which the comparison does not see either); length of a string in bytes vs code points vs grapheme clusters.
- Case conversion and sorting depend on locale; state the rule. Without a locale, C, Go, Python and Rust sort text by code point; JavaScript sorts by UTF-16 unit, so an emoji comes before U+FF21, and it sorts numbers as text unless a compare function is given.
- Regular expression dialects (lookahead, named groups, Unicode classes) differ; re-test each pattern.
- Dates and time zones: naive vs aware times, daylight saving, epoch units, format strings.

## Errors and control flow

- Exceptions vs result values: map each failure to the target's error type with the same message text if outputs show it.
- Exit codes and what goes to stdout vs stderr. The comparison does not see stderr: see "Golden comparison" in the skill.
- Default arguments, optional arguments, keyword arguments: make them explicit in the target.
- Short-circuit and evaluation order; mutation of arguments (shared references in Python / JS vs copies).

## Memory and concurrency

- Garbage collected vs ownership: shared mutable structures need a redesign in Rust (indices, `Rc<RefCell<_>>`, or message passing), not a copy of the pointers.
- Threads, async and locks: port the ordering guarantees, not the primitives. Test with repeated runs.

## I/O and environment

- File paths and separators, current directory, environment variables, locale, temp files.
- Reading whole file vs streaming (large inputs); buffering and flush at exit.
- Command-line parsing differences (quoting, `--`, glob expansion by the shell).

## Target Go

- `range` over a map has a random order on purpose. Sort the keys before output.
- A `nil` slice becomes `null` in JSON, an empty slice becomes `[]`. `encoding/json` also escapes `<`, `>` and `&` unless `SetEscapeHTML(false)` is set.
- A string is bytes: `len` counts bytes, indexing gives a byte, `range` gives code points.
- An error is a returned value: every call site decides. A panic is not the counterpart of an exception.
- Integer overflow wraps without a sign of it.

## Target C++

- Overflow of a signed integer is undefined behaviour, not wrapping. Check before the operation, or use an unsigned type.
- `char` can be signed or unsigned. Convert to `unsigned char` before arithmetic or a call into `<cctype>`.
- Streams and `printf` follow the locale. Set the classic locale where the text is output for machines.
- Destructors run in reverse order of construction. A `finally` block becomes an object with a destructor.

## Done check

- [ ] Every module has golden inputs and both sides pass them (or the difference is recorded as intended).
- [ ] Edge inputs (empty, large, non-ASCII, error) included.
- [ ] No new dependency, or approved.
- [ ] Source untouched.
- [ ] Report lists intended differences and risks left.
