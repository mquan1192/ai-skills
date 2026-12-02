# Code map: an index page of the source code, links into headings

Read when: mode `codemap`, or an ingest of a source tree should also give the KB a map of its classes and functions.
The map is generated, never written by hand. It is a static scan (no compiler): names and lines are candidates; the
source stays the evidence.

## 1. What it makes

`codemap.py build` reads the source trees (read-only) and writes, per `<project>/<part>`:

| File | Content |
|---|---|
| `code-map/INDEX.md` | Trees, modules, languages read, code that was listed but not read, excluded files |
| `code-map/<module>.md` | One `##` heading per file (its path), then a table: symbol, kind, signature, `path:line` |
| `code-map/SYMBOLS.md` | Every symbol A–Z, one line each; the link opens the module page at the file |
| `symbols.json` | Flat list (`codemap-symbols/1`), one symbol per line: file, symbol, kind, line range, page, anchor |
| `_index/<project>.<part>.symbols.json` | Machine index for `lookup`, `resolve`, `check`. Not a KB page: do not publish it |

A link is `page.md#anchor` where the anchor is the heading anchor the KB engine computes (`slug` of the heading;
a repeated slug gets `-1`, `-2`). The engine reads only `#` headings, so there are no HTML anchors; `qkb verify --links`
then finds no broken link.

Read: C / C++ / Qt (`.c .cc .cpp .cxx .h .hh .hpp .hxx .inl`), C# (`.cs`), Python (`.py`), TypeScript / JavaScript
(`.ts .tsx .js .jsx .mjs .cjs`), PowerShell (`.ps1 .psm1`). Other code (`.pyc`, `.bat`, `.sh`, `.java` …) is listed in
`INDEX.md` as not read, never guessed. String literals never reach the output.

## 2. Targets: what to scan

Either one tree on the command line, or a list in `kb.config.json` (key `codemap`) or in a file of its own:

```json
{"subs": [{"project": "demo", "sub": "main", "title": "Demo (main)",
  "trees": [{"alias": "", "label": "demo-src-1", "src": "projects/demo/main/src/app",
             "kb_path": "src/demo-src-1/", "module_depth": 2, "exclude": ["third_party/**"]}],
  "aliases": {"ui/": "app/ui/"}, "strip_prefixes": ["projects/demo/main/"]}]}
```

| Key | Meaning |
|---|---|
| `src` | Source tree, relative to `--root` (default: the current folder) |
| `alias` | Prefix that tells trees apart when a part has several (`""` for one) |
| `kb_path` | Where the KB keeps its copy of this tree; a ref that starts there is read as a KB path |
| `module_depth` | Folders from the tree root that make one module page |
| `exclude` | Globs of third-party or generated files, counted but not read |
| `aliases` · `strip_prefixes` | Short path forms a ref may use · folders written in front of a path that are dropped |

Nothing here is built in: no folder name, project name or path is assumed.

## 3. Run

Use the same Python as `qkb` (replace `python` by `python3` where the machine needs it):

```
python -E -s -B .qkb/engine/scripts/codemap.py build --out <staging_folder>/<kb_root>
python -E -s -B .qkb/engine/scripts/codemap.py build --project demo --sub main --src projects/demo/main/src/app --kb-path src/demo-src-1/ --label demo-src-1 --out <dir>
python -E -s -B .qkb/engine/scripts/codemap.py lookup --index <dir>/_index/demo.main.symbols.json --ref "ui/dialog.cpp:120"
python -E -s -B .qkb/engine/scripts/codemap.py check --index <dir>/_index/demo.main.symbols.json
```

1. `build` writes the same bytes for the same sources (sorted, no time stamps), so a re-run shows only real changes.
2. Build into the staging folder. Publish `code-map/` and `symbols.json` with the normal publish steps
   (`references/publish.md`); keep `_index/` outside the KB (for example in `.qkb/work/codemap/`).
3. `lookup --ref "file:line"` answers with the symbol that contains the line (`found`, or `no-symbol`, `unsupported`,
   `no-file`, `ambiguous`, `other-tree`, `line-out-of-range` …). `resolve` does the same for a JSON-lines file of refs.
4. `check` confirms that every symbol name is on its line in the source: exit 0 only when all are.

## 4. After a build

- Report the numbers `build` prints: code files, symbols, pages, unsupported, partial, name-on-line `ok/total`.
- A file marked partial (unbalanced braces or preprocessor branches) may have an incomplete list: say so.
- A part with no `kb_path` still gets a map; refs to it must then use the source path.
- Never edit a page under `code-map/` by hand; change the targets and build again.
