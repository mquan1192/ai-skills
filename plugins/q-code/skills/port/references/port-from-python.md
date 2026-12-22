# Port from Python to Rust

Reference for the port skill when the source is Python and the target is Rust: read it with `port-to-rust.md`. The values were printed by Python 3.13 and rustc 1.100.1 on Linux (2026-12-22), the regular expression and JSON lines with the crates `regex` 1 and `serde_json` 1. Lines about Windows were not run there.

## Contents

- Types and structure
- Numbers and text
- JSON
- Regular expressions
- Files, output and exit codes

## Types and structure

| In the source | In Rust |
|---|---|
| A tree of exception classes | One error enum: a variant per class, the attributes as fields |
| Strings used as a closed set | An enum with `FromStr` and `Display` |
| A dict or a class used as a record | A struct with named fields |
| Duck typing, `isinstance` | A trait or an enum |
| `sorted(…, key=…)` | `sort_by_key`: stable, as in Python |
| `dict` order shown in the output | A `Vec` of pairs or an ordered map; a `HashMap` has another order in each run |
| `int` without a limit | A sized integer chosen on purpose, with `checked_*` where input can be large |

## Numbers and text

| Python | Rust |
|---|---|
| `int(" 42")`, `int("1_000")`, `int("٣")` succeed | `parse` refuses all three; both accept `"+42"` |
| `-7 // 2` is -4, `-7 % 2` is 1 | `/` gives -3, `%` gives -1. For a positive divisor: `div_euclid`, `rem_euclid` |
| `round(2.5)` is 2 | `2.5f64.round()` is 3; `round_ties_even()` is 2 |
| `print(1.0)`: `1.0`; `1e16`: `1e+16`; `1e-07` | `{}` gives `1`, `10000000000000000`, `0.0000001`; `{:?}` gives `1.0`, `1e16`, `1e-7` |
| `f"{x:.2f}"` | `{:.2}`: same digits (2.675 gives 2.67 in both) |
| `f"{n:,}"` | No equivalent in `std` |
| `len("é")` is 1 | `len()` is 2 (bytes); `chars().count()` is 1 |
| `"abc"[1:10]` is `"bc"` | `get(1..10)` is `None`, `[1..10]` panics |
| `"".split(",")` is `[""]`, `"".split()` is `[]` | The same with `split(',')` and `split_whitespace()` |
| `split()`, `strip()` also cut at U+001C to U+001F | Rust does not |
| `splitlines()` also splits at a lone `\r`, `\v`, form feed, U+2028 | `lines()` splits at `\n` and `\r\n` only |
| `"²".isdigit()` is true | `is_numeric()` is true, `is_ascii_digit()` is false |
| `"ǆ".title()` is `"ǅ"` | No title case in `std`; `to_uppercase` gives `"Ǆ"` |
| `casefold()`: `"ß"` becomes `"ss"` | No equivalent in `std` |

A `for c in text` or an index in Python counts code points. A Rust index counts bytes: carry over the meaning, not the number.

## JSON

The usual crate differs from `json.dumps` in the text, not only in the layout. Compare parsed values when the consumer parses; copy the format exactly when the text is stored, signed or compared.

| `json.dumps` | `serde_json` |
|---|---|
| `", "` and `": "` | `,` and `:` without a space |
| Non-ASCII as `\u00e9` (`ensure_ascii=True`) | UTF-8 text |
| Keys in insertion order | A `Value` sorts the keys, unless the feature `preserve_order` is on; a struct keeps its field order |
| `1e-05`, `1e-07` | `0.00001`, `1e-7`; `1.0` and `1e+16` are the same |
| `NaN` is written and read | Written as `null`, refused when read |

## Regular expressions

| Python `re` | crate `regex` |
|---|---|
| Look-around, back-references | An error when the pattern is built. List the patterns that use them, and ask before you add another engine |
| `\Z` | `\z` |
| `$` also matches before a last `\n` | `$` matches at the very end only |
| `re.match` starts at position 0 | `is_match`, `find` search anywhere: wrap the pattern, `^(?:…)`. A bare `^` binds to the first branch of `a\|b` only |
| `\d`, `\w` match Unicode text | The same |

## Files, output and exit codes

| Python | Rust |
|---|---|
| Text mode `open()` turns `\r\n` and a lone `\r` into `\n` when it reads and, on Windows, `\n` into `\r\n` when it writes; its encoding can depend on the system | Nothing is changed; `read_to_string` accepts UTF-8 only and keeps a BOM |
| On Windows, redirected stdout uses the system code page | UTF-8 bytes as written. Record the golden files with `PYTHONUTF8=1` |
| `argparse` error: usage on stderr, exit 2. Uncaught exception: traceback, exit 1 | A panic is exit 101. Choose the exit codes on purpose |
| `os.listdir`, `glob` have no fixed order; a `set` of strings changes from run to run | `read_dir` has no fixed order: sort |
| `os.path.abspath` | `std::path::absolute`, which keeps `..` on Unix where `abspath` removes it; `fs::canonicalize` also follows links |
| `subprocess.run(…, timeout=…)` | `Command` has no timeout: `try_wait` in a loop, then `kill` |
