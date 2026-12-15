# Cut list format (cut skill)

## 1. One cut per line

```text
# source | in | out | label
interview.mp4 | 00:00:05 | 00:00:12.5 | intro
interview.mp4 | 1:00 | 1:30 | answer
broll.mp4 | 3 | 9.5
```

- Fields are separated by `|`; the label is optional; `#` starts a comment; blank lines are ignored.
- The source is read relative to the folder of the cut list (or `--base-dir`). Use `/` or `\` as your system does.
- The order of the lines is the order of the result.

## 2. Timecodes

`SS`, `SS.mmm`, `MM:SS`, `MM:SS.mmm`, `HH:MM:SS`, `HH:MM:SS.mmm`. At most 3 decimals; seconds below 60; with hours given, minutes below 60.

## 3. Codes of `cutlist_check.py`

| Code | Meaning |
|---|---|
| C01 | source file not found (reported once per file) |
| C02 | `out` is not later than `in` |
| C03 | two cuts of the same source overlap (touching, out = next in, is allowed) |
| C04 | timecode not readable |
| C05 | line is not `source | in | out [| label]` |

All are FAIL; exit code 1.

## 4. Output of `cut_commands.py`

- One command per cut, writing `cut_001.mp4`, `cut_002.mp4` ... into `--out-dir` (default `cuts`).
- With 2 or more cuts, a `concat.txt` (the lines `file 'cut_001.mp4'`) and one concat command that writes the final file (`--final`, default `final.mp4`).
- With one cut the cut command writes the final file directly.
- The concat step copies streams, so every part must have the same codecs: the default re-encode guarantees it for the parts it makes; with `--copy` on clips of different formats, use the default instead.
