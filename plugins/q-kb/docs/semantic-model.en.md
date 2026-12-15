[Tiếng Việt](semantic-model.md) · English

# kb: optional model search (multilingual-e5-small)

This page explains the optional local model that lets `kb` find a section by meaning, not only by words. It is **off by default**. Without it, `kb` uses keyword search and nothing breaks.

## What it is

- A small local embedding model, `multilingual-e5-small` (release 20261118), run on your own machine through ONNX (`onnxruntime`, CPU only). The text never leaves the machine and no network call is made.
- It helps when a natural-language question uses other words than the page (a paraphrase, or a question in one language and a page in another). Questions with numbers, dates, codes, paths, identifiers or error codes always stay on keyword search.
- Size: about 268 MB (the zip of the release). The model is **not** in this repository and not in the plugin zip; it is shipped separately as `KB-Model_multilingual-e5-small_20261118.zip`.
- Licence: MIT according to the model card of the upstream project. **To verify**: no licence file of the model is kept in this repository; check the licence file inside the model zip before you share it, and add it to your own notices.

## What you need

1. The model folder (see "Place the model").
2. Python packages `onnxruntime` and `numpy` (not installed by the plugin; install them yourself if you decide to use the model).
3. Python 3.10 or later with SQLite FTS5, as for the rest of the plugin.

## Place the model

The model folder must sit in the project, under `.qkb/models/<name>/` (the project is the folder that holds `.qkb/`; the model is per project and is not shared by git, so keep it out of version control):

```text
.qkb/models/<name>/
  onnx/model.onnx        (or model.onnx directly in the folder)
  tokenizer.json
  MODEL.txt              one line per file: <relative path>  sha256 <64 hex>
```

`MODEL.txt` is the record that comes with the model zip. The engine refuses a model whose files do not match it. Only `.onnx` and `.json` files are opened; symlinks and junctions inside the folder are refused.

The location is set by one config key, **not** by an environment variable: `embedding.model` in `.qkb/config.json` is the folder name `<name>`. Default: empty, which means "no model".

## Turn it on

In `.qkb/config.json` add (the other keys stay as they are):

```json
{
  "embedding": {"backend": "onnx-local", "model": "<name>", "mode": "auto"}
}
```

| Key | Values | Meaning |
|---|---|---|
| `backend` | `none` (default), `onnx-local` | `none` = model search off |
| `model` | folder name under `.qkb/models/` | no `/`, `\`, `..` |
| `mode` | `auto` (default), `on`, `off` | `auto`: the router uses the model only when keyword search is weak. `on`: whenever it is available. `off`: never |
| `weight`, `min_words`, `min_coverage` | numbers | tuning of the fusion; leave the defaults |

Then build the vectors once, and again after pages change (the first command is a dry run):

```bash
python -E -s -B .qkb/engine/scripts/qkb.py embed
python -E -s -B .qkb/engine/scripts/qkb.py embed --apply
```

Per search you can override the config with `--semantic auto|on|off` (commands `search`, `explore`, `query`).

## Turn it off

Set `"backend": "none"` (or `"mode": "off"`). The vector file `.qkb/cache/vectors.sqlite3` can be deleted at any time; the normal index is not touched. To remove the model, delete `.qkb/models/<name>/`.

## Check it

```bash
python -I -B setup/model_check.py --root <project>
```

It reads the config and the folder, never loads the model, never uses the network, and prints one line:

| State | Meaning | Exit code | Search |
|---|---|---|---|
| `OFF` | `backend` is `none` | 0 | keyword |
| `ABSENT` | backend on, model folder not found | 0 | keyword (fallback) |
| `READY` | files, `MODEL.txt` hashes and Python packages are in order | 0 | model can be used |
| `BROKEN` | folder exists but something is wrong (missing file, no `MODEL.txt`, hash mismatch, missing package, bad config) | 1 | keyword (fallback) |

Example: `kb-model: ABSENT - .qkb/models/<name> not found - keyword search is used`. Add `--json` for a machine-readable answer.

## What happens without the model (fallback)

- A search never fails because of the model. Any problem (no model, wrong hash, missing package, runtime error) returns the **keyword result unchanged**, with no traceback and no non-zero exit.
- The reason is in the JSON answer (`--format json`), field `semantic`: `{"used": false, "reason": "..."}`; for a problem it also carries `"state": "unavailable"`. A query that simply does not need the model (exact terms, short query, `off`) gives `used: false` with the reason and no `state`.
- `qkb status` shows `embedding.backend`, `model`, `mode` and the number of stored vectors (no model load).
- `qkb embed` is the one command that reports a clear error (`ok: false`, for example "model files missing ...") when the model cannot be used, because there is nothing to fall back to.

## Tests

- `plugins/q-kb/tests/test_semantic_model.py`: model absent, model broken (wrong files, no `MODEL.txt`, hash mismatch), default off; each must keep the keyword result, print no traceback and give the expected state. A smoke test with a real model runs only when the environment variable `KB_E5_MODEL_DIR` points to a prepared model folder; otherwise it is skipped.
- `plugins/q-kb/tests/red_proof_semantic_model.py`: breaks the fallback and the checks one at a time in a temporary copy and requires the tests to fail.
- Engine tests with a mock model: `plugins/q-kb/tests/engine/test_e_vectors.py`, `test_e2_model_trust.py`, `test_e3_model_speed.py`.

## Safety

The model is class-B tooling: it reads only your own KB pages and writes only vectors under `.qkb/cache/`. It sends nothing outside the machine. Do not put anything but the model files into `.qkb/models/`.
